mod history;
mod watcher;

use history::{
    ClipboardHistory, ClipboardItemDetail, ClipboardSnapshot, CopyPayload, DetailSource,
    MAX_HISTORY_ITEMS, MAX_TEXT_BYTES, MAX_TOTAL_IMAGE_BYTES, build_item_detail,
    extract_http_url_host, hash_typed_bytes,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;
use watcher::{CLIPBOARD_EVENT_NAME, now_unix_ms, run_watcher, write_payload_to_os};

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
