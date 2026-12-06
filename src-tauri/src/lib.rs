mod clipboard;
mod converter;
mod lyrics;
mod media;
mod power;
mod tray;
mod wallpaper;

use serde::Deserialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{
    AppHandle, DragDropEvent, Emitter, Manager, PhysicalPosition, State, WebviewWindow, WindowEvent,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri_plugin_autostart::MacosLauncher;

const DEFAULT_COLLAPSED_W: f64 = 340.0;
const MIN_COLLAPSED_W: f64 = 96.0;
const MAX_COLLAPSED_W: f64 = 680.0;
const DEFAULT_EXPANDED_W: f64 = 680.0;
const DEFAULT_EXPANDED_H: f64 = 192.0;
const MIN_EXPANDED_W: f64 = 320.0;
const MAX_EXPANDED_W: f64 = 880.0;
const MIN_EXPANDED_H: f64 = 160.0;
const MAX_EXPANDED_H: f64 = 420.0;
const NOTCH_SHOULDER_PAD: f64 = 24.0;
const NOTCH_COLLAPSED_HIT_H: f64 = 38.0;
const NOTCH_EXPANDED_PAD_W: f64 = 20.0;
const NOTCH_EXPANDED_PAD_H: f64 = 12.0;
const NOTCH_TOAST_EXTRA_H: f64 = 58.0;
const NOTCH_TOP_OFFSET_Y: f64 = 0.0;
const CAPSULE_COLLAPSED_PAD: f64 = 8.0;
const CAPSULE_COLLAPSED_HIT_Y: f64 = 8.0;
const CAPSULE_COLLAPSED_HIT_H: f64 = 38.0;
const CAPSULE_EXPANDED_HIT_Y: f64 = 6.0;
const CAPSULE_EXPANDED_PAD_W: f64 = 16.0;
const CAPSULE_EXPANDED_PAD_H: f64 = 12.0;
const CAPSULE_TOAST_EXTRA_H: f64 = 62.0;
const TRAY_OPEN_GRACE_TICKS: u8 = 175;
const MONITOR_CHECK_INTERVAL_TICKS: u8 = 25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MonitorRect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale_bits: u64,
}

impl MonitorRect {
    fn from_tauri(monitor: &tauri::Monitor) -> Self {
        let pos = monitor.position();
        let size = monitor.size();
        Self {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
            scale_bits: monitor.scale_factor().to_bits(),
        }
    }

    fn top_center_position(self, win_width: u32) -> PhysicalPosition<i32> {
        let x = self.x + ((self.width as i32 - win_width as i32) / 2);
        PhysicalPosition::new(x, self.y)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MonitorTopology {
    monitors: Vec<MonitorRect>,
    primary: Option<MonitorRect>,
}

impl MonitorTopology {
    fn capture(window: &WebviewWindow) -> Self {
        let monitors = window
            .available_monitors()
            .unwrap_or_default()
            .iter()
            .map(MonitorRect::from_tauri)
            .collect();
        let primary = window
            .primary_monitor()
            .ok()
            .flatten()
            .as_ref()
            .map(MonitorRect::from_tauri);
        Self { monitors, primary }
    }

    fn target_monitor(&self) -> Option<MonitorRect> {
        if let Some(primary) = self.primary
            && (self.monitors.is_empty() || self.monitors.contains(&primary))
        {
            return Some(primary);
        }
        self.monitors.first().copied().or(self.primary)
    }

    fn needs_reposition(
        &self,
        previous: Option<&Self>,
        outer_pos: PhysicalPosition<i32>,
        win_width: u32,
    ) -> bool {
        if previous != Some(self) {
            return true;
        }
        self.target_monitor()
            .is_some_and(|target| target.top_center_position(win_width) != outer_pos)
    }
}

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

    fn hit_bounds(
        self,
        collapsed_w: f64,
        expanded_w: f64,
        expanded_h: f64,
        expanded: bool,
        has_toast: bool,
    ) -> (f64, f64, f64) {
        match (self, expanded) {
            (Self::Notch, true) => {
                let extra = if has_toast { NOTCH_TOAST_EXTRA_H } else { 0.0 };
                (
                    expanded_w + NOTCH_EXPANDED_PAD_W,
                    NOTCH_TOP_OFFSET_Y,
                    expanded_h + NOTCH_EXPANDED_PAD_H + extra,
                )
            }
            (Self::Notch, false) => (
                collapsed_w + NOTCH_SHOULDER_PAD,
                NOTCH_TOP_OFFSET_Y,
                NOTCH_COLLAPSED_HIT_H,
            ),
            (Self::Capsule, true) => {
                let extra = if has_toast {
                    CAPSULE_TOAST_EXTRA_H
                } else {
                    0.0
                };
                (
                    expanded_w + CAPSULE_EXPANDED_PAD_W,
                    CAPSULE_EXPANDED_HIT_Y,
                    expanded_h + CAPSULE_EXPANDED_PAD_H + extra,
                )
            }
            (Self::Capsule, false) => (
                collapsed_w + CAPSULE_COLLAPSED_PAD,
                CAPSULE_COLLAPSED_HIT_Y,
                CAPSULE_COLLAPSED_HIT_H,
            ),
        }
    }
}

pub(crate) struct DockHitState {
    collapsed_width: Arc<AtomicU64>,
    expanded_width: Arc<AtomicU64>,
    expanded_height: Arc<AtomicU64>,
    pinned: Arc<AtomicBool>,
    dragging_files: Arc<AtomicBool>,
    toast_visible: Arc<AtomicBool>,
    dock_style: Arc<AtomicU8>,
    visible: Arc<AtomicBool>,
    expanded: Arc<AtomicBool>,
    open_grace_ticks: Arc<AtomicU8>,
}

impl DockHitState {
    fn new() -> Self {
        Self {
            collapsed_width: Arc::new(AtomicU64::new(DEFAULT_COLLAPSED_W.to_bits())),
            expanded_width: Arc::new(AtomicU64::new(DEFAULT_EXPANDED_W.to_bits())),
            expanded_height: Arc::new(AtomicU64::new(DEFAULT_EXPANDED_H.to_bits())),
            pinned: Arc::new(AtomicBool::new(false)),
            dragging_files: Arc::new(AtomicBool::new(false)),
            toast_visible: Arc::new(AtomicBool::new(false)),
            dock_style: Arc::new(AtomicU8::new(DockStyle::default().to_u8())),
            visible: Arc::new(AtomicBool::new(true)),
            expanded: Arc::new(AtomicBool::new(false)),
            open_grace_ticks: Arc::new(AtomicU8::new(0)),
        }
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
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

    fn set_expanded_size(&self, width: f64, height: f64) {
        let clamped_w = if width.is_finite() {
            width.clamp(MIN_EXPANDED_W, MAX_EXPANDED_W)
        } else {
            DEFAULT_EXPANDED_W
        };
        let clamped_h = if height.is_finite() {
            height.clamp(MIN_EXPANDED_H, MAX_EXPANDED_H)
        } else {
            DEFAULT_EXPANDED_H
        };
        self.expanded_width
            .store(clamped_w.to_bits(), Ordering::Relaxed);
        self.expanded_height
            .store(clamped_h.to_bits(), Ordering::Relaxed);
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

    fn set_expanded(&self, expanded: bool) {
        if expanded {
            self.visible.store(true, Ordering::Relaxed);
            self.expanded.store(true, Ordering::Relaxed);
            self.open_grace_ticks
                .store(TRAY_OPEN_GRACE_TICKS, Ordering::Relaxed);
        } else {
            self.expanded.store(false, Ordering::Relaxed);
            self.open_grace_ticks.store(0, Ordering::Relaxed);
        }
    }
}

pub(crate) fn show_dock(app: &AppHandle, hit_state: &DockHitState) {
    hit_state.visible.store(true, Ordering::Relaxed);
    hit_state.expanded.store(false, Ordering::Relaxed);
    hit_state.open_grace_ticks.store(0, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window("main") {
        position_window_top(&window);
        let _ = window.set_ignore_cursor_events(true);
        let _ = window.emit("dock-hover", false);
        let _ = window.show();
    }
}

pub(crate) fn hide_dock(app: &AppHandle, hit_state: &DockHitState) {
    hit_state.visible.store(false, Ordering::Relaxed);
    hit_state.expanded.store(false, Ordering::Relaxed);
    hit_state.open_grace_ticks.store(0, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_ignore_cursor_events(true);
        let _ = window.emit("dock-hover", false);
        let _ = window.hide();
    }
}

pub(crate) fn open_dock_tab(app: &AppHandle, hit_state: &DockHitState, tab: &str) {
    hit_state.visible.store(true, Ordering::Relaxed);
    hit_state.expanded.store(true, Ordering::Relaxed);
    hit_state
        .open_grace_ticks
        .store(TRAY_OPEN_GRACE_TICKS, Ordering::Relaxed);
    if let Some(window) = app.get_webview_window("main") {
        position_window_top(&window);
        let _ = window.set_ignore_cursor_events(false);
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.emit("dock-open-tab", tab);
        let _ = window.emit("dock-hover", true);
    }
}

#[tauri::command]
fn set_collapsed_width(hit_state: State<'_, DockHitState>, width: f64) {
    hit_state.set_collapsed_width(width);
}

#[tauri::command]
fn set_expanded_size(hit_state: State<'_, DockHitState>, width: f64, height: f64) {
    hit_state.set_expanded_size(width, height);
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

#[tauri::command]
fn open_github_repo(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("https://github.com/Xuerns/Noku", None::<&str>)
        .map_err(|err| format!("Failed to open repository URL: {err}"))
}

#[tauri::command]
fn set_dock_expanded(app: AppHandle, hit_state: State<'_, DockHitState>, expanded: bool) {
    hit_state.set_expanded(expanded);
    if let Some(window) = app.get_webview_window("main") {
        if expanded {
            position_window_top(&window);
            let _ = window.set_ignore_cursor_events(false);
            let _ = window.show();
            let _ = window.set_focus();
            let _ = window.emit("dock-hover", true);
        } else {
            let _ = window.set_ignore_cursor_events(true);
            let _ = window.emit("dock-hover", false);
        }
    }
}

fn position_window_top_with_width(
    window: &WebviewWindow,
    topology: &MonitorTopology,
    win_width: u32,
) {
    let Some(monitor) = topology.target_monitor() else {
        return;
    };

    let target_pos = monitor.top_center_position(win_width);
    let current_pos = window.outer_position().ok();
    if current_pos != Some(target_pos) {
        let _ = window.set_position(target_pos);
    }
    let _ = window.set_always_on_top(true);
}

fn position_window_top_for_topology(window: &WebviewWindow, topology: &MonitorTopology) {
    let Ok(win_size) = window.outer_size() else {
        return;
    };
    position_window_top_with_width(window, topology, win_size.width);
}

fn position_window_top(window: &WebviewWindow) {
    let topology = MonitorTopology::capture(window);
    position_window_top_for_topology(window, &topology);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let hit_state = DockHitState::new();
    let watch_collapsed_width = Arc::clone(&hit_state.collapsed_width);
    let watch_expanded_width = Arc::clone(&hit_state.expanded_width);
    let watch_expanded_height = Arc::clone(&hit_state.expanded_height);
    let watch_pinned = Arc::clone(&hit_state.pinned);
    let watch_dragging = Arc::clone(&hit_state.dragging_files);
    let watch_toast = Arc::clone(&hit_state.toast_visible);
    let watch_style = Arc::clone(&hit_state.dock_style);
    let watch_visible = Arc::clone(&hit_state.visible);
    let watch_expanded = Arc::clone(&hit_state.expanded);
    let watch_grace = Arc::clone(&hit_state.open_grace_ticks);
    let event_dragging = Arc::clone(&hit_state.dragging_files);
    let event_expanded = Arc::clone(&hit_state.expanded);

    let builder = tauri::Builder::default();

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let state = app.state::<DockHitState>();
            let tray_state = app.state::<tray::TrayState>();
            show_dock(app, &state);
            tray_state.sync_visibility_label(true);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(hit_state)
        .manage(tray::TrayState::new())
        .manage(media::MediaController::new())
        .manage(lyrics::LyricsCache::new())
        .manage(converter::ConverterAccessState::new())
        .manage(clipboard::ClipboardManager::new())
        .manage(wallpaper::WallpaperManager::new())
        .invoke_handler(tauri::generate_handler![
            set_collapsed_width,
            set_expanded_size,
            set_dock_pinned,
            set_toast_visible,
            set_dock_style,
            set_dock_expanded,
            open_github_repo,
            power::get_power_status,
            tray::get_autostart_enabled,
            tray::set_autostart_enabled,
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
            clipboard::get_clipboard_item_detail,
            clipboard::copy_clipboard_item,
            clipboard::copy_scratchpad_text,
            clipboard::remove_clipboard_item,
            clipboard::clear_clipboard_history,
            clipboard::set_clipboard_paused,
            clipboard::open_clipboard_url,
            wallpaper::pick_wallpaper_directory,
            wallpaper::get_wallpapers_page,
            wallpaper::get_wallpaper_preview,
            wallpaper::apply_wallpaper,
            wallpaper::open_wallpaper_directory
        ])
        .setup(move |app| {
            let controller = app.state::<media::MediaController>();
            controller.start(app.handle().clone());

            let clipboard_manager = app.state::<clipboard::ClipboardManager>();
            clipboard_manager.start(app.handle().clone());

            tray::setup_tray(app.handle())?;

            let Some(window) = app.get_webview_window("main") else {
                return Ok(());
            };

            position_window_top(&window);
            let _ = window.set_ignore_cursor_events(true);
            let _ = window.show();

            let event_window = window.clone();
            let dnd_app = app.handle().clone();
            window.on_window_event(move |event| match event {
                WindowEvent::DragDrop(drag_event) => match drag_event {
                    DragDropEvent::Enter { .. } | DragDropEvent::Over { .. } => {
                        let was_dragging = event_dragging.swap(true, Ordering::Relaxed);
                        if !event_expanded.swap(true, Ordering::Relaxed) {
                            let _ = event_window.set_ignore_cursor_events(false);
                            let _ = event_window.emit("dock-hover", true);
                        }
                        if !was_dragging {
                            let _ = event_window.emit("dock-drag-state", true);
                        }
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        event_dragging.store(false, Ordering::Relaxed);
                        let _ = event_window.emit("dock-drag-state", false);
                        let access = dnd_app.state::<converter::ConverterAccessState>();
                        let authorized = access.authorize_inputs(paths);
                        if !authorized.is_empty() {
                            let _ = event_window.emit("dock-files-dropped", authorized);
                        }
                    }
                    DragDropEvent::Leave => {
                        event_dragging.store(false, Ordering::Relaxed);
                        let _ = event_window.emit("dock-drag-state", false);
                    }
                    _ => {}
                },
                WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
                    let topology = MonitorTopology::capture(&event_window);
                    position_window_top_with_width(&event_window, &topology, new_inner_size.width);
                }
                _ => {}
            });

            let watch_app = app.handle().clone();

            std::thread::spawn(move || {
                let mut leave_ticks: u8 = 0;
                let mut monitor_check_ticks: u8 = 0;
                let mut last_topology: Option<MonitorTopology> = None;

                loop {
                    std::thread::sleep(Duration::from_millis(20));

                    let Some(watch_window) = watch_app.get_webview_window("main") else {
                        break;
                    };

                    if !watch_visible.load(Ordering::Relaxed) {
                        leave_ticks = 0;
                        monitor_check_ticks = 0;
                        continue;
                    }

                    monitor_check_ticks = monitor_check_ticks.saturating_add(1);
                    if monitor_check_ticks >= MONITOR_CHECK_INTERVAL_TICKS {
                        monitor_check_ticks = 0;
                        let topology = MonitorTopology::capture(&watch_window);
                        let should_reposition = match (
                            watch_window.outer_position().ok(),
                            watch_window.outer_size().ok(),
                        ) {
                            (Some(pos), Some(size)) => {
                                topology.needs_reposition(last_topology.as_ref(), pos, size.width)
                            }
                            _ => last_topology.as_ref() != Some(&topology),
                        };
                        if should_reposition {
                            position_window_top_for_topology(&watch_window, &topology);
                        }
                        last_topology = Some(topology);
                    }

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
                    let collapsed_w = f64::from_bits(watch_collapsed_width.load(Ordering::Relaxed));
                    let expanded_w = f64::from_bits(watch_expanded_width.load(Ordering::Relaxed));
                    let expanded_h = f64::from_bits(watch_expanded_height.load(Ordering::Relaxed));

                    let (hit_w, hit_y, hit_h) = dock_style.hit_bounds(
                        collapsed_w,
                        expanded_w,
                        expanded_h,
                        currently_expanded,
                        has_toast,
                    );
                    let hit_x = (win_w - hit_w) / 2.0;

                    let inside = rel_x >= hit_x
                        && rel_x <= hit_x + hit_w
                        && rel_y >= hit_y
                        && rel_y <= hit_y + hit_h;

                    if inside || is_dragging {
                        leave_ticks = 0;
                        watch_grace.store(0, Ordering::Relaxed);
                        if !currently_expanded {
                            watch_expanded.store(true, Ordering::Relaxed);
                            let _ = watch_window.set_ignore_cursor_events(false);
                            let _ = watch_window.emit("dock-hover", true);
                        }
                    } else if currently_expanded && !is_pinned {
                        let grace = watch_grace.load(Ordering::Relaxed);
                        if grace > 0 {
                            watch_grace.store(grace.saturating_sub(1), Ordering::Relaxed);
                            leave_ticks = 0;
                            continue;
                        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_expanded_updates_visibility_expansion_and_grace_ticks() {
        let state = DockHitState::new();
        assert!(!state.expanded.load(Ordering::Relaxed));
        assert_eq!(state.open_grace_ticks.load(Ordering::Relaxed), 0);

        state.visible.store(false, Ordering::Relaxed);
        state.set_expanded(true);
        assert!(state.is_visible());
        assert!(state.expanded.load(Ordering::Relaxed));
        assert_eq!(
            state.open_grace_ticks.load(Ordering::Relaxed),
            TRAY_OPEN_GRACE_TICKS
        );

        state.set_expanded(false);
        assert!(state.is_visible());
        assert!(!state.expanded.load(Ordering::Relaxed));
        assert_eq!(state.open_grace_ticks.load(Ordering::Relaxed), 0);
    }

    fn monitor(x: i32, y: i32, width: u32, height: u32, scale: f64) -> MonitorRect {
        MonitorRect {
            x,
            y,
            width,
            height,
            scale_bits: scale.to_bits(),
        }
    }

    #[test]
    fn target_monitor_prefers_active_primary() {
        let primary = monitor(0, 0, 1920, 1080, 1.0);
        let secondary = monitor(1920, 0, 2560, 1440, 1.25);
        let topology = MonitorTopology {
            monitors: vec![secondary, primary],
            primary: Some(primary),
        };

        assert_eq!(topology.target_monitor(), Some(primary));
    }

    #[test]
    fn target_monitor_falls_back_when_primary_missing() {
        let disconnected_primary = monitor(0, 0, 1920, 1080, 1.0);
        let remaining = monitor(1920, 0, 2560, 1440, 1.0);
        let topology = MonitorTopology {
            monitors: vec![remaining],
            primary: Some(disconnected_primary),
        };

        assert_eq!(topology.target_monitor(), Some(remaining));

        let no_primary = MonitorTopology {
            monitors: vec![remaining],
            primary: None,
        };
        assert_eq!(no_primary.target_monitor(), Some(remaining));
    }

    #[test]
    fn top_center_position_centers_horizontally_on_negative_and_positive_offsets() {
        let left_monitor = monitor(-1920, -120, 1920, 1080, 1.0);
        assert_eq!(
            left_monitor.top_center_position(900),
            PhysicalPosition::new(-1410, -120)
        );

        let right_monitor = monitor(1920, 0, 2560, 1440, 1.5);
        assert_eq!(
            right_monitor.top_center_position(900),
            PhysicalPosition::new(2750, 0)
        );
    }

    #[test]
    fn needs_reposition_detects_topology_change_and_window_drift() {
        let primary = monitor(0, 0, 1920, 1080, 1.0);
        let secondary = monitor(1920, 0, 1920, 1080, 1.0);

        let dual = MonitorTopology {
            monitors: vec![primary, secondary],
            primary: Some(primary),
        };
        let single_after_disconnect = MonitorTopology {
            monitors: vec![secondary],
            primary: Some(secondary),
        };

        let centered_primary = primary.top_center_position(900);
        assert!(dual.needs_reposition(None, centered_primary, 900));
        assert!(!dual.needs_reposition(Some(&dual), centered_primary, 900));
        assert!(dual.needs_reposition(
            Some(&dual),
            PhysicalPosition::new(centered_primary.x + 40, centered_primary.y),
            900
        ));
        assert!(single_after_disconnect.needs_reposition(Some(&dual), centered_primary, 900));
    }
}
