use arboard::{Clipboard, ImageData};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, Limits,
    RgbaImage,
};
use serde::Serialize;
use std::borrow::Cow;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

pub const MAX_HISTORY_ITEMS: usize = 20;
const MAX_TEXT_BYTES: usize = 256 * 1024;
const MAX_HTML_BYTES: usize = 512 * 1024;
const MAX_RAW_CF_HTML_BYTES: usize = 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 8_192;
const MAX_IMAGE_RAW_BYTES: usize = 64 * 1024 * 1024;
const MAX_TOTAL_IMAGE_BYTES: usize = 32 * 1024 * 1024;
const MAX_DROPPED_IMAGE_FILE_BYTES: u64 = 32 * 1024 * 1024;
const THUMBNAIL_MAX_SIDE: u32 = 240;
const DETAIL_IMAGE_MAX_SIDE: u32 = 960;
const DETAIL_IMAGE_DIRECT_MAX_BYTES: usize = 2 * 1024 * 1024;
const DETAIL_TEXT_MAX_CHARS: usize = 32_768;
const PREVIEW_MAX_CHARS: usize = 360;
const SELF_WRITE_ECHO_WINDOW_MS: u64 = 1_500;
const CLIPBOARD_EVENT_NAME: &str = "clipboard-updated";
const SUPPORTED_DROPPED_IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "tiff", "tif", "qoi", "tga", "avif",
];

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ClipboardKind {
    Text,
    Url,
    Image,
}

#[derive(Debug, Clone)]
enum StoredPayload {
    Text {
        plain: String,
        html: Option<String>,
        line_count: usize,
        char_count: usize,
    },
    Url {
        url: String,
        host: String,
        html: Option<String>,
    },
    Image {
        png_bytes: Vec<u8>,
        width: u32,
        height: u32,
        thumbnail: String,
    },
}

#[derive(Debug, Clone)]
struct ClipboardEntry {
    id: u64,
    hash: u64,
    copied_at_ms: u64,
    payload: StoredPayload,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItemSummary {
    pub id: u64,
    pub kind: ClipboardKind,
    pub preview: String,
    pub char_count: usize,
    pub line_count: usize,
    pub has_rich_html: bool,
    pub url_host: Option<String>,
    pub image_width: Option<u32>,
    pub image_height: Option<u32>,
    pub image_bytes: Option<usize>,
    pub thumbnail: Option<String>,
    pub copied_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardSnapshot {
    pub items: Vec<ClipboardItemSummary>,
    pub paused: bool,
    pub capacity: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardItemDetail {
    pub id: u64,
    pub kind: ClipboardKind,
    pub full_text: Option<String>,
    pub truncated: bool,
    pub image_data_url: Option<String>,
}

enum DetailSource {
    Text {
        id: u64,
        plain: String,
    },
    Url {
        id: u64,
        url: String,
    },
    Image {
        id: u64,
        png_bytes: Vec<u8>,
        width: u32,
        height: u32,
        thumbnail: String,
    },
}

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

#[derive(Debug, Clone)]
enum CopyPayload {
    PlainText(String),
    RichHtml { html: String, plain: String },
    ImagePng(Vec<u8>),
}

struct PendingSelfWrite {
    hash: u64,
    recorded_at: Instant,
}

pub struct ClipboardHistory {
    entries: VecDeque<ClipboardEntry>,
    next_id: u64,
    max_items: usize,
    max_total_image_bytes: usize,
    pending_self_write: Option<PendingSelfWrite>,
}

impl ClipboardHistory {
    pub fn new(max_items: usize, max_total_image_bytes: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_items),
            next_id: 1,
            max_items: max_items.max(1),
            max_total_image_bytes,
            pending_self_write: None,
        }
    }

    pub fn record_self_write(&mut self, hash: u64, now: Instant) {
        self.pending_self_write = Some(PendingSelfWrite {
            hash,
            recorded_at: now,
        });
    }

    pub fn consume_if_self_write(&mut self, hash: u64, now: Instant) -> bool {
        let Some(pending) = &self.pending_self_write else {
            return false;
        };
        if now.duration_since(pending.recorded_at)
            > Duration::from_millis(SELF_WRITE_ECHO_WINDOW_MS)
        {
            self.pending_self_write = None;
            return false;
        }
        if pending.hash == hash {
            self.pending_self_write = None;
            return true;
        }
        false
    }

    pub fn push_text(
        &mut self,
        plain: String,
        html: Option<String>,
        copied_at_ms: u64,
    ) -> Option<u64> {
        if plain.is_empty() || plain.len() > MAX_TEXT_BYTES || plain.trim().is_empty() {
            return None;
        }
        let clean_html = html.filter(|fragment| {
            let trimmed = fragment.trim();
            !trimmed.is_empty()
                && fragment.len() <= MAX_HTML_BYTES
                && trimmed.contains('<')
                && trimmed.contains('>')
        });
        let trimmed = plain.trim();
        let (kind_tag, payload) = if let Some(host) = extract_http_url_host(trimmed) {
            (
                2u8,
                StoredPayload::Url {
                    url: trimmed.to_string(),
                    host,
                    html: clean_html,
                },
            )
        } else {
            let line_count = plain.lines().count().max(1);
            let char_count = plain.chars().count();
            (
                1u8,
                StoredPayload::Text {
                    plain,
                    html: clean_html,
                    line_count,
                    char_count,
                },
            )
        };
        let hash = match &payload {
            StoredPayload::Text { plain, .. } => hash_typed_bytes(kind_tag, plain.as_bytes()),
            StoredPayload::Url { url, .. } => hash_typed_bytes(kind_tag, url.as_bytes()),
            StoredPayload::Image { .. } => unreachable!(),
        };
        Some(self.upsert(hash, payload, copied_at_ms))
    }

    pub fn push_encoded_image(
        &mut self,
        png_bytes: Vec<u8>,
        width: u32,
        height: u32,
        thumbnail: String,
        copied_at_ms: u64,
    ) -> Option<u64> {
        if png_bytes.is_empty() || png_bytes.len() > self.max_total_image_bytes {
            return None;
        }
        let hash = hash_typed_bytes(3u8, &png_bytes);
        let payload = StoredPayload::Image {
            png_bytes,
            width,
            height,
            thumbnail,
        };
        Some(self.upsert(hash, payload, copied_at_ms))
    }

    fn upsert(&mut self, hash: u64, payload: StoredPayload, copied_at_ms: u64) -> u64 {
        if let Some(pos) = self.entries.iter().position(|entry| entry.hash == hash)
            && let Some(mut existing) = self.entries.remove(pos)
        {
            existing.copied_at_ms = copied_at_ms;
            match (&mut existing.payload, payload) {
                (
                    StoredPayload::Text { html: old_html, .. },
                    StoredPayload::Text { html: new_html, .. },
                )
                | (
                    StoredPayload::Url { html: old_html, .. },
                    StoredPayload::Url { html: new_html, .. },
                ) if new_html.is_some() => {
                    *old_html = new_html;
                }
                _ => {}
            }
            let id = existing.id;
            self.entries.push_front(existing);
            return id;
        }

        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries.push_front(ClipboardEntry {
            id,
            hash,
            copied_at_ms,
            payload,
        });
        self.enforce_limits();
        id
    }

    fn enforce_limits(&mut self) {
        while self.entries.len() > self.max_items {
            self.entries.pop_back();
        }
        while self.total_image_bytes() > self.max_total_image_bytes {
            let Some(oldest_image_idx) = self
                .entries
                .iter()
                .rposition(|entry| matches!(entry.payload, StoredPayload::Image { .. }))
            else {
                break;
            };
            if oldest_image_idx == 0 {
                break;
            }
            self.entries.remove(oldest_image_idx);
        }
    }

    fn total_image_bytes(&self) -> usize {
        self.entries
            .iter()
            .map(|entry| match &entry.payload {
                StoredPayload::Image { png_bytes, .. } => png_bytes.len(),
                _ => 0,
            })
            .sum()
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let Some(pos) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        self.entries.remove(pos);
        true
    }

    pub fn clear(&mut self) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        self.entries.clear();
        true
    }

    fn prepare_copy(
        &mut self,
        id: u64,
        plain_text: bool,
        copied_at_ms: u64,
    ) -> Option<(CopyPayload, u64)> {
        let pos = self.entries.iter().position(|entry| entry.id == id)?;
        let mut entry = self.entries.remove(pos)?;
        entry.copied_at_ms = copied_at_ms;
        let hash = entry.hash;
        let copy_payload = match &entry.payload {
            StoredPayload::Text { plain, html, .. } => {
                if !plain_text {
                    if let Some(fragment) = html {
                        CopyPayload::RichHtml {
                            html: fragment.clone(),
                            plain: plain.clone(),
                        }
                    } else {
                        CopyPayload::PlainText(plain.clone())
                    }
                } else {
                    CopyPayload::PlainText(plain.clone())
                }
            }
            StoredPayload::Url { url, html, .. } => {
                if !plain_text {
                    if let Some(fragment) = html {
                        CopyPayload::RichHtml {
                            html: fragment.clone(),
                            plain: url.clone(),
                        }
                    } else {
                        CopyPayload::PlainText(url.clone())
                    }
                } else {
                    CopyPayload::PlainText(url.clone())
                }
            }
            StoredPayload::Image { png_bytes, .. } => CopyPayload::ImagePng(png_bytes.clone()),
        };
        self.entries.push_front(entry);
        Some((copy_payload, hash))
    }

    fn find_url(&self, id: u64) -> Option<String> {
        self.entries.iter().find_map(|entry| {
            if entry.id != id {
                return None;
            }
            match &entry.payload {
                StoredPayload::Url { url, .. } => Some(url.clone()),
                _ => None,
            }
        })
    }

    pub fn summaries(&self) -> Vec<ClipboardItemSummary> {
        self.entries.iter().map(summarize_entry).collect()
    }

    fn detail_source(&self, id: u64) -> Option<DetailSource> {
        let entry = self.entries.iter().find(|entry| entry.id == id)?;
        Some(match &entry.payload {
            StoredPayload::Text { plain, .. } => DetailSource::Text {
                id: entry.id,
                plain: plain.clone(),
            },
            StoredPayload::Url { url, .. } => DetailSource::Url {
                id: entry.id,
                url: url.clone(),
            },
            StoredPayload::Image {
                png_bytes,
                width,
                height,
                thumbnail,
            } => DetailSource::Image {
                id: entry.id,
                png_bytes: png_bytes.clone(),
                width: *width,
                height: *height,
                thumbnail: thumbnail.clone(),
            },
        })
    }
}

pub struct ClipboardManager {
    history: Arc<Mutex<ClipboardHistory>>,
    paused: Arc<AtomicBool>,
}

impl ClipboardManager {
    pub fn new() -> Self {
        Self {
            history: Arc::new(Mutex::new(ClipboardHistory::new(
                MAX_HISTORY_ITEMS,
                MAX_TOTAL_IMAGE_BYTES,
            ))),
            paused: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn snapshot(&self) -> ClipboardSnapshot {
        let items = self
            .history
            .lock()
            .map(|guard| guard.summaries())
            .unwrap_or_default();
        ClipboardSnapshot {
            items,
            paused: self.paused.load(Ordering::Relaxed),
            capacity: MAX_HISTORY_ITEMS,
        }
    }

    pub fn start(&self, app: AppHandle) {
        let history = Arc::clone(&self.history);
        let paused = Arc::clone(&self.paused);
        std::thread::Builder::new()
            .name(String::from("noku-clipboard-worker"))
            .spawn(move || {
                run_watcher(app, history, paused);
            })
            .ok();
    }

    fn emit_update(&self, app: &AppHandle) {
        let snapshot = self.snapshot();
        let _ = app.emit(CLIPBOARD_EVENT_NAME, snapshot);
    }
}

#[tauri::command]
pub fn get_clipboard_state(manager: State<'_, ClipboardManager>) -> ClipboardSnapshot {
    manager.snapshot()
}

#[tauri::command]
pub async fn get_clipboard_item_detail(
    manager: State<'_, ClipboardManager>,
    id: u64,
) -> Result<ClipboardItemDetail, String> {
    let source = {
        let guard = manager
            .history
            .lock()
            .map_err(|_| String::from("Failed to lock clipboard history"))?;
        guard
            .detail_source(id)
            .ok_or_else(|| String::from("Clipboard item not found"))?
    };

    match source {
        DetailSource::Image { .. } => {
            tauri::async_runtime::spawn_blocking(move || build_item_detail(source))
                .await
                .map_err(|err| format!("Clipboard preview task failed: {err}"))
        }
        other => Ok(build_item_detail(other)),
    }
}

#[tauri::command]
pub async fn copy_clipboard_item(
    app: AppHandle,
    manager: State<'_, ClipboardManager>,
    id: u64,
    plain_text: bool,
) -> Result<(), String> {
    let (payload, hash) = {
        let mut guard = manager
            .history
            .lock()
            .map_err(|_| String::from("Failed to lock clipboard history"))?;
        let Some(prepared) = guard.prepare_copy(id, plain_text, now_unix_ms()) else {
            return Err(String::from("Clipboard item not found"));
        };
        guard.record_self_write(prepared.1, Instant::now());
        prepared
    };

    let write_result = tauri::async_runtime::spawn_blocking(move || write_payload_to_os(payload))
        .await
        .map_err(|err| format!("Clipboard write task failed: {err}"))?;

    if let Err(err) = write_result {
        if let Ok(mut guard) = manager.history.lock() {
            guard.consume_if_self_write(hash, Instant::now());
        }
        return Err(err);
    }

    manager.emit_update(&app);
    Ok(())
}

#[tauri::command]
pub async fn copy_scratchpad_text(
    manager: State<'_, ClipboardManager>,
    text: String,
) -> Result<(), String> {
    if text.is_empty() {
        return Err(String::from("Scratchpad is empty"));
    }
    if text.len() > MAX_TEXT_BYTES {
        return Err(String::from("Scratchpad text exceeds size limit"));
    }

    let trimmed = text.trim();
    let hash = if extract_http_url_host(trimmed).is_some() {
        hash_typed_bytes(2u8, trimmed.as_bytes())
    } else {
        hash_typed_bytes(1u8, text.as_bytes())
    };

    if let Ok(mut guard) = manager.history.lock() {
        guard.record_self_write(hash, Instant::now());
    }

    tauri::async_runtime::spawn_blocking(move || write_payload_to_os(CopyPayload::PlainText(text)))
        .await
        .map_err(|err| format!("Clipboard write task failed: {err}"))?
}

#[tauri::command]
pub fn remove_clipboard_item(
    app: AppHandle,
    manager: State<'_, ClipboardManager>,
    id: u64,
) -> Result<ClipboardSnapshot, String> {
    let changed = manager
        .history
        .lock()
        .map_err(|_| String::from("Failed to lock clipboard history"))?
        .remove(id);
    if changed {
        manager.emit_update(&app);
    }
    Ok(manager.snapshot())
}

#[tauri::command]
pub fn clear_clipboard_history(
    app: AppHandle,
    manager: State<'_, ClipboardManager>,
) -> Result<ClipboardSnapshot, String> {
    let changed = manager
        .history
        .lock()
        .map_err(|_| String::from("Failed to lock clipboard history"))?
        .clear();
    if changed {
        manager.emit_update(&app);
    }
    Ok(manager.snapshot())
}

#[tauri::command]
pub fn set_clipboard_paused(
    app: AppHandle,
    manager: State<'_, ClipboardManager>,
    paused: bool,
) -> ClipboardSnapshot {
    manager.paused.store(paused, Ordering::Relaxed);
    manager.emit_update(&app);
    manager.snapshot()
}

#[tauri::command]
pub fn open_clipboard_url(
    app: AppHandle,
    manager: State<'_, ClipboardManager>,
    id: u64,
) -> Result<(), String> {
    let url = manager
        .history
        .lock()
        .map_err(|_| String::from("Failed to lock clipboard history"))?
        .find_url(id)
        .ok_or_else(|| String::from("Clipboard URL not found"))?;

    if extract_http_url_host(&url).is_none() {
        return Err(String::from("Only HTTP and HTTPS URLs can be opened"));
    }

    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|err| format!("Failed to open URL: {err}"))
}

fn write_payload_to_os(payload: CopyPayload) -> Result<(), String> {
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

fn build_item_detail(source: DetailSource) -> ClipboardItemDetail {
    match source {
        DetailSource::Text { id, plain } => {
            let (text, truncated) = truncate_detail_text(&plain, DETAIL_TEXT_MAX_CHARS);
            ClipboardItemDetail {
                id,
                kind: ClipboardKind::Text,
                full_text: Some(text),
                truncated,
                image_data_url: None,
            }
        }
        DetailSource::Url { id, url } => ClipboardItemDetail {
            id,
            kind: ClipboardKind::Url,
            full_text: Some(url),
            truncated: false,
            image_data_url: None,
        },
        DetailSource::Image {
            id,
            png_bytes,
            width,
            height,
            thumbnail,
        } => {
            let image_data_url =
                encode_detail_image(&png_bytes, width, height).unwrap_or(thumbnail);
            ClipboardItemDetail {
                id,
                kind: ClipboardKind::Image,
                full_text: None,
                truncated: false,
                image_data_url: Some(image_data_url),
            }
        }
    }
}

fn truncate_detail_text(text: &str, max_chars: usize) -> (String, bool) {
    let mut iter = text.char_indices();
    match iter.nth(max_chars) {
        Some((byte_idx, _)) => (text[..byte_idx].to_string(), true),
        None => (text.to_string(), false),
    }
}

fn encode_detail_image(png_bytes: &[u8], width: u32, height: u32) -> Option<String> {
    if width <= DETAIL_IMAGE_MAX_SIDE
        && height <= DETAIL_IMAGE_MAX_SIDE
        && png_bytes.len() <= DETAIL_IMAGE_DIRECT_MAX_BYTES
    {
        return Some(format!(
            "data:image/png;base64,{}",
            BASE64_STANDARD.encode(png_bytes)
        ));
    }

    let decoded = image::load_from_memory_with_format(png_bytes, ImageFormat::Png).ok()?;
    let preview = decoded
        .thumbnail(DETAIL_IMAGE_MAX_SIDE, DETAIL_IMAGE_MAX_SIDE)
        .to_rgba8();

    let mut out_png = Vec::new();
    let encoder =
        PngEncoder::new_with_quality(&mut out_png, CompressionType::Fast, PngFilterType::Sub);
    encoder
        .write_image(
            preview.as_raw(),
            preview.width(),
            preview.height(),
            ExtendedColorType::Rgba8,
        )
        .ok()?;

    Some(format!(
        "data:image/png;base64,{}",
        BASE64_STANDARD.encode(&out_png)
    ))
}

fn summarize_entry(entry: &ClipboardEntry) -> ClipboardItemSummary {
    match &entry.payload {
        StoredPayload::Text {
            plain,
            html,
            line_count,
            char_count,
        } => ClipboardItemSummary {
            id: entry.id,
            kind: ClipboardKind::Text,
            preview: build_single_line_preview(plain, PREVIEW_MAX_CHARS),
            char_count: *char_count,
            line_count: *line_count,
            has_rich_html: html.is_some(),
            url_host: None,
            image_width: None,
            image_height: None,
            image_bytes: None,
            thumbnail: None,
            copied_at_ms: entry.copied_at_ms,
        },
        StoredPayload::Url { url, host, html } => ClipboardItemSummary {
            id: entry.id,
            kind: ClipboardKind::Url,
            preview: build_single_line_preview(url, PREVIEW_MAX_CHARS),
            char_count: url.chars().count(),
            line_count: 1,
            has_rich_html: html.is_some(),
            url_host: Some(host.clone()),
            image_width: None,
            image_height: None,
            image_bytes: None,
            thumbnail: None,
            copied_at_ms: entry.copied_at_ms,
        },
        StoredPayload::Image {
            png_bytes,
            width,
            height,
            thumbnail,
        } => ClipboardItemSummary {
            id: entry.id,
            kind: ClipboardKind::Image,
            preview: format!("{width}x{height} image"),
            char_count: 0,
            line_count: 0,
            has_rich_html: false,
            url_host: None,
            image_width: Some(*width),
            image_height: Some(*height),
            image_bytes: Some(png_bytes.len()),
            thumbnail: Some(thumbnail.clone()),
            copied_at_ms: entry.copied_at_ms,
        },
    }
}

pub fn hash_typed_bytes(kind_tag: u8, bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    hash ^= u64::from(kind_tag);
    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn build_single_line_preview(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    let mut prev_space = false;
    let mut count = 0usize;
    let mut truncated = false;

    for ch in text.trim().chars() {
        let normalized = if ch.is_whitespace() { ' ' } else { ch };
        if normalized == ' ' {
            if prev_space {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        if count >= max_chars {
            truncated = true;
            break;
        }
        out.push(normalized);
        count += 1;
    }

    if truncated {
        let trimmed = out.trim_end();
        let mut final_str = trimmed.to_string();
        final_str.push('…');
        final_str
    } else {
        out
    }
}

pub fn extract_http_url_host(candidate: &str) -> Option<String> {
    if candidate.is_empty() || candidate.len() > 2048 || candidate.chars().any(char::is_whitespace)
    {
        return None;
    }

    let rest = candidate
        .strip_prefix("https://")
        .or_else(|| candidate.strip_prefix("http://"))?;

    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() {
        return None;
    }

    let host_port = authority.rsplit('@').next()?;
    if host_port.is_empty() {
        return None;
    }

    let host = if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        &host_port[1..end]
    } else {
        host_port.split(':').next()?
    };

    if host.is_empty() {
        return None;
    }

    let is_localhost = host.eq_ignore_ascii_case("localhost");
    let has_dot = host.contains('.') && !host.starts_with('.') && !host.ends_with('.');
    let is_ipv6 = host.contains(':');
    if !is_localhost && !has_dot && !is_ipv6 {
        return None;
    }

    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
    {
        return None;
    }

    let display = host.strip_prefix("www.").unwrap_or(host);
    Some(display.to_ascii_lowercase())
}

pub fn extract_cf_html_fragment(raw_bytes: &[u8]) -> Option<String> {
    if raw_bytes.is_empty() || raw_bytes.len() > MAX_RAW_CF_HTML_BYTES {
        return None;
    }
    let nul_end = raw_bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(raw_bytes.len());
    let payload = &raw_bytes[..nul_end];
    let header_scan_len = payload.len().min(1024);
    let header_text = String::from_utf8_lossy(&payload[..header_scan_len]);

    let mut start_fragment: Option<usize> = None;
    let mut end_fragment: Option<usize> = None;
    let mut start_html: Option<usize> = None;
    let mut end_html: Option<usize> = None;

    for line in header_text.lines() {
        if let Some(val) = line.strip_prefix("StartFragment:") {
            start_fragment = val.trim().parse::<usize>().ok();
        } else if let Some(val) = line.strip_prefix("EndFragment:") {
            end_fragment = val.trim().parse::<usize>().ok();
        } else if let Some(val) = line.strip_prefix("StartHTML:") {
            start_html = val.trim().parse::<usize>().ok();
        } else if let Some(val) = line.strip_prefix("EndHTML:") {
            end_html = val.trim().parse::<usize>().ok();
        }
    }

    let (start, end) = match (start_fragment, end_fragment) {
        (Some(s), Some(e)) if s < e && e <= payload.len() => (s, e),
        _ => match (start_html, end_html) {
            (Some(s), Some(e)) if s < e && e <= payload.len() => (s, e),
            _ => return None,
        },
    };

    if end - start > MAX_HTML_BYTES {
        return None;
    }

    let fragment = std::str::from_utf8(&payload[start..end]).ok()?.trim();
    if fragment.is_empty() || !fragment.contains('<') || !fragment.contains('>') {
        return None;
    }

    Some(fragment.to_string())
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

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(windows)]
fn run_watcher(app: AppHandle, history: Arc<Mutex<ClipboardHistory>>, paused: Arc<AtomicBool>) {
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
fn run_watcher(app: AppHandle, history: Arc<Mutex<ClipboardHistory>>, paused: Arc<AtomicBool>) {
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
    fn enforces_fifo_capacity_limit() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        for idx in 0..25 {
            history.push_text(format!("snippet-{idx}"), None, idx as u64);
        }
        let summaries = history.summaries();
        assert_eq!(summaries.len(), 20);
        assert_eq!(summaries[0].preview, "snippet-24");
        assert_eq!(summaries[19].preview, "snippet-5");
    }

    #[test]
    fn deduplicates_and_promotes_existing_entry_to_front() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let first_id = history.push_text(String::from("alpha"), None, 100).unwrap();
        history.push_text(String::from("beta"), None, 200).unwrap();
        let promoted_id = history
            .push_text(
                String::from("alpha"),
                Some(String::from("<b>alpha</b>")),
                300,
            )
            .unwrap();

        assert_eq!(first_id, promoted_id);
        let summaries = history.summaries();
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].id, first_id);
        assert_eq!(summaries[0].copied_at_ms, 300);
        assert!(summaries[0].has_rich_html);
    }

    #[test]
    fn classifies_http_and_https_urls_and_rejects_unsafe_or_multiline() {
        assert_eq!(
            extract_http_url_host("https://www.github.com/tauri-apps/tauri"),
            Some(String::from("github.com"))
        );
        assert_eq!(
            extract_http_url_host("http://localhost:1420/dashboard"),
            Some(String::from("localhost"))
        );
        assert_eq!(extract_http_url_host("javascript:alert(1)"), None);
        assert_eq!(extract_http_url_host("file:///C:/Windows/System32"), None);
        assert_eq!(
            extract_http_url_host("https://example.com\nsecond line"),
            None
        );
        assert_eq!(extract_http_url_host("https://notadomain"), None);
    }

    #[test]
    fn builds_utf8_safe_single_line_preview() {
        let sample = "  hello\n\tworld   🚀🔥✨  ";
        assert_eq!(build_single_line_preview(sample, 100), "hello world 🚀🔥✨");

        let truncated = build_single_line_preview("🦀🚀✨🔥💎", 3);
        assert_eq!(truncated, "🦀🚀✨…");
    }

    #[test]
    fn extracts_cf_html_fragment_safely() {
        let fragment = "<b>Hello Rust</b>";
        let prefix = "<html><body><!--StartFragment-->";
        let suffix = "<!--EndFragment--></body></html>";
        let header_placeholder = "Version:0.9\r\nStartHTML:00000000\r\nEndHTML:00000000\r\nStartFragment:00000000\r\nEndFragment:00000000\r\n";
        let start_html = header_placeholder.len();
        let start_frag = start_html + prefix.len();
        let end_frag = start_frag + fragment.len();
        let end_html = end_frag + suffix.len();
        let raw = format!(
            "Version:0.9\r\nStartHTML:{start_html:08}\r\nEndHTML:{end_html:08}\r\nStartFragment:{start_frag:08}\r\nEndFragment:{end_frag:08}\r\n{prefix}{fragment}{suffix}\0"
        );

        assert_eq!(
            extract_cf_html_fragment(raw.as_bytes()),
            Some(String::from("<b>Hello Rust</b>"))
        );
        assert_eq!(
            extract_cf_html_fragment(b"plain text without headers"),
            None
        );
        assert_eq!(
            extract_cf_html_fragment(b"StartFragment:999\r\nEndFragment:1000\r\nshort"),
            None
        );
    }

    #[test]
    fn evicts_oldest_images_when_byte_budget_exceeded() {
        let mut history = ClipboardHistory::new(20, 100);
        let first = history
            .push_encoded_image(
                vec![1; 60],
                10,
                10,
                String::from("data:image/png;base64,a"),
                1,
            )
            .unwrap();
        let second = history
            .push_encoded_image(
                vec![2; 60],
                20,
                20,
                String::from("data:image/png;base64,b"),
                2,
            )
            .unwrap();

        let summaries = history.summaries();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, second);
        assert_ne!(summaries[0].id, first);
    }

    #[test]
    fn suppresses_self_write_echo_within_window() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let hash = hash_typed_bytes(1, b"hello");
        let now = Instant::now();
        history.record_self_write(hash, now);

        assert!(history.consume_if_self_write(hash, now + Duration::from_millis(100)));
        assert!(!history.consume_if_self_write(hash, now + Duration::from_millis(200)));
    }

    #[test]
    fn prepares_rich_and_plain_copy_modes() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let id = history
            .push_text(
                String::from("const x = 1;"),
                Some(String::from("<code>const x = 1;</code>")),
                10,
            )
            .unwrap();

        let (rich, _) = history.prepare_copy(id, false, 20).unwrap();
        assert!(matches!(rich, CopyPayload::RichHtml { .. }));

        let (plain, _) = history.prepare_copy(id, true, 30).unwrap();
        assert!(matches!(plain, CopyPayload::PlainText(ref s) if s == "const x = 1;"));
    }

    #[test]
    fn builds_full_detail_for_text_url_and_image() {
        let mut history = ClipboardHistory::new(20, MAX_TOTAL_IMAGE_BYTES);
        let text_id = history
            .push_text(String::from("line 1\nline 2\nline 3"), None, 10)
            .unwrap();
        let url_id = history
            .push_text(String::from("https://github.com/Xuerns/Noku"), None, 20)
            .unwrap();
        let img_id = history
            .push_encoded_image(
                vec![1, 2, 3, 4],
                120,
                40,
                String::from("data:image/png;base64,thumb"),
                30,
            )
            .unwrap();

        let text_detail = build_item_detail(history.detail_source(text_id).unwrap());
        assert_eq!(text_detail.kind, ClipboardKind::Text);
        assert_eq!(
            text_detail.full_text.as_deref(),
            Some("line 1\nline 2\nline 3")
        );
        assert!(!text_detail.truncated);

        let url_detail = build_item_detail(history.detail_source(url_id).unwrap());
        assert_eq!(url_detail.kind, ClipboardKind::Url);
        assert_eq!(
            url_detail.full_text.as_deref(),
            Some("https://github.com/Xuerns/Noku")
        );

        let img_detail = build_item_detail(history.detail_source(img_id).unwrap());
        assert_eq!(img_detail.kind, ClipboardKind::Image);
        assert!(
            img_detail
                .image_data_url
                .as_deref()
                .is_some_and(|url| url.starts_with("data:image/png;base64,"))
        );
    }

    #[test]
    fn truncates_detail_text_at_char_boundary() {
        let (out, truncated) = truncate_detail_text("abcdef", 4);
        assert_eq!(out, "abcd");
        assert!(truncated);

        let (exact, exact_truncated) = truncate_detail_text("abcd", 4);
        assert_eq!(exact, "abcd");
        assert!(!exact_truncated);
    }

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
