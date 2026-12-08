mod library;
mod platform;

use library::{
    CacheKey, CachedRender, DEFAULT_PAGE_SIZE, MAX_PREVIEW_CACHE_ENTRIES, MAX_THUMB_CACHE_ENTRIES,
    WallpaperApplyResult, WallpaperConfig, WallpaperFitMode, WallpaperPageResponse,
    WallpaperPreviewResponse, WallpaperSort, build_page_response, load_config_from_disk,
    prepare_apply_path, render_preview, resolve_authorized_wallpaper, save_config_to_disk,
    strip_verbatim_prefix, validate_local_directory,
};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_opener::OpenerExt;

#[derive(Clone)]
pub struct WallpaperManager {
    config: Arc<Mutex<WallpaperConfig>>,
    config_loaded: Arc<Mutex<bool>>,
    thumb_cache: Arc<Mutex<HashMap<CacheKey, CachedRender>>>,
    preview_cache: Arc<Mutex<HashMap<CacheKey, CachedRender>>>,
}

impl WallpaperManager {
    pub fn new() -> Self {
        Self {
            config: Arc::new(Mutex::new(WallpaperConfig::default())),
            config_loaded: Arc::new(Mutex::new(false)),
            thumb_cache: Arc::new(Mutex::new(HashMap::new())),
            preview_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn ensure_loaded(&self, app: &AppHandle) -> WallpaperConfig {
        let mut loaded = self
            .config_loaded
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if !*loaded {
            if let Some(disk_config) = load_config_from_disk(app) {
                let mut guard = self
                    .config
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                *guard = disk_config;
            }
            *loaded = true;
        }
        self.config
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
            .clone()
    }

    fn update_config<F>(&self, app: &AppHandle, updater: F) -> Result<WallpaperConfig, String>
    where
        F: FnOnce(&mut WallpaperConfig),
    {
        let _ = self.ensure_loaded(app);
        let next = {
            let mut guard = self
                .config
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            updater(&mut guard);
            guard.clone()
        };
        save_config_to_disk(app, &next)?;
        Ok(next)
    }

    fn clear_caches(&self) {
        if let Ok(mut thumbs) = self.thumb_cache.lock() {
            thumbs.clear();
        }
        if let Ok(mut previews) = self.preview_cache.lock() {
            previews.clear();
        }
    }

    fn get_cached_thumb(&self, key: &CacheKey) -> Option<CachedRender> {
        self.thumb_cache
            .lock()
            .ok()
            .and_then(|guard| guard.get(key).cloned())
    }

    fn put_cached_thumb(&self, key: CacheKey, value: CachedRender) {
        if let Ok(mut guard) = self.thumb_cache.lock() {
            if guard.len() >= MAX_THUMB_CACHE_ENTRIES {
                guard.clear();
            }
            guard.insert(key, value);
        }
    }

    fn get_cached_preview(&self, key: &CacheKey) -> Option<CachedRender> {
        self.preview_cache
            .lock()
            .ok()
            .and_then(|guard| guard.get(key).cloned())
    }

    fn put_cached_preview(&self, key: CacheKey, value: CachedRender) {
        if let Ok(mut guard) = self.preview_cache.lock() {
            if guard.len() >= MAX_PREVIEW_CACHE_ENTRIES {
                guard.clear();
            }
            guard.insert(key, value);
        }
    }
}

#[tauri::command]
pub async fn pick_wallpaper_directory(
    app: AppHandle,
    manager: State<'_, WallpaperManager>,
    page_size: Option<usize>,
    sort: Option<WallpaperSort>,
) -> Result<Option<WallpaperPageResponse>, String> {
    let dialog_app = app.clone();
    let selected = tauri::async_runtime::spawn_blocking(move || {
        dialog_app
            .dialog()
            .file()
            .set_title("Choose wallpaper directory")
            .blocking_pick_folder()
    })
    .await
    .map_err(|err| format!("Folder picker task failed: {err}"))?;

    let Some(file_path) = selected else {
        return Ok(None);
    };

    let raw_dir = match file_path {
        FilePath::Path(path) => path,
        FilePath::Url(_) => return Err(String::from("Only local folders are supported")),
    };

    let canonical_dir = validate_local_directory(&raw_dir)?;
    let clean_dir_str = strip_verbatim_prefix(&canonical_dir)
        .to_string_lossy()
        .into_owned();

    let next_config = manager.update_config(&app, |cfg| {
        cfg.directory = Some(clean_dir_str);
    })?;
    manager.clear_caches();

    let resolved_size = page_size.unwrap_or(DEFAULT_PAGE_SIZE);
    let resolved_sort = sort.unwrap_or_default();
    let cloned_manager = manager.inner().clone();
    let response = tauri::async_runtime::spawn_blocking(move || {
        build_page_response(
            &cloned_manager,
            &next_config,
            1,
            resolved_size,
            resolved_sort,
        )
    })
    .await
    .map_err(|err| format!("Wallpaper scan task failed: {err}"))??;
    Ok(Some(response))
}

#[tauri::command]
pub async fn get_wallpapers_page(
    app: AppHandle,
    manager: State<'_, WallpaperManager>,
    page: Option<usize>,
    page_size: Option<usize>,
    sort: Option<WallpaperSort>,
) -> Result<WallpaperPageResponse, String> {
    let config = manager.ensure_loaded(&app);
    let resolved_page = page.unwrap_or(1);
    let resolved_size = page_size.unwrap_or(DEFAULT_PAGE_SIZE);
    let resolved_sort = sort.unwrap_or_default();
    let cloned_manager = manager.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        build_page_response(
            &cloned_manager,
            &config,
            resolved_page,
            resolved_size,
            resolved_sort,
        )
    })
    .await
    .map_err(|err| format!("Wallpaper scan task failed: {err}"))?
}

#[tauri::command]
pub async fn get_wallpaper_preview(
    app: AppHandle,
    manager: State<'_, WallpaperManager>,
    path: String,
) -> Result<WallpaperPreviewResponse, String> {
    let config = manager.ensure_loaded(&app);
    let dir_str = config
        .directory
        .as_deref()
        .ok_or_else(|| String::from("No wallpaper directory configured"))?;
    let authorized = resolve_authorized_wallpaper(Path::new(dir_str), &path)?;
    let meta = fs::metadata(&authorized)
        .map_err(|err| format!("Unable to read wallpaper metadata: {err}"))?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let key = CacheKey {
        path: authorized.clone(),
        modified_ms,
        size_bytes: meta.len(),
    };

    if let Some(cached) = manager.get_cached_preview(&key) {
        return Ok(WallpaperPreviewResponse {
            path,
            width: cached.width,
            height: cached.height,
            preview: cached.data_url,
        });
    }

    let decode_path = authorized.clone();
    let rendered = tauri::async_runtime::spawn_blocking(move || render_preview(&decode_path))
        .await
        .map_err(|err| format!("Preview task failed: {err}"))??;

    manager.put_cached_preview(key, rendered.clone());

    Ok(WallpaperPreviewResponse {
        path,
        width: rendered.width,
        height: rendered.height,
        preview: rendered.data_url,
    })
}

#[tauri::command]
pub async fn apply_wallpaper(
    app: AppHandle,
    manager: State<'_, WallpaperManager>,
    path: String,
    fit_mode: WallpaperFitMode,
) -> Result<WallpaperApplyResult, String> {
    let config = manager.ensure_loaded(&app);
    let dir_str = config
        .directory
        .as_deref()
        .ok_or_else(|| String::from("No wallpaper directory configured"))?;
    let authorized = resolve_authorized_wallpaper(Path::new(dir_str), &path)?;
    let clean_source = strip_verbatim_prefix(&authorized)
        .to_string_lossy()
        .into_owned();

    let apply_app = app.clone();
    let transcoded_path = tauri::async_runtime::spawn_blocking(move || {
        let (target_path, maybe_transcoded) = prepare_apply_path(&apply_app, &authorized)?;
        platform::apply_wallpaper(&target_path, fit_mode)?;
        Ok::<Option<String>, String>(maybe_transcoded)
    })
    .await
    .map_err(|err| format!("Wallpaper apply task failed: {err}"))??;

    manager.update_config(&app, |cfg| {
        cfg.fit_mode = fit_mode;
        cfg.active_source_path = Some(clean_source.clone());
        cfg.transcoded_output_path = transcoded_path;
    })?;

    Ok(WallpaperApplyResult {
        active_path: clean_source,
        fit_mode,
    })
}

#[tauri::command]
pub fn open_wallpaper_directory(
    app: AppHandle,
    manager: State<'_, WallpaperManager>,
) -> Result<(), String> {
    let config = manager.ensure_loaded(&app);
    let dir_str = config
        .directory
        .as_deref()
        .ok_or_else(|| String::from("No wallpaper directory configured"))?;
    let canonical = validate_local_directory(Path::new(dir_str))?;
    let clean = strip_verbatim_prefix(&canonical);
    app.opener()
        .open_path(clean.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|err| format!("Failed to open wallpaper directory: {err}"))
}
