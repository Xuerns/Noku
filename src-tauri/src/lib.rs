mod media;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager, PhysicalPosition, State, WebviewWindow};

const DEFAULT_COLLAPSED_W: f64 = 340.0;
const MIN_COLLAPSED_W: f64 = 96.0;
const MAX_COLLAPSED_W: f64 = 680.0;
const COLLAPSED_SHOULDER_PAD: f64 = 24.0;
const COLLAPSED_HIT_H: f64 = 38.0;
const EXPANDED_HIT_W: f64 = 700.0;
const EXPANDED_HIT_H: f64 = 204.0;
const TOP_DOCK_OFFSET_Y: f64 = 0.0;

struct DockHitState {
    collapsed_width: Arc<AtomicU64>,
}

impl DockHitState {
    fn new() -> Self {
        Self {
            collapsed_width: Arc::new(AtomicU64::new(DEFAULT_COLLAPSED_W.to_bits())),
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
}

#[tauri::command]
fn set_collapsed_width(hit_state: State<'_, DockHitState>, width: f64) {
    hit_state.set_collapsed_width(width);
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

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(hit_state)
        .manage(media::MediaController::new())
        .invoke_handler(tauri::generate_handler![
            set_collapsed_width,
            media::get_media_state,
            media::media_toggle_play_pause,
            media::media_next,
            media::media_previous,
            media::media_seek
        ])
        .setup(move |app| {
            let controller = app.state::<media::MediaController>();
            controller.start(app.handle().clone());

            let Some(window) = app.get_webview_window("main") else {
                return Ok(());
            };

            position_window_top(&window);
            let _ = window.set_ignore_cursor_events(true);
            let _ = window.show();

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

                    let (hit_w, hit_h) = if currently_expanded {
                        (EXPANDED_HIT_W, EXPANDED_HIT_H)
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

                    if inside {
                        leave_ticks = 0;
                        if !currently_expanded {
                            watch_expanded.store(true, Ordering::Relaxed);
                            let _ = watch_window.set_ignore_cursor_events(false);
                            let _ = watch_window.emit("dock-hover", true);
                        }
                    } else if currently_expanded {
                        leave_ticks = leave_ticks.saturating_add(1);
                        if leave_ticks >= 6 {
                            leave_ticks = 0;
                            watch_expanded.store(false, Ordering::Relaxed);
                            let _ = watch_window.set_ignore_cursor_events(true);
                            let _ = watch_window.emit("dock-hover", false);
                        }
                    }
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
