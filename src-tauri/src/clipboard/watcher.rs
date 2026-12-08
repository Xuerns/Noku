use super::history::{
    ClipboardHistory, ClipboardSnapshot, CopyPayload, MAX_HISTORY_ITEMS, MAX_TEXT_BYTES,
    MAX_TOTAL_IMAGE_BYTES, extract_cf_html_fragment, extract_http_url_host, hash_typed_bytes,
};
use arboard::{Clipboard, ImageData};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
    RgbaImage,
};
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

pub(super) const CLIPBOARD_EVENT_NAME: &str = "clipboard-updated";

const MAX_IMAGE_DIMENSION: u32 = 8_192;
const MAX_IMAGE_RAW_BYTES: usize = 64 * 1024 * 1024;
const MAX_DROPPED_IMAGE_FILE_BYTES: u64 = 32 * 1024 * 1024;
const THUMBNAIL_MAX_SIDE: u32 = 240;
const SUPPORTED_DROPPED_IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "tiff", "tif", "qoi", "tga", "avif",
];

#[derive(Debug, Clone)]
enum CapturedContent {
    Text {
        plain: String,
        html: Option<String>,
    },
    Image {
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
}

pub(super) fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(super) fn write_payload_to_os(payload: CopyPayload) -> Result<(), String> {
    let mut clipboard =
        Clipboard::new().map_err(|err| format!("Failed to access clipboard: {err}"))?;
    match payload {
        CopyPayload::PlainText(text) => clipboard
            .set_text(text)
            .map_err(|err| format!("Failed to copy text to clipboard: {err}")),
        CopyPayload::RichHtml { html, plain } => clipboard
            .set_html(html, Some(plain))
            .map_err(|err| format!("Failed to copy rich text to clipboard: {err}")),
        CopyPayload::ImagePng(png_bytes) => {
            let decoded = image::load_from_memory_with_format(&png_bytes, ImageFormat::Png)
                .map_err(|err| format!("Failed to decode stored clipboard image: {err}"))?;
            let rgba = decoded.to_rgba8();
            let width = rgba.width() as usize;
            let height = rgba.height() as usize;
            clipboard
                .set_image(ImageData {
                    width,
                    height,
                    bytes: Cow::Owned(rgba.into_raw()),
                })
                .map_err(|err| format!("Failed to copy image to clipboard: {err}"))
        }
    }
}

fn is_supported_dropped_image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_DROPPED_IMAGE_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

fn load_dropped_image_file(path: &Path) -> Option<CapturedContent> {
    if crate::converter::is_unc_or_network_path(path) {
        return None;
    }
    if !is_supported_dropped_image_extension(path) {
        return None;
    }
    let canonical = std::fs::canonicalize(path).ok()?;
    if crate::converter::is_unc_or_network_path(&canonical) {
        return None;
    }
    let metadata = std::fs::metadata(&canonical).ok()?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_DROPPED_IMAGE_FILE_BYTES {
        return None;
    }

    let mut reader = ImageReader::open(&canonical)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_IMAGE_RAW_BYTES as u64);
    reader.limits(limits);

    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(orient) = orientation {
        image.apply_orientation(orient);
    }

    let rgba = image.to_rgba8();
    let width = rgba.width();
    let height = rgba.height();
    if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return None;
    }

    Some(CapturedContent::Image {
        width,
        height,
        rgba: rgba.into_raw(),
    })
}

fn encode_clipboard_image(
    width: u32,
    height: u32,
    rgba_bytes: Vec<u8>,
) -> Option<(Vec<u8>, String)> {
    if width == 0 || height == 0 || width > MAX_IMAGE_DIMENSION || height > MAX_IMAGE_DIMENSION {
        return None;
    }
    let expected_len = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if expected_len > MAX_IMAGE_RAW_BYTES || rgba_bytes.len() != expected_len {
        return None;
    }

    let mut png_bytes = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut png_bytes, CompressionType::Fast, PngFilterType::Sub);
    encoder
        .write_image(&rgba_bytes, width, height, ExtendedColorType::Rgba8)
        .ok()?;

    if png_bytes.len() > MAX_TOTAL_IMAGE_BYTES {
        return None;
    }

    let rgba_img = RgbaImage::from_raw(width, height, rgba_bytes)?;
    let thumb = DynamicImage::ImageRgba8(rgba_img)
        .thumbnail(THUMBNAIL_MAX_SIDE, THUMBNAIL_MAX_SIDE)
        .to_rgba8();

    let mut thumb_png = Vec::new();
    let thumb_encoder =
        PngEncoder::new_with_quality(&mut thumb_png, CompressionType::Fast, PngFilterType::Sub);
    thumb_encoder
        .write_image(
            thumb.as_raw(),
            thumb.width(),
            thumb.height(),
            ExtendedColorType::Rgba8,
        )
        .ok()?;

    let thumbnail = format!(
        "data:image/png;base64,{}",
        BASE64_STANDARD.encode(&thumb_png)
    );
    Some((png_bytes, thumbnail))
}

fn ingest_captured_content(
    app: &AppHandle,
    history: &Arc<Mutex<ClipboardHistory>>,
    captured: CapturedContent,
) {
    match captured {
        CapturedContent::Text { plain, html } => {
            if plain.is_empty() || plain.len() > MAX_TEXT_BYTES || plain.trim().is_empty() {
                return;
            }
            let trimmed = plain.trim();
            let hash = if extract_http_url_host(trimmed).is_some() {
                hash_typed_bytes(2u8, trimmed.as_bytes())
            } else {
                hash_typed_bytes(1u8, plain.as_bytes())
            };

            let updated = if let Ok(mut guard) = history.lock() {
                if guard.consume_if_self_write(hash, Instant::now()) {
                    false
                } else {
                    guard.push_text(plain, html, now_unix_ms()).is_some()
                }
            } else {
                false
            };

            if updated {
                emit_snapshot(app, history, false);
            }
        }
        CapturedContent::Image {
            width,
            height,
            rgba,
        } => {
            let Some((png_bytes, thumbnail)) = encode_clipboard_image(width, height, rgba) else {
                return;
            };
            let hash = hash_typed_bytes(3u8, &png_bytes);
            let updated = if let Ok(mut guard) = history.lock() {
                if guard.consume_if_self_write(hash, Instant::now()) {
                    false
                } else {
                    guard
                        .push_encoded_image(png_bytes, width, height, thumbnail, now_unix_ms())
                        .is_some()
                }
            } else {
                false
            };

            if updated {
                emit_snapshot(app, history, false);
            }
        }
    }
}

fn emit_snapshot(app: &AppHandle, history: &Arc<Mutex<ClipboardHistory>>, paused: bool) {
    let items = history
        .lock()
        .map(|guard| guard.summaries())
        .unwrap_or_default();
    let _ = app.emit(
        CLIPBOARD_EVENT_NAME,
        ClipboardSnapshot {
            items,
            paused,
            capacity: MAX_HISTORY_ITEMS,
        },
    );
}

#[cfg(windows)]
pub(super) fn run_watcher(
    app: AppHandle,
    history: Arc<Mutex<ClipboardHistory>>,
    paused: Arc<AtomicBool>,
) {
    use std::cell::Cell;
    use std::ffi::{OsString, c_void};
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Foundation::{HGLOBAL, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{
        AddClipboardFormatListener, CloseClipboard, GetClipboardData, GetClipboardSequenceNumber,
        IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
        RemoveClipboardFormatListener,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        HWND_MESSAGE, MSG, RegisterClassW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE,
        WM_CLIPBOARDUPDATE, WNDCLASSW,
    };
    use windows::core::w;

    const CF_HDROP_FORMAT: u32 = 15;
    const DROPEFFECT_COPY: u32 = 1;
    const DROPEFFECT_MOVE: u32 = 2;

    thread_local! {
        static CLIPBOARD_DIRTY: Cell<bool> = const { Cell::new(false) };
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_CLIPBOARDUPDATE {
            CLIPBOARD_DIRTY.with(|flag| flag.set(true));
            return LRESULT(0);
        }
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    struct ClipboardGuard;
    impl ClipboardGuard {
        fn open() -> Option<Self> {
            unsafe { OpenClipboard(None).ok().map(|()| Self) }
        }
    }
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    struct GlobalLockGuard {
        handle: HGLOBAL,
        ptr: *mut c_void,
    }
    impl GlobalLockGuard {
        fn lock(handle: HGLOBAL) -> Option<Self> {
            let ptr = unsafe { GlobalLock(handle) };
            if ptr.is_null() {
                None
            } else {
                Some(Self { handle, ptr })
            }
        }

        fn as_bytes(&self) -> &[u8] {
            let size = unsafe { GlobalSize(self.handle) };
            if size == 0 {
                return &[];
            }
            unsafe { std::slice::from_raw_parts(self.ptr as *const u8, size) }
        }
    }
    impl Drop for GlobalLockGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = GlobalUnlock(self.handle);
            }
        }
    }

    struct MessageWindowGuard {
        hwnd: HWND,
        listener_registered: bool,
    }
    impl Drop for MessageWindowGuard {
        fn drop(&mut self) {
            unsafe {
                if self.listener_registered {
                    let _ = RemoveClipboardFormatListener(self.hwnd);
                }
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }

    let cf_exclude_monitor =
        unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) };
    let cf_can_include_history =
        unsafe { RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory")) };
    let cf_html = unsafe { RegisterClipboardFormatW(w!("HTML Format")) };
    let cf_preferred_drop_effect = unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) };

    let read_metadata_and_privacy = || -> Result<(bool, Option<String>, Option<PathBuf>), ()> {
        let _guard = ClipboardGuard::open().ok_or(())?;

        if cf_exclude_monitor != 0
            && unsafe { IsClipboardFormatAvailable(cf_exclude_monitor) }.is_ok()
        {
            return Ok((true, None, None));
        }

        if cf_can_include_history != 0
            && unsafe { IsClipboardFormatAvailable(cf_can_include_history) }.is_ok()
            && let Ok(handle) = unsafe { GetClipboardData(cf_can_include_history) }
            && let Some(locked) = GlobalLockGuard::lock(HGLOBAL(handle.0))
        {
            let bytes = locked.as_bytes();
            if bytes.len() >= 4 {
                let allowed = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                if allowed == 0 {
                    return Ok((true, None, None));
                }
            }
        }

        let html = if cf_html != 0 && unsafe { IsClipboardFormatAvailable(cf_html) }.is_ok() {
            unsafe { GetClipboardData(cf_html) }
                .ok()
                .and_then(|handle| GlobalLockGuard::lock(HGLOBAL(handle.0)))
                .and_then(|locked| extract_cf_html_fragment(locked.as_bytes()))
        } else {
            None
        };

        let is_cut_operation = cf_preferred_drop_effect != 0
            && unsafe { IsClipboardFormatAvailable(cf_preferred_drop_effect) }.is_ok()
            && unsafe { GetClipboardData(cf_preferred_drop_effect) }
                .ok()
                .and_then(|handle| GlobalLockGuard::lock(HGLOBAL(handle.0)))
                .and_then(|locked| {
                    let bytes = locked.as_bytes();
                    if bytes.len() >= 4 {
                        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
                    } else {
                        None
                    }
                })
                .is_some_and(|effect| {
                    (effect & DROPEFFECT_MOVE) != 0 && (effect & DROPEFFECT_COPY) == 0
                });

        let dropped_file = if !is_cut_operation
            && unsafe { IsClipboardFormatAvailable(CF_HDROP_FORMAT) }.is_ok()
            && let Ok(handle) = unsafe { GetClipboardData(CF_HDROP_FORMAT) }
        {
            let hdrop = HDROP(handle.0);
            let file_count = unsafe { DragQueryFileW(hdrop, u32::MAX, None) };
            if file_count == 1 {
                let char_len = unsafe { DragQueryFileW(hdrop, 0, None) };
                if char_len > 0 && char_len <= 32_768 {
                    let mut buf = vec![0u16; (char_len as usize) + 1];
                    let written = unsafe { DragQueryFileW(hdrop, 0, Some(&mut buf)) } as usize;
                    if written > 0 && written < buf.len() {
                        Some(PathBuf::from(OsString::from_wide(&buf[..written])))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        Ok((false, html, dropped_file))
    };

    let capture_once = || -> Option<CapturedContent> {
        const RETRY_DELAYS_MS: [u64; 3] = [30, 60, 120];
        let mut metadata = None;
        for (attempt, delay_ms) in RETRY_DELAYS_MS.iter().enumerate() {
            match read_metadata_and_privacy() {
                Ok(result) => {
                    metadata = Some(result);
                    break;
                }
                Err(()) => {
                    if attempt + 1 < RETRY_DELAYS_MS.len() {
                        std::thread::sleep(Duration::from_millis(*delay_ms));
                    }
                }
            }
        }

        let (is_sensitive, html, dropped_file) = metadata?;
        if is_sensitive {
            return None;
        }

        if let Ok(mut clipboard) = Clipboard::new() {
            if let Ok(text) = clipboard.get_text()
                && !text.trim().is_empty()
            {
                return Some(CapturedContent::Text { plain: text, html });
            }

            if let Ok(img) = clipboard.get_image() {
                let width = u32::try_from(img.width).ok()?;
                let height = u32::try_from(img.height).ok()?;
                return Some(CapturedContent::Image {
                    width,
                    height,
                    rgba: img.bytes.into_owned(),
                });
            }
        }

        dropped_file.and_then(|path| load_dropped_image_file(&path))
    };

    let class_name = w!("NokuClipboardListenerWindow");
    let Ok(module) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let hinstance = HINSTANCE(module.0);

    let wc = WNDCLASSW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance,
        lpszClassName: class_name,
        ..Default::default()
    };
    unsafe {
        let _ = RegisterClassW(&wc);
    }

    let Ok(hwnd) = (unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(hinstance),
            None,
        )
    }) else {
        return;
    };

    let listener_registered = unsafe { AddClipboardFormatListener(hwnd).is_ok() };
    let _window_guard = MessageWindowGuard {
        hwnd,
        listener_registered,
    };
    if !listener_registered {
        return;
    }

    let mut last_sequence = unsafe { GetClipboardSequenceNumber() };

    let mut msg = MSG::default();
    loop {
        let status = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if status.0 <= 0 {
            break;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !CLIPBOARD_DIRTY.with(|flag| flag.replace(false)) {
            continue;
        }

        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq == last_sequence {
            continue;
        }
        last_sequence = seq;

        if paused.load(Ordering::Relaxed) {
            continue;
        }

        if let Some(captured) = capture_once() {
            ingest_captured_content(&app, &history, captured);
        }
    }
}

#[cfg(not(windows))]
pub(super) fn run_watcher(
    app: AppHandle,
    history: Arc<Mutex<ClipboardHistory>>,
    paused: Arc<AtomicBool>,
) {
    let mut last_hash: Option<u64> = None;

    loop {
        std::thread::sleep(Duration::from_millis(750));
        if paused.load(Ordering::Relaxed) {
            continue;
        }
        let Ok(mut clipboard) = Clipboard::new() else {
            continue;
        };

        if let Ok(text) = clipboard.get_text()
            && !text.trim().is_empty()
        {
            let trimmed = text.trim();
            let hash = if extract_http_url_host(trimmed).is_some() {
                hash_typed_bytes(2u8, trimmed.as_bytes())
            } else {
                hash_typed_bytes(1u8, text.as_bytes())
            };
            if last_hash != Some(hash) {
                last_hash = Some(hash);
                ingest_captured_content(
                    &app,
                    &history,
                    CapturedContent::Text {
                        plain: text,
                        html: None,
                    },
                );
            }
            continue;
        }

        if let Ok(img) = clipboard.get_image()
            && let (Ok(width), Ok(height)) = (u32::try_from(img.width), u32::try_from(img.height))
        {
            let rgba = img.bytes.into_owned();
            let hash = hash_typed_bytes(3u8, &rgba);
            if last_hash != Some(hash) {
                last_hash = Some(hash);
                ingest_captured_content(
                    &app,
                    &history,
                    CapturedContent::Image {
                        width,
                        height,
                        rgba,
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_supported_dropped_image_extensions() {
        assert!(is_supported_dropped_image_extension(Path::new("photo.png")));
        assert!(is_supported_dropped_image_extension(Path::new("PHOTO.JPG")));
        assert!(is_supported_dropped_image_extension(Path::new(
            "banner.WebP"
        )));
        assert!(is_supported_dropped_image_extension(Path::new(
            "screen.avif"
        )));
        assert!(!is_supported_dropped_image_extension(Path::new(
            "notes.txt"
        )));
        assert!(!is_supported_dropped_image_extension(Path::new(
            "archive.zip"
        )));
        assert!(!is_supported_dropped_image_extension(Path::new(
            "no_extension"
        )));
    }

    #[test]
    fn loads_valid_dropped_png_and_rejects_invalid_inputs() {
        let mut dir = std::env::temp_dir();
        dir.push(format!("noku_clip_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);

        let png_path = dir.join("sample.png");
        let img = RgbaImage::from_pixel(12, 8, image::Rgba([20, 40, 200, 255]));
        img.save(&png_path).unwrap();

        let captured = load_dropped_image_file(&png_path);
        assert!(matches!(
            captured,
            Some(CapturedContent::Image {
                width: 12,
                height: 8,
                ref rgba
            }) if rgba.len() == 12 * 8 * 4
        ));

        let txt_path = dir.join("sample.txt");
        std::fs::write(&txt_path, b"hello").unwrap();
        assert!(load_dropped_image_file(&txt_path).is_none());

        let corrupt_path = dir.join("corrupt.png");
        std::fs::write(&corrupt_path, b"not a png").unwrap();
        assert!(load_dropped_image_file(&corrupt_path).is_none());

        assert!(load_dropped_image_file(Path::new(r"\\server\share\image.png")).is_none());
        assert!(load_dropped_image_file(&dir.join("missing.png")).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
