use super::{WallpaperManager, platform};
use base64::Engine as _;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageReader, Limits};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Manager};

pub(super) const MAX_THUMB_CACHE_ENTRIES: usize = 120;
pub(super) const MAX_PREVIEW_CACHE_ENTRIES: usize = 16;
pub(super) const DEFAULT_PAGE_SIZE: usize = 6;

const SUPPORTED_WALLPAPER_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "avif", "qoi", "tif", "tiff",
];
const NATIVE_WINDOWS_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "bmp"];
const MAX_WALLPAPER_FILE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_IMAGE_DIMENSION: u32 = 16_384;
const MAX_DECODE_ALLOC_BYTES: u64 = 128 * 1024 * 1024;
const MAX_WALLPAPER_THREADS: usize = 4;
const THUMB_WIDTH: u32 = 320;
const THUMB_HEIGHT: u32 = 180;
const THUMB_JPEG_QUALITY: u8 = 80;
const PREVIEW_MAX_WIDTH: u32 = 640;
const PREVIEW_MAX_HEIGHT: u32 = 360;
const PREVIEW_JPEG_QUALITY: u8 = 86;
const MAX_PAGE_SIZE: usize = 24;
const CONFIG_FILE_NAME: &str = "wallpaper.json";
const TRANSCODED_FILE_NAME: &str = "noku-active-wallpaper.png";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperFitMode {
    #[default]
    Fill,
    Fit,
    Stretch,
    Center,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperSort {
    #[default]
    Newest,
    Name,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WallpaperConfig {
    pub(super) directory: Option<String>,
    #[serde(default)]
    pub(super) fit_mode: WallpaperFitMode,
    pub(super) active_source_path: Option<String>,
    pub(super) transcoded_output_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct CacheKey {
    pub(super) path: PathBuf,
    pub(super) modified_ms: u64,
    pub(super) size_bytes: u64,
}

#[derive(Debug, Clone)]
pub(super) struct CachedRender {
    pub(super) data_url: String,
    pub(super) width: u32,
    pub(super) height: u32,
}

#[derive(Debug, Clone)]
struct ScannedEntry {
    path: PathBuf,
    display_path: String,
    file_name: String,
    format: String,
    size_bytes: u64,
    modified_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperItem {
    pub path: String,
    pub file_name: String,
    pub format: String,
    pub size_bytes: u64,
    pub modified_ms: u64,
    pub width: u32,
    pub height: u32,
    pub thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperPageResponse {
    pub directory: Option<String>,
    pub directory_name: Option<String>,
    pub total_items: usize,
    pub page: usize,
    pub page_size: usize,
    pub total_pages: usize,
    pub active_path: Option<String>,
    pub fit_mode: WallpaperFitMode,
    pub items: Vec<WallpaperItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperPreviewResponse {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperApplyResult {
    pub active_path: String,
    pub fit_mode: WallpaperFitMode,
}

fn wallpaper_pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(MAX_WALLPAPER_THREADS))
            .unwrap_or(2);
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|idx| format!("noku-wallpaper-{idx}"))
            .build()
            .expect("failed to build wallpaper thread pool")
    })
}

fn config_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(CONFIG_FILE_NAME))
}

pub(super) fn load_config_from_disk(app: &AppHandle) -> Option<WallpaperConfig> {
    let path = config_path(app)?;
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str::<WallpaperConfig>(&raw).ok()
}

pub(super) fn save_config_to_disk(
    app: &AppHandle,
    config: &WallpaperConfig,
) -> Result<(), String> {
    let path = config_path(app).ok_or_else(|| String::from("Unable to locate config directory"))?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to prepare config directory: {err}"))?;
    }
    let payload = serde_json::to_string_pretty(config)
        .map_err(|err| format!("Failed to serialize wallpaper config: {err}"))?;
    fs::write(&path, payload).map_err(|err| format!("Failed to save wallpaper config: {err}"))
}

pub(super) fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        let bytes = stripped.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

fn normalize_path_key(path: &Path) -> String {
    let clean = strip_verbatim_prefix(path);
    #[cfg(target_os = "windows")]
    {
        clean.to_string_lossy().to_ascii_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        clean.to_string_lossy().into_owned()
    }
}

fn is_supported_extension(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if SUPPORTED_WALLPAPER_EXTENSIONS.contains(&ext.as_str()) {
        Some(ext)
    } else {
        None
    }
}

fn is_native_windows_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            NATIVE_WINDOWS_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

pub(super) fn validate_local_directory(path: &Path) -> Result<PathBuf, String> {
    if crate::converter::is_unc_or_network_path(path) {
        return Err(String::from("Network folders are not supported"));
    }
    let canonical =
        fs::canonicalize(path).map_err(|err| format!("Unable to access folder: {err}"))?;
    if crate::converter::is_unc_or_network_path(&canonical) {
        return Err(String::from("Network folders are not supported"));
    }
    if !canonical.is_dir() {
        return Err(String::from("Selected path is not a directory"));
    }
    Ok(canonical)
}

pub(super) fn resolve_authorized_wallpaper(dir: &Path, raw_path: &str) -> Result<PathBuf, String> {
    let candidate = PathBuf::from(raw_path);
    if crate::converter::is_unc_or_network_path(&candidate) {
        return Err(String::from("Network paths are not supported"));
    }
    let meta = fs::symlink_metadata(&candidate)
        .map_err(|err| format!("Unable to read wallpaper file: {err}"))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(String::from("Only local image files are supported"));
    }
    if meta.len() > MAX_WALLPAPER_FILE_BYTES {
        return Err(String::from("Wallpaper file exceeds size limit"));
    }
    let canonical_dir = validate_local_directory(dir)?;
    let canonical_file = fs::canonicalize(&candidate)
        .map_err(|err| format!("Unable to resolve wallpaper path: {err}"))?;
    if crate::converter::is_unc_or_network_path(&canonical_file) {
        return Err(String::from("Network paths are not supported"));
    }
    if canonical_file.parent() != Some(canonical_dir.as_path()) {
        return Err(String::from(
            "Wallpaper file is outside the configured directory",
        ));
    }
    if is_supported_extension(&canonical_file).is_none() {
        return Err(String::from("Unsupported wallpaper image format"));
    }
    Ok(canonical_file)
}

fn paginate_bounds(
    total_items: usize,
    requested_page: usize,
    requested_page_size: usize,
) -> (usize, usize, usize, usize, usize) {
    let page_size = if requested_page_size == 0 {
        DEFAULT_PAGE_SIZE
    } else {
        requested_page_size.clamp(1, MAX_PAGE_SIZE)
    };
    let total_pages = if total_items == 0 {
        1
    } else {
        total_items.div_ceil(page_size)
    };
    let page = requested_page.clamp(1, total_pages);
    let start = (page - 1).saturating_mul(page_size).min(total_items);
    let end = start.saturating_add(page_size).min(total_items);
    (page, page_size, total_pages, start, end)
}

fn scan_directory(dir: &Path, sort: WallpaperSort) -> Result<Vec<ScannedEntry>, String> {
    let canonical_dir = validate_local_directory(dir)?;
    let read_dir = fs::read_dir(&canonical_dir)
        .map_err(|err| format!("Failed to read wallpaper folder: {err}"))?;

    let mut entries = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() || !file_type.is_file() {
            continue;
        }
        let Some(ext) = is_supported_extension(&path) else {
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let size_bytes = meta.len();
        if size_bytes == 0 || size_bytes > MAX_WALLPAPER_FILE_BYTES {
            continue;
        }
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let file_name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("wallpaper")
            .to_string();
        let display_path = strip_verbatim_prefix(&path).to_string_lossy().into_owned();
        entries.push(ScannedEntry {
            path,
            display_path,
            file_name,
            format: ext.to_ascii_uppercase(),
            size_bytes,
            modified_ms,
        });
    }

    match sort {
        WallpaperSort::Newest => entries.sort_by(|a, b| {
            b.modified_ms.cmp(&a.modified_ms).then_with(|| {
                a.file_name
                    .to_ascii_lowercase()
                    .cmp(&b.file_name.to_ascii_lowercase())
            })
        }),
        WallpaperSort::Name => entries.sort_by(|a, b| {
            a.file_name
                .to_ascii_lowercase()
                .cmp(&b.file_name.to_ascii_lowercase())
        }),
    }

    Ok(entries)
}

fn decode_image_limited(path: &Path) -> Result<DynamicImage, String> {
    let mut reader = ImageReader::open(path)
        .map_err(|err| format!("Failed to open image: {err}"))?
        .with_guessed_format()
        .map_err(|err| format!("Failed to detect image format: {err}"))?;

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    reader.limits(limits);

    reader
        .decode()
        .map_err(|err| format!("Failed to decode image: {err}"))
}

fn encode_jpeg_data_url(image: &DynamicImage, quality: u8) -> Result<String, String> {
    let rgb = image.to_rgb8();
    let mut out = Cursor::new(Vec::new());
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
    encoder
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|err| format!("Failed to encode thumbnail: {err}"))?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(out.into_inner());
    Ok(format!("data:image/jpeg;base64,{encoded}"))
}

fn render_thumbnail(path: &Path) -> Result<CachedRender, String> {
    let decoded = decode_image_limited(path)?;
    let width = decoded.width();
    let height = decoded.height();
    let resized = decoded.resize_to_fill(THUMB_WIDTH, THUMB_HEIGHT, FilterType::Triangle);
    let data_url = encode_jpeg_data_url(&resized, THUMB_JPEG_QUALITY)?;
    Ok(CachedRender {
        data_url,
        width,
        height,
    })
}

pub(super) fn render_preview(path: &Path) -> Result<CachedRender, String> {
    let decoded = decode_image_limited(path)?;
    let width = decoded.width();
    let height = decoded.height();
    let resized = decoded.resize(PREVIEW_MAX_WIDTH, PREVIEW_MAX_HEIGHT, FilterType::Lanczos3);
    let data_url = encode_jpeg_data_url(&resized, PREVIEW_JPEG_QUALITY)?;
    Ok(CachedRender {
        data_url,
        width,
        height,
    })
}

pub(super) fn prepare_apply_path(
    app: &AppHandle,
    source: &Path,
) -> Result<(PathBuf, Option<String>), String> {
    let clean_source = strip_verbatim_prefix(source);
    if is_native_windows_extension(&clean_source) {
        return Ok((clean_source, None));
    }

    let decoded = decode_image_limited(source)?;
    let rgba = decoded.to_rgba8();
    let mut png_bytes = Cursor::new(Vec::new());
    PngEncoder::new(&mut png_bytes)
        .write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|err| format!("Failed to convert wallpaper to PNG: {err}"))?;

    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| format!("Unable to locate cache directory: {err}"))?;
    fs::create_dir_all(&cache_dir)
        .map_err(|err| format!("Failed to create cache directory: {err}"))?;

    let target = strip_verbatim_prefix(&cache_dir.join(TRANSCODED_FILE_NAME));
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&target)
        .map_err(|err| format!("Failed to write transcoded wallpaper: {err}"))?;
    file.write_all(&png_bytes.into_inner())
        .map_err(|err| format!("Failed to save transcoded wallpaper: {err}"))?;
    file.flush()
        .map_err(|err| format!("Failed to flush transcoded wallpaper: {err}"))?;

    let target_str = target.to_string_lossy().into_owned();
    Ok((target, Some(target_str)))
}

fn resolve_active_display_path(
    config: &WallpaperConfig,
    entries: &[ScannedEntry],
) -> Option<String> {
    let os_path = platform::get_current_wallpaper_path()?;
    let os_key = normalize_path_key(&os_path);

    if let Some(matched) = entries
        .iter()
        .find(|entry| normalize_path_key(&entry.path) == os_key)
    {
        return Some(matched.display_path.clone());
    }

    if let (Some(transcoded), Some(source)) = (
        config.transcoded_output_path.as_deref(),
        config.active_source_path.as_deref(),
    ) && normalize_path_key(Path::new(transcoded)) == os_key
    {
        let source_key = normalize_path_key(Path::new(source));
        if let Some(matched) = entries
            .iter()
            .find(|entry| normalize_path_key(&entry.path) == source_key)
        {
            return Some(matched.display_path.clone());
        }
    }

    None
}

pub(super) fn build_page_response(
    manager: &WallpaperManager,
    config: &WallpaperConfig,
    requested_page: usize,
    requested_page_size: usize,
    sort: WallpaperSort,
) -> Result<WallpaperPageResponse, String> {
    let Some(dir_str) = config.directory.as_deref() else {
        return Ok(WallpaperPageResponse {
            directory: None,
            directory_name: None,
            total_items: 0,
            page: 1,
            page_size: requested_page_size.clamp(1, MAX_PAGE_SIZE),
            total_pages: 1,
            active_path: None,
            fit_mode: config.fit_mode,
            items: Vec::new(),
        });
    };

    let dir_path = PathBuf::from(dir_str);
    let clean_dir = strip_verbatim_prefix(&dir_path);
    let directory_name = clean_dir
        .file_name()
        .and_then(|name| name.to_str())
        .map(String::from)
        .or_else(|| Some(clean_dir.to_string_lossy().into_owned()));

    let entries = scan_directory(&dir_path, sort)?;
    let total_items = entries.len();
    let (page, page_size, total_pages, start, end) =
        paginate_bounds(total_items, requested_page, requested_page_size);
    let active_path = resolve_active_display_path(config, &entries);
    let slice = &entries[start..end];

    let mut missing: Vec<(usize, ScannedEntry, CacheKey)> = Vec::new();
    let mut rendered: Vec<Option<CachedRender>> = vec![None; slice.len()];

    for (idx, entry) in slice.iter().enumerate() {
        let key = CacheKey {
            path: entry.path.clone(),
            modified_ms: entry.modified_ms,
            size_bytes: entry.size_bytes,
        };
        if let Some(cached) = manager.get_cached_thumb(&key) {
            rendered[idx] = Some(cached);
        } else {
            missing.push((idx, entry.clone(), key));
        }
    }

    if !missing.is_empty() {
        let computed: Vec<(usize, CacheKey, Option<CachedRender>)> =
            wallpaper_pool().install(|| {
                missing
                    .into_par_iter()
                    .map(|(idx, entry, key)| {
                        let result = render_thumbnail(&entry.path).ok();
                        (idx, key, result)
                    })
                    .collect()
            });

        for (idx, key, maybe_render) in computed {
            if let Some(render) = maybe_render {
                manager.put_cached_thumb(key, render.clone());
                rendered[idx] = Some(render);
            }
        }
    }

    let items = slice
        .iter()
        .zip(rendered)
        .map(|(entry, render)| {
            let (width, height, thumbnail) = match render {
                Some(r) => (r.width, r.height, Some(r.data_url)),
                None => (0, 0, None),
            };
            WallpaperItem {
                path: entry.display_path.clone(),
                file_name: entry.file_name.clone(),
                format: entry.format.clone(),
                size_bytes: entry.size_bytes,
                modified_ms: entry.modified_ms,
                width,
                height,
                thumbnail,
            }
        })
        .collect();

    Ok(WallpaperPageResponse {
        directory: Some(clean_dir.to_string_lossy().into_owned()),
        directory_name,
        total_items,
        page,
        page_size,
        total_pages,
        active_path,
        fit_mode: config.fit_mode,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paginate_bounds_clamps_and_slices_correctly() {
        assert_eq!(paginate_bounds(0, 1, 6), (1, 6, 1, 0, 0));
        assert_eq!(paginate_bounds(14, 1, 6), (1, 6, 3, 0, 6));
        assert_eq!(paginate_bounds(14, 2, 6), (2, 6, 3, 6, 12));
        assert_eq!(paginate_bounds(14, 3, 6), (3, 6, 3, 12, 14));
        assert_eq!(paginate_bounds(14, 99, 6), (3, 6, 3, 12, 14));
        assert_eq!(paginate_bounds(14, 0, 0), (1, DEFAULT_PAGE_SIZE, 3, 0, 6));
    }

    #[test]
    fn strip_verbatim_prefix_handles_drive_and_normal_paths() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\C:\Users\Dida\Walls\a.png")),
            PathBuf::from(r"C:\Users\Dida\Walls\a.png")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"D:\Photos\b.jpg")),
            PathBuf::from(r"D:\Photos\b.jpg")
        );
    }

    #[test]
    fn extension_filter_accepts_supported_and_rejects_others() {
        assert_eq!(
            is_supported_extension(Path::new("sunset.WEBP")),
            Some(String::from("webp"))
        );
        assert_eq!(
            is_supported_extension(Path::new("mountain.jpg")),
            Some(String::from("jpg"))
        );
        assert_eq!(is_supported_extension(Path::new("notes.txt")), None);
        assert_eq!(is_supported_extension(Path::new("script.exe")), None);
    }

    #[test]
    fn resolve_authorized_rejects_unc_paths() {
        let dir = std::env::temp_dir();
        assert!(resolve_authorized_wallpaper(&dir, r"\\server\share\wall.jpg").is_err());
    }

    #[test]
    fn resolve_authorized_enforces_single_directory_boundary() {
        let unique = format!(
            "noku-wall-test-{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        let root = std::env::temp_dir().join(unique);
        let allowed_dir = root.join("wallpapers");
        let nested_dir = allowed_dir.join("nested");
        fs::create_dir_all(&nested_dir).expect("create test dirs");

        let valid_file = allowed_dir.join("horizon.png");
        let outside_file = root.join("outside.png");
        let nested_file = nested_dir.join("deep.png");
        fs::write(&valid_file, b"png").expect("write valid file");
        fs::write(&outside_file, b"png").expect("write outside file");
        fs::write(&nested_file, b"png").expect("write nested file");

        assert!(resolve_authorized_wallpaper(&allowed_dir, &valid_file.to_string_lossy()).is_ok());
        assert!(
            resolve_authorized_wallpaper(&allowed_dir, &outside_file.to_string_lossy()).is_err()
        );
        assert!(
            resolve_authorized_wallpaper(&allowed_dir, &nested_file.to_string_lossy()).is_err()
        );

        let scanned = scan_directory(&allowed_dir, WallpaperSort::Name).expect("scan dir");
        assert_eq!(scanned.len(), 1);
        assert_eq!(scanned[0].file_name, "horizon.png");

        let _ = fs::remove_dir_all(&root);
    }
}
