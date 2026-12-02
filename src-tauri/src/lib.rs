mod clipboard;
mod converter;
mod lyrics;
mod media;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{DragDropEvent, Emitter, Manager, PhysicalPosition, State, WebviewWindow, WindowEvent};

const DEFAULT_COLLAPSED_W: f64 = 340.0;
const MIN_COLLAPSED_W: f64 = 96.0;
const MAX_COLLAPSED_W: f64 = 680.0;
const COLLAPSED_SHOULDER_PAD: f64 = 24.0;
const COLLAPSED_HIT_H: f64 = 38.0;
const EXPANDED_HIT_W: f64 = 700.0;
const EXPANDED_HIT_H: f64 = 204.0;
const EXPANDED_TOAST_HIT_H: f64 = 262.0;
const TOP_DOCK_OFFSET_Y: f64 = 0.0;

struct DockHitState {
    collapsed_width: Arc<AtomicU64>,
    pinned: Arc<AtomicBool>,
    dragging_files: Arc<AtomicBool>,
    toast_visible: Arc<AtomicBool>,
}

impl DockHitState {
    fn new() -> Self {
        Self {
            collapsed_width: Arc::new(AtomicU64::new(DEFAULT_COLLAPSED_W.to_bits())),
            pinned: Arc::new(AtomicBool::new(false)),
            dragging_files: Arc::new(AtomicBool::new(false)),
            toast_visible: Arc::new(AtomicBool::new(false)),
        }
    }

    fn set_collapsed_width(&self, width: f64) {
        let clamped = if width.is_finite() {
            width.clamp(MIN_COLLAPSED_W, MAX_COLLAPSED_W)
        } else {
            DEFAULT_COLLAPSED_W
        };
        self.collapsed_width
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    fn set_pinned(&self, pinned: bool) {
        self.pinned.store(pinned, Ordering::Relaxed);
    }

    fn set_toast_visible(&self, visible: bool) {
        self.toast_visible.store(visible, Ordering::Relaxed);
    }
}

#[tauri::command]
fn set_collapsed_width(hit_state: State<'_, DockHitState>, width: f64) {
    hit_state.set_collapsed_width(width);
}

#[tauri::command]
fn set_dock_pinned(hit_state: State<'_, DockHitState>, pinned: bool) {
    hit_state.set_pinned(pinned);
}

#[tauri::command]
fn set_toast_visible(hit_state: State<'_, DockHitState>, visible: bool) {
    hit_state.set_toast_visible(visible);
}

fn position_window_top(window: &WebviewWindow) {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());

    let Some(monitor) = monitor else {
        return;
    };

    let Ok(win_size) = window.outer_size() else {
        return;
    };

    let mon_pos = monitor.position();
    let mon_size = monitor.size();

    let x = mon_pos.x + ((mon_size.width as i32 - win_size.width as i32) / 2);
    let y = mon_pos.y;

    let _ = window.set_position(PhysicalPosition::new(x, y));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let is_expanded = Arc::new(AtomicBool::new(false));
    let hit_state = DockHitState::new();
    let watch_collapsed_width = Arc::clone(&hit_state.collapsed_width);
    let watch_pinned = Arc::clone(&hit_state.pinned);
    let watch_dragging = Arc::clone(&hit_state.dragging_files);
    let watch_toast = Arc::clone(&hit_state.toast_visible);
    let event_dragging = Arc::clone(&hit_state.dragging_files);
    let event_expanded = Arc::clone(&is_expanded);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(hit_state)
        .manage(media::MediaController::new())
        .manage(lyrics::LyricsCache::new())
        .manage(converter::ConverterAccessState::new())
        .manage(clipboard::ClipboardManager::new())
        .invoke_handler(tauri::generate_handler![
            set_collapsed_width,
            set_dock_pinned,
            set_toast_visible,
            media::get_media_state,
            media::media_toggle_play_pause,
            media::media_next,
            media::media_previous,
            media::media_seek,
            lyrics::get_track_lyrics,
            converter::pick_image_files,
            converter::clear_authorized_inputs,
            converter::inspect_images,
            converter::convert_images,
            converter::reveal_converted_file,
            converter::copy_converted_image,
            clipboard::get_clipboard_state,
            clipboard::copy_clipboard_item,
            clipboard::copy_scratchpad_text,
            clipboard::remove_clipboard_item,
            clipboard::clear_clipboard_history,
            clipboard::set_clipboard_paused,
            clipboard::open_clipboard_url
        ])
        .setup(move |app| {
            let controller = app.state::<media::MediaController>();
            controller.start(app.handle().clone());

            let clipboard_manager = app.state::<clipboard::ClipboardManager>();
            clipboard_manager.start(app.handle().clone());

            let Some(window) = app.get_webview_window("main") else {
                return Ok(());
            };

            position_window_top(&window);
            let _ = window.set_ignore_cursor_events(true);
            let _ = window.show();

            let dnd_window = window.clone();
            let dnd_app = app.handle().clone();
            window.on_window_event(move |event| {
                if let WindowEvent::DragDrop(drag_event) = event {
                    match drag_event {
                        DragDropEvent::Enter { .. } | DragDropEvent::Over { .. } => {
                            let was_dragging = event_dragging.swap(true, Ordering::Relaxed);
                            if !event_expanded.swap(true, Ordering::Relaxed) {
                                let _ = dnd_window.set_ignore_cursor_events(false);
                                let _ = dnd_window.emit("dock-hover", true);
                            }
                            if !was_dragging {
                                let _ = dnd_window.emit("dock-drag-state", true);
                            }
                        }
                        DragDropEvent::Drop { paths, .. } => {
                            event_dragging.store(false, Ordering::Relaxed);
                            let _ = dnd_window.emit("dock-drag-state", false);
                            let access = dnd_app.state::<converter::ConverterAccessState>();
                            let authorized = access.authorize_inputs(paths);
                            if !authorized.is_empty() {
                                let _ = dnd_window.emit("dock-files-dropped", authorized);
                            }
                        }
                        DragDropEvent::Leave => {
                            event_dragging.store(false, Ordering::Relaxed);
                            let _ = dnd_window.emit("dock-drag-state", false);
                        }
                        _ => {}
                    }
                }
            });

            let watch_app = app.handle().clone();
            let watch_expanded = Arc::clone(&is_expanded);

            std::thread::spawn(move || {
                let mut leave_ticks: u8 = 0;

                loop {
                    std::thread::sleep(Duration::from_millis(20));

                    let Some(watch_window) = watch_app.get_webview_window("main") else {
                        break;
                    };

                    let Ok(cursor) = watch_window.cursor_position() else {
                        continue;
                    };
                    let Ok(outer_pos) = watch_window.outer_position() else {
                        continue;
                    };
                    let Ok(outer_size) = watch_window.outer_size() else {
                        continue;
                    };
                    let scale = watch_window.scale_factor().unwrap_or(1.0);

                    let rel_x = (cursor.x - outer_pos.x as f64) / scale;
                    let rel_y = (cursor.y - outer_pos.y as f64) / scale;
                    let win_w = outer_size.width as f64 / scale;

                    let currently_expanded = watch_expanded.load(Ordering::Relaxed);
                    let is_pinned = watch_pinned.load(Ordering::Relaxed);
                    let is_dragging = watch_dragging.load(Ordering::Relaxed);
                    let has_toast = watch_toast.load(Ordering::Relaxed);

                    let (hit_w, hit_h) = if currently_expanded {
                        let expanded_h = if has_toast {
                            EXPANDED_TOAST_HIT_H
                        } else {
                            EXPANDED_HIT_H
                        };
                        (EXPANDED_HIT_W, expanded_h)
                    } else {
                        let collapsed_w =
                            f64::from_bits(watch_collapsed_width.load(Ordering::Relaxed));
                        (collapsed_w + COLLAPSED_SHOULDER_PAD, COLLAPSED_HIT_H)
                    };

                    let hit_x = (win_w - hit_w) / 2.0;
                    let hit_y = TOP_DOCK_OFFSET_Y;

                    let inside = rel_x >= hit_x
                        && rel_x <= hit_x + hit_w
                        && rel_y >= hit_y
                        && rel_y <= hit_y + hit_h;

                    if inside || is_dragging {
                        leave_ticks = 0;
                        if !currently_expanded {
                            watch_expanded.store(true, Ordering::Relaxed);
                            let _ = watch_window.set_ignore_cursor_events(false);
                            let _ = watch_window.emit("dock-hover", true);
                        }
                    } else if currently_expanded && !is_pinned {
                        leave_ticks = leave_ticks.saturating_add(1);
                        if leave_ticks >= 6 {
                            leave_ticks = 0;
                            watch_expanded.store(false, Ordering::Relaxed);
                            let _ = watch_window.set_ignore_cursor_events(true);
                            let _ = watch_window.emit("dock-hover", false);
                        }
                    } else if is_pinned {
                        leave_ticks = 0;
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
