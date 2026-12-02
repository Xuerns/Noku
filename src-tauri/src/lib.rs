mod clipboard;
mod converter;
mod lyrics;
mod media;

use serde::Deserialize;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{DragDropEvent, Emitter, Manager, PhysicalPosition, State, WebviewWindow, WindowEvent};

const DEFAULT_COLLAPSED_W: f64 = 340.0;
const MIN_COLLAPSED_W: f64 = 96.0;
const MAX_COLLAPSED_W: f64 = 680.0;
const NOTCH_SHOULDER_PAD: f64 = 24.0;
const NOTCH_COLLAPSED_HIT_H: f64 = 38.0;
const NOTCH_EXPANDED_HIT_W: f64 = 700.0;
const NOTCH_EXPANDED_HIT_H: f64 = 204.0;
const NOTCH_EXPANDED_TOAST_HIT_H: f64 = 262.0;
const NOTCH_TOP_OFFSET_Y: f64 = 0.0;
const CAPSULE_COLLAPSED_PAD: f64 = 8.0;
const CAPSULE_COLLAPSED_HIT_Y: f64 = 8.0;
const CAPSULE_COLLAPSED_HIT_H: f64 = 38.0;
const CAPSULE_EXPANDED_HIT_Y: f64 = 6.0;
const CAPSULE_EXPANDED_HIT_W: f64 = 712.0;
const CAPSULE_EXPANDED_HIT_H: f64 = 224.0;
const CAPSULE_EXPANDED_TOAST_HIT_H: f64 = 286.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum DockStyle {
    #[default]
    Notch,
    Capsule,
}

impl DockStyle {
    const fn to_u8(self) -> u8 {
        match self {
            Self::Notch => 0,
            Self::Capsule => 1,
        }
    }

    const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Capsule,
            _ => Self::Notch,
        }
    }

    fn hit_bounds(self, collapsed_w: f64, expanded: bool, has_toast: bool) -> (f64, f64, f64) {
        match (self, expanded) {
            (Self::Notch, true) => {
                let hit_h = if has_toast {
                    NOTCH_EXPANDED_TOAST_HIT_H
                } else {
                    NOTCH_EXPANDED_HIT_H
                };
                (NOTCH_EXPANDED_HIT_W, NOTCH_TOP_OFFSET_Y, hit_h)
            }
            (Self::Notch, false) => (
                collapsed_w + NOTCH_SHOULDER_PAD,
                NOTCH_TOP_OFFSET_Y,
                NOTCH_COLLAPSED_HIT_H,
            ),
            (Self::Capsule, true) => {
                let hit_h = if has_toast {
                    CAPSULE_EXPANDED_TOAST_HIT_H
                } else {
                    CAPSULE_EXPANDED_HIT_H
                };
                (CAPSULE_EXPANDED_HIT_W, CAPSULE_EXPANDED_HIT_Y, hit_h)
            }
            (Self::Capsule, false) => (
                collapsed_w + CAPSULE_COLLAPSED_PAD,
                CAPSULE_COLLAPSED_HIT_Y,
                CAPSULE_COLLAPSED_HIT_H,
            ),
        }
    }
}

struct DockHitState {
    collapsed_width: Arc<AtomicU64>,
    pinned: Arc<AtomicBool>,
    dragging_files: Arc<AtomicBool>,
    toast_visible: Arc<AtomicBool>,
    dock_style: Arc<AtomicU8>,
}

impl DockHitState {
    fn new() -> Self {
        Self {
            collapsed_width: Arc::new(AtomicU64::new(DEFAULT_COLLAPSED_W.to_bits())),
            pinned: Arc::new(AtomicBool::new(false)),
            dragging_files: Arc::new(AtomicBool::new(false)),
            toast_visible: Arc::new(AtomicBool::new(false)),
            dock_style: Arc::new(AtomicU8::new(DockStyle::default().to_u8())),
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

    fn set_dock_style(&self, style: DockStyle) {
        self.dock_style.store(style.to_u8(), Ordering::Relaxed);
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

#[tauri::command]
fn set_dock_style(hit_state: State<'_, DockHitState>, style: DockStyle) {
    hit_state.set_dock_style(style);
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
    let watch_style = Arc::clone(&hit_state.dock_style);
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
            set_dock_style,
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
                    let dock_style = DockStyle::from_u8(watch_style.load(Ordering::Relaxed));
                    let collapsed_w =
                        f64::from_bits(watch_collapsed_width.load(Ordering::Relaxed));

                    let (hit_w, hit_y, hit_h) =
                        dock_style.hit_bounds(collapsed_w, currently_expanded, has_toast);
                    let hit_x = (win_w - hit_w) / 2.0;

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
