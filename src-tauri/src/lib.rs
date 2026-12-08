mod clipboard;
mod converter;
mod display;
mod lyrics;
mod media;
mod power;
mod tray;
mod wallpaper;

use crate::display::{
    DisplayMode, FollowTracker, MonitorRect, MonitorTopology, plan_secondary_windows,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{
    AppHandle, DragDropEvent, Emitter, Manager, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri_plugin_autostart::MacosLauncher;

const MAIN_WINDOW_LABEL: &str = "main";
const DOCK_WINDOW_WIDTH: f64 = 900.0;
const DOCK_WINDOW_HEIGHT: f64 = 460.0;
const DEFAULT_COLLAPSED_W: f64 = 340.0;
const MIN_COLLAPSED_W: f64 = 96.0;
const MAX_COLLAPSED_W: f64 = 680.0;
const DEFAULT_EXPANDED_W: f64 = 680.0;
const DEFAULT_EXPANDED_H: f64 = 192.0;
const MIN_EXPANDED_W: f64 = 320.0;
const MAX_EXPANDED_W: f64 = 880.0;
const MIN_EXPANDED_H: f64 = 160.0;
const MAX_EXPANDED_H: f64 = 440.0;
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

#[derive(Clone, Debug)]
struct WindowDockState {
    collapsed_width: f64,
    expanded_width: f64,
    expanded_height: f64,
    pinned: bool,
    dragging_files: bool,
    toast_visible: bool,
    expanded: bool,
    open_grace_ticks: u8,
    leave_ticks: u8,
    assigned_monitor: Option<MonitorRect>,
}

impl Default for WindowDockState {
    fn default() -> Self {
        Self {
            collapsed_width: DEFAULT_COLLAPSED_W,
            expanded_width: DEFAULT_EXPANDED_W,
            expanded_height: DEFAULT_EXPANDED_H,
            pinned: false,
            dragging_files: false,
            toast_visible: false,
            expanded: false,
            open_grace_ticks: 0,
            leave_ticks: 0,
            assigned_monitor: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct WindowHitSnapshot {
    collapsed_width: f64,
    expanded_width: f64,
    expanded_height: f64,
    expanded: bool,
    toast_visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HitEvalAction {
    None,
    Expand,
    Collapse,
}

pub(crate) struct DockHitState {
    visible: Arc<AtomicBool>,
    dock_style: Arc<AtomicU8>,
    display_mode: Arc<AtomicU8>,
    next_window_id: Arc<AtomicU64>,
    windows: Arc<Mutex<HashMap<String, WindowDockState>>>,
    follow_tracker: Arc<Mutex<FollowTracker>>,
    reconcile_tx: Arc<Mutex<Option<Sender<bool>>>>,
}

impl DockHitState {
    fn new() -> Self {
        let mut windows = HashMap::new();
        windows.insert(String::from(MAIN_WINDOW_LABEL), WindowDockState::default());
        Self {
            visible: Arc::new(AtomicBool::new(true)),
            dock_style: Arc::new(AtomicU8::new(DockStyle::default().to_u8())),
            display_mode: Arc::new(AtomicU8::new(DisplayMode::default().to_u8())),
            next_window_id: Arc::new(AtomicU64::new(1)),
            windows: Arc::new(Mutex::new(windows)),
            follow_tracker: Arc::new(Mutex::new(FollowTracker::default())),
            reconcile_tx: Arc::new(Mutex::new(None)),
        }
    }

    fn set_reconcile_sender(&self, sender: Sender<bool>) {
        if let Ok(mut guard) = self.reconcile_tx.lock() {
            *guard = Some(sender);
        }
    }

    fn request_reconcile(&self, move_follow_to_cursor: bool) {
        if let Ok(guard) = self.reconcile_tx.lock()
            && let Some(sender) = guard.as_ref()
        {
            let _ = sender.send(move_follow_to_cursor);
        }
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
    }

    fn dock_style(&self) -> DockStyle {
        DockStyle::from_u8(self.dock_style.load(Ordering::Relaxed))
    }

    fn set_dock_style(&self, style: DockStyle) {
        self.dock_style.store(style.to_u8(), Ordering::Relaxed);
    }

    fn display_mode(&self) -> DisplayMode {
        DisplayMode::from_u8(self.display_mode.load(Ordering::Relaxed))
    }

    fn swap_display_mode(&self, mode: DisplayMode) -> DisplayMode {
        DisplayMode::from_u8(self.display_mode.swap(mode.to_u8(), Ordering::Relaxed))
    }

    fn allocate_secondary_label(&self) -> String {
        let id = self.next_window_id.fetch_add(1, Ordering::Relaxed);
        format!("dock-{id}")
    }

    fn with_window_mut<R>(&self, label: &str, f: impl FnOnce(&mut WindowDockState) -> R) -> Option<R> {
        let mut guard = self.windows.lock().ok()?;
        let entry = guard.entry(label.to_string()).or_default();
        Some(f(entry))
    }

    fn set_collapsed_width(&self, label: &str, width: f64) {
        let clamped = if width.is_finite() {
            width.clamp(MIN_COLLAPSED_W, MAX_COLLAPSED_W)
        } else {
            DEFAULT_COLLAPSED_W
        };
        let _ = self.with_window_mut(label, |state| {
            state.collapsed_width = clamped;
        });
    }

    fn set_expanded_size(&self, label: &str, width: f64, height: f64) {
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
        let _ = self.with_window_mut(label, |state| {
            state.expanded_width = clamped_w;
            state.expanded_height = clamped_h;
        });
    }

    fn set_pinned(&self, label: &str, pinned: bool) {
        let _ = self.with_window_mut(label, |state| {
            state.pinned = pinned;
        });
    }

    fn set_toast_visible(&self, label: &str, visible: bool) {
        let _ = self.with_window_mut(label, |state| {
            state.toast_visible = visible;
        });
    }

    fn set_expanded(&self, label: &str, expanded: bool) {
        if expanded {
            self.visible.store(true, Ordering::Relaxed);
        }
        let _ = self.with_window_mut(label, |state| {
            state.expanded = expanded;
            state.leave_ticks = 0;
            state.open_grace_ticks = if expanded { TRAY_OPEN_GRACE_TICKS } else { 0 };
        });
    }

    fn reset_all_windows_collapsed(&self) {
        if let Ok(mut guard) = self.windows.lock() {
            for state in guard.values_mut() {
                state.expanded = false;
                state.open_grace_ticks = 0;
                state.leave_ticks = 0;
            }
        }
    }

    fn set_assigned_monitor(&self, label: &str, monitor: Option<MonitorRect>) {
        let _ = self.with_window_mut(label, |state| {
            state.assigned_monitor = monitor;
        });
    }

    fn assigned_monitor(&self, label: &str) -> Option<MonitorRect> {
        let guard = self.windows.lock().ok()?;
        guard.get(label).and_then(|state| state.assigned_monitor)
    }

    fn remove_window(&self, label: &str) {
        if label == MAIN_WINDOW_LABEL {
            return;
        }
        if let Ok(mut guard) = self.windows.lock() {
            guard.remove(label);
        }
    }

    fn all_window_labels(&self) -> Vec<String> {
        let Ok(guard) = self.windows.lock() else {
            return vec![String::from(MAIN_WINDOW_LABEL)];
        };
        let mut labels: Vec<String> = guard.keys().cloned().collect();
        labels.sort_by(|a, b| match (a == MAIN_WINDOW_LABEL, b == MAIN_WINDOW_LABEL) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.cmp(b),
        });
        labels
    }

    fn secondary_assignments(&self) -> Vec<(String, Option<MonitorRect>)> {
        let Ok(guard) = self.windows.lock() else {
            return Vec::new();
        };
        guard
            .iter()
            .filter(|(label, _)| label.as_str() != MAIN_WINDOW_LABEL)
            .map(|(label, state)| (label.clone(), state.assigned_monitor))
            .collect()
    }

    fn window_for_monitor(&self, monitor: MonitorRect) -> Option<String> {
        let guard = self.windows.lock().ok()?;
        guard
            .iter()
            .find(|(_, state)| state.assigned_monitor == Some(monitor))
            .map(|(label, _)| label.clone())
    }

    fn is_main_follow_locked(&self) -> bool {
        let Ok(guard) = self.windows.lock() else {
            return false;
        };
        guard.get(MAIN_WINDOW_LABEL).is_some_and(|state| {
            state.expanded
                || state.pinned
                || state.dragging_files
                || state.open_grace_ticks > 0
        })
    }

    fn reset_follow_monitor(&self, monitor: Option<MonitorRect>) {
        if let Ok(mut tracker) = self.follow_tracker.lock() {
            tracker.reset(monitor);
        }
    }

    fn evaluate_follow(
        &self,
        cursor_pos: Option<(f64, f64)>,
        topology: &MonitorTopology,
    ) -> Option<MonitorRect> {
        let locked_out = self.is_main_follow_locked();
        let Ok(mut tracker) = self.follow_tracker.lock() else {
            return None;
        };
        tracker.evaluate(cursor_pos, topology, locked_out)
    }

    fn hit_snapshot(&self, label: &str) -> Option<WindowHitSnapshot> {
        let guard = self.windows.lock().ok()?;
        let state = guard.get(label)?;
        Some(WindowHitSnapshot {
            collapsed_width: state.collapsed_width,
            expanded_width: state.expanded_width,
            expanded_height: state.expanded_height,
            expanded: state.expanded,
            toast_visible: state.toast_visible,
        })
    }

    fn on_drag_enter_or_over(&self, label: &str) -> (bool, bool) {
        self.with_window_mut(label, |state| {
            let started_dragging = !state.dragging_files;
            state.dragging_files = true;
            state.leave_ticks = 0;
            state.open_grace_ticks = 0;
            let newly_expanded = !state.expanded;
            state.expanded = true;
            (started_dragging, newly_expanded)
        })
        .unwrap_or((false, false))
    }

    fn on_drag_end(&self, label: &str) {
        let _ = self.with_window_mut(label, |state| {
            state.dragging_files = false;
        });
    }

    fn evaluate_window_hit(&self, label: &str, inside: bool) -> HitEvalAction {
        self.with_window_mut(label, |state| {
            if inside || state.dragging_files {
                state.leave_ticks = 0;
                state.open_grace_ticks = 0;
                if !state.expanded {
                    state.expanded = true;
                    return HitEvalAction::Expand;
                }
                return HitEvalAction::None;
            }
            if state.expanded && !state.pinned {
                if state.open_grace_ticks > 0 {
                    state.open_grace_ticks = state.open_grace_ticks.saturating_sub(1);
                    state.leave_ticks = 0;
                    return HitEvalAction::None;
                }
                state.leave_ticks = state.leave_ticks.saturating_add(1);
                if state.leave_ticks >= 6 {
                    state.leave_ticks = 0;
                    state.expanded = false;
                    return HitEvalAction::Collapse;
                }
                return HitEvalAction::None;
            }
            if state.pinned {
                state.leave_ticks = 0;
            }
            HitEvalAction::None
        })
        .unwrap_or(HitEvalAction::None)
    }
}

fn position_window_on_monitor(
    window: &WebviewWindow,
    monitor: MonitorRect,
    win_width: Option<u32>,
) {
    let width = match win_width {
        Some(width) => width,
        None => {
            let current_scale = window.scale_factor().unwrap_or(1.0);
            let target_scale = monitor.scale_factor();
            if (current_scale - target_scale).abs() > 0.01 {
                monitor.expected_physical_width(DOCK_WINDOW_WIDTH)
            } else {
                window
                    .outer_size()
                    .map(|size| size.width)
                    .unwrap_or_else(|_| monitor.expected_physical_width(DOCK_WINDOW_WIDTH))
            }
        }
    };
    let target_pos = monitor.top_center_position(width);
    let current_pos = window.outer_position().ok();
    if current_pos != Some(target_pos) {
        let _ = window.set_position(target_pos);
    }
    let _ = window.set_always_on_top(true);
}

fn attach_window_handlers(app: &AppHandle, window: &WebviewWindow) {
    let event_app = app.clone();
    let event_window = window.clone();
    let event_label = window.label().to_string();

    window.on_window_event(move |event| match event {
        WindowEvent::DragDrop(drag_event) => match drag_event {
            DragDropEvent::Enter { .. } | DragDropEvent::Over { .. } => {
                let state = event_app.state::<DockHitState>();
                let (started_dragging, newly_expanded) = state.on_drag_enter_or_over(&event_label);
                if newly_expanded {
                    let _ = event_window.set_ignore_cursor_events(false);
                    let _ = event_app.emit_to(&event_label, "dock-hover", true);
                }
                if started_dragging {
                    let _ = event_app.emit_to(&event_label, "dock-drag-state", true);
                }
            }
            DragDropEvent::Drop { paths, .. } => {
                let state = event_app.state::<DockHitState>();
                state.on_drag_end(&event_label);
                let _ = event_app.emit_to(&event_label, "dock-drag-state", false);
                let access = event_app.state::<converter::ConverterAccessState>();
                let authorized = access.authorize_inputs(paths);
                if !authorized.is_empty() {
                    let _ = event_app.emit_to(&event_label, "dock-files-dropped", authorized);
                }
            }
            DragDropEvent::Leave => {
                let state = event_app.state::<DockHitState>();
                state.on_drag_end(&event_label);
                let _ = event_app.emit_to(&event_label, "dock-drag-state", false);
            }
            _ => {}
        },
        WindowEvent::ScaleFactorChanged { new_inner_size, .. } => {
            let state = event_app.state::<DockHitState>();
            let topology = MonitorTopology::capture(&event_window);
            let prev = state.assigned_monitor(&event_label);
            let target = match state.display_mode() {
                DisplayMode::Primary => topology.primary_monitor(),
                DisplayMode::Follow | DisplayMode::All => topology.resolve_monitor(prev),
            };
            if let Some(monitor) = target {
                state.set_assigned_monitor(&event_label, Some(monitor));
                if event_label == MAIN_WINDOW_LABEL && state.display_mode() == DisplayMode::Follow {
                    state.reset_follow_monitor(Some(monitor));
                }
                position_window_on_monitor(&event_window, monitor, Some(new_inner_size.width));
            }
        }
        WindowEvent::Destroyed => {
            let state = event_app.state::<DockHitState>();
            state.remove_window(&event_label);
        }
        _ => {}
    });
}

fn spawn_secondary_window(app: &AppHandle, hit_state: &DockHitState, monitor: MonitorRect) {
    let label = hit_state.allocate_secondary_label();
    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::default())
        .title("Noku")
        .inner_size(DOCK_WINDOW_WIDTH, DOCK_WINDOW_HEIGHT)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false);

    let Ok(window) = builder.build() else {
        return;
    };

    hit_state.set_assigned_monitor(&label, Some(monitor));
    attach_window_handlers(app, &window);
    position_window_on_monitor(
        &window,
        monitor,
        Some(monitor.expected_physical_width(DOCK_WINDOW_WIDTH)),
    );
    let _ = window.set_ignore_cursor_events(true);
    if hit_state.is_visible() {
        let _ = window.show();
    }
}

fn reconcile_windows_now(app: &AppHandle, move_follow_to_cursor: bool) {
    let hit_state = app.state::<DockHitState>();
    let Some(main_window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };

    let mode = hit_state.display_mode();
    let topology = MonitorTopology::capture(&main_window);
    let cursor_pos = main_window
        .cursor_position()
        .ok()
        .map(|pos| (pos.x, pos.y));

    let main_target = match mode {
        DisplayMode::Primary | DisplayMode::All => topology.primary_monitor(),
        DisplayMode::Follow => {
            if move_follow_to_cursor {
                cursor_pos
                    .and_then(|(x, y)| topology.monitor_at_point(x, y))
                    .or_else(|| topology.primary_monitor())
            } else {
                let prev = hit_state.assigned_monitor(MAIN_WINDOW_LABEL);
                topology
                    .resolve_monitor(prev)
                    .or_else(|| topology.primary_monitor())
            }
        }
    };

    if let Some(target) = main_target {
        hit_state.set_assigned_monitor(MAIN_WINDOW_LABEL, Some(target));
        if mode == DisplayMode::Follow {
            hit_state.reset_follow_monitor(Some(target));
        }
        position_window_on_monitor(&main_window, target, None);
    }

    let desired_secondaries = match mode {
        DisplayMode::All => topology.secondary_monitors(),
        DisplayMode::Primary | DisplayMode::Follow => Vec::new(),
    };

    let live_secondary_labels: Vec<String> = app
        .webview_windows()
        .keys()
        .filter(|label| label.as_str() != MAIN_WINDOW_LABEL)
        .cloned()
        .collect();

    for tracked_label in hit_state
        .secondary_assignments()
        .into_iter()
        .map(|(label, _)| label)
    {
        if !live_secondary_labels.contains(&tracked_label) {
            hit_state.remove_window(&tracked_label);
        }
    }

    let existing_secondaries: Vec<(String, Option<MonitorRect>)> = live_secondary_labels
        .into_iter()
        .map(|label| {
            let assigned = hit_state.assigned_monitor(&label);
            (label, assigned)
        })
        .collect();

    let plan = plan_secondary_windows(&existing_secondaries, &desired_secondaries);

    for label in plan.close {
        hit_state.remove_window(&label);
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.close();
        }
    }

    let is_visible = hit_state.is_visible();
    for assignment in plan.keep {
        hit_state.set_assigned_monitor(&assignment.label, Some(assignment.monitor));
        if let Some(window) = app.get_webview_window(&assignment.label) {
            position_window_on_monitor(&window, assignment.monitor, None);
            if is_visible {
                let _ = window.show();
            } else {
                let _ = window.hide();
            }
        }
    }

    for monitor in plan.spawn {
        spawn_secondary_window(app, &hit_state, monitor);
    }
}

fn schedule_reconcile(app: &AppHandle, move_follow_to_cursor: bool) {
    let hit_state = app.state::<DockHitState>();
    hit_state.request_reconcile(move_follow_to_cursor);
}

fn start_reconcile_worker(app: AppHandle) {
    let (tx, rx) = mpsc::channel::<bool>();
    app.state::<DockHitState>().set_reconcile_sender(tx);

    std::thread::spawn(move || {
        while let Ok(mut move_follow_to_cursor) = rx.recv() {
            while let Ok(next_flag) = rx.try_recv() {
                move_follow_to_cursor |= next_flag;
            }
            if app.get_webview_window(MAIN_WINDOW_LABEL).is_none() {
                break;
            }
            reconcile_windows_now(&app, move_follow_to_cursor);
        }
    });
}

pub(crate) fn show_dock(app: &AppHandle, hit_state: &DockHitState) {
    hit_state.visible.store(true, Ordering::Relaxed);
    hit_state.reset_all_windows_collapsed();

    for label in hit_state.all_window_labels() {
        if let Some(window) = app.get_webview_window(&label) {
            if let Some(monitor) = hit_state.assigned_monitor(&label) {
                position_window_on_monitor(&window, monitor, None);
            }
            let _ = window.set_ignore_cursor_events(true);
            let _ = app.emit_to(&label, "dock-hover", false);
            let _ = window.show();
        }
    }

    schedule_reconcile(app, false);
}

pub(crate) fn hide_dock(app: &AppHandle, hit_state: &DockHitState) {
    hit_state.visible.store(false, Ordering::Relaxed);
    hit_state.reset_all_windows_collapsed();

    for (label, window) in app.webview_windows() {
        let _ = window.set_ignore_cursor_events(true);
        let _ = app.emit_to(&label, "dock-hover", false);
        let _ = window.hide();
    }
}

pub(crate) fn open_dock_tab(app: &AppHandle, hit_state: &DockHitState, tab: &str) {
    hit_state.visible.store(true, Ordering::Relaxed);
    let mode = hit_state.display_mode();

    let Some(main_window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };

    let topology = MonitorTopology::capture(&main_window);
    let cursor_monitor = main_window
        .cursor_position()
        .ok()
        .and_then(|pos| topology.monitor_at_point(pos.x, pos.y));

    let target_label = match mode {
        DisplayMode::Primary => {
            if let Some(primary) = topology.primary_monitor() {
                hit_state.set_assigned_monitor(MAIN_WINDOW_LABEL, Some(primary));
                position_window_on_monitor(&main_window, primary, None);
            }
            String::from(MAIN_WINDOW_LABEL)
        }
        DisplayMode::Follow => {
            if let Some(target) = cursor_monitor.or_else(|| topology.primary_monitor()) {
                hit_state.set_assigned_monitor(MAIN_WINDOW_LABEL, Some(target));
                hit_state.reset_follow_monitor(Some(target));
                position_window_on_monitor(&main_window, target, None);
            }
            String::from(MAIN_WINDOW_LABEL)
        }
        DisplayMode::All => {
            for label in hit_state.all_window_labels() {
                if let Some(window) = app.get_webview_window(&label) {
                    let _ = window.show();
                }
            }
            cursor_monitor
                .and_then(|monitor| hit_state.window_for_monitor(monitor))
                .unwrap_or_else(|| String::from(MAIN_WINDOW_LABEL))
        }
    };

    hit_state.set_expanded(&target_label, true);
    if let Some(window) = app.get_webview_window(&target_label) {
        if let Some(monitor) = hit_state.assigned_monitor(&target_label) {
            position_window_on_monitor(&window, monitor, None);
        }
        let _ = window.set_ignore_cursor_events(false);
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit_to(&target_label, "dock-open-tab", tab);
        let _ = app.emit_to(&target_label, "dock-hover", true);
    }
}

#[tauri::command]
fn set_collapsed_width(window: WebviewWindow, hit_state: State<'_, DockHitState>, width: f64) {
    hit_state.set_collapsed_width(window.label(), width);
}

#[tauri::command]
fn set_expanded_size(
    window: WebviewWindow,
    hit_state: State<'_, DockHitState>,
    width: f64,
    height: f64,
) {
    hit_state.set_expanded_size(window.label(), width, height);
}

#[tauri::command]
fn set_dock_pinned(window: WebviewWindow, hit_state: State<'_, DockHitState>, pinned: bool) {
    hit_state.set_pinned(window.label(), pinned);
}

#[tauri::command]
fn set_toast_visible(window: WebviewWindow, hit_state: State<'_, DockHitState>, visible: bool) {
    hit_state.set_toast_visible(window.label(), visible);
}

#[tauri::command]
fn set_dock_style(hit_state: State<'_, DockHitState>, style: DockStyle) {
    hit_state.set_dock_style(style);
}

#[tauri::command]
async fn set_display_mode(
    app: AppHandle,
    hit_state: State<'_, DockHitState>,
    mode: DisplayMode,
) -> Result<(), String> {
    let previous = hit_state.swap_display_mode(mode);
    if previous == mode {
        return Ok(());
    }
    let _ = app.emit("display-mode-changed", mode);
    let move_follow_to_cursor = mode == DisplayMode::Follow;
    hit_state.request_reconcile(move_follow_to_cursor);
    Ok(())
}

#[tauri::command]
fn open_github_repo(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("https://github.com/Xuerns/Noku", None::<&str>)
        .map_err(|err| format!("Failed to open repository URL: {err}"))
}

#[tauri::command]
fn set_dock_expanded(
    app: AppHandle,
    window: WebviewWindow,
    hit_state: State<'_, DockHitState>,
    expanded: bool,
) {
    let label = window.label().to_string();
    hit_state.set_expanded(&label, expanded);
    if expanded {
        if let Some(monitor) = hit_state.assigned_monitor(&label) {
            position_window_on_monitor(&window, monitor, None);
        }
        let _ = window.set_ignore_cursor_events(false);
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit_to(&label, "dock-hover", true);
    } else {
        let _ = window.set_ignore_cursor_events(true);
        let _ = app.emit_to(&label, "dock-hover", false);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let hit_state = DockHitState::new();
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
            set_display_mode,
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

            let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
                return Ok(());
            };

            let initial_topology = MonitorTopology::capture(&window);
            if let Some(primary) = initial_topology.primary_monitor() {
                let state = app.state::<DockHitState>();
                state.set_assigned_monitor(MAIN_WINDOW_LABEL, Some(primary));
                state.reset_follow_monitor(Some(primary));
                position_window_on_monitor(&window, primary, None);
            }
            let _ = window.set_ignore_cursor_events(true);
            let _ = window.show();

            attach_window_handlers(app.handle(), &window);
            start_reconcile_worker(app.handle().clone());

            let watch_app = app.handle().clone();

            std::thread::spawn(move || {
                let mut monitor_check_ticks: u8 = 0;
                let mut last_topology: Option<MonitorTopology> = None;

                loop {
                    std::thread::sleep(Duration::from_millis(20));

                    let Some(main_window) = watch_app.get_webview_window(MAIN_WINDOW_LABEL) else {
                        break;
                    };

                    let state = watch_app.state::<DockHitState>();
                    if !state.is_visible() {
                        monitor_check_ticks = 0;
                        continue;
                    }

                    let mode = state.display_mode();
                    let cursor_pos = main_window
                        .cursor_position()
                        .ok()
                        .map(|pos| (pos.x, pos.y));

                    monitor_check_ticks = monitor_check_ticks.saturating_add(1);
                    if monitor_check_ticks >= MONITOR_CHECK_INTERVAL_TICKS || last_topology.is_none()
                    {
                        monitor_check_ticks = 0;
                        let topology = MonitorTopology::capture(&main_window);
                        let topology_changed = last_topology.as_ref() != Some(&topology);

                        match mode {
                            DisplayMode::Primary => {
                                let has_secondary = !state.secondary_assignments().is_empty();
                                let drifted = topology.primary_monitor().is_some_and(|primary| {
                                    match (
                                        main_window.outer_position().ok(),
                                        main_window.outer_size().ok(),
                                    ) {
                                        (Some(pos), Some(size)) => topology.needs_reposition(
                                            last_topology.as_ref(),
                                            primary,
                                            pos,
                                            size.width,
                                        ),
                                        _ => topology_changed,
                                    }
                                });
                                if has_secondary || topology_changed || drifted {
                                    schedule_reconcile(&watch_app, false);
                                }
                            }
                            DisplayMode::Follow => {
                                let has_secondary = !state.secondary_assignments().is_empty();
                                let current_target = state
                                    .assigned_monitor(MAIN_WINDOW_LABEL)
                                    .filter(|monitor| topology.contains(*monitor))
                                    .or_else(|| topology.primary_monitor());
                                let drifted = current_target.is_some_and(|target| {
                                    match (
                                        main_window.outer_position().ok(),
                                        main_window.outer_size().ok(),
                                    ) {
                                        (Some(pos), Some(size)) => topology.needs_reposition(
                                            last_topology.as_ref(),
                                            target,
                                            pos,
                                            size.width,
                                        ),
                                        _ => topology_changed,
                                    }
                                });
                                if has_secondary || topology_changed || drifted {
                                    schedule_reconcile(&watch_app, false);
                                }
                            }
                            DisplayMode::All => {
                                let expected_secondaries = topology.secondary_monitors().len();
                                let current_secondaries = state.secondary_assignments().len();
                                let mut any_drifted = false;
                                if !topology_changed {
                                    for label in state.all_window_labels() {
                                        if let (Some(win), Some(target)) = (
                                            watch_app.get_webview_window(&label),
                                            state.assigned_monitor(&label),
                                        ) && let (Ok(pos), Ok(size)) =
                                            (win.outer_position(), win.outer_size())
                                            && target.top_center_position(size.width) != pos
                                        {
                                            any_drifted = true;
                                            break;
                                        }
                                    }
                                }
                                if topology_changed
                                    || current_secondaries != expected_secondaries
                                    || any_drifted
                                {
                                    schedule_reconcile(&watch_app, false);
                                }
                            }
                        }

                        last_topology = Some(topology);
                    }

                    if mode == DisplayMode::Follow
                        && let Some(topology) = last_topology.as_ref()
                        && let Some(next_monitor) = state.evaluate_follow(cursor_pos, topology)
                    {
                        state.set_assigned_monitor(MAIN_WINDOW_LABEL, Some(next_monitor));
                        position_window_on_monitor(&main_window, next_monitor, None);
                    }

                    let Some((cursor_x, cursor_y)) = cursor_pos else {
                        continue;
                    };

                    let dock_style = state.dock_style();
                    let labels = state.all_window_labels();

                    for label in labels {
                        let Some(window) = watch_app.get_webview_window(&label) else {
                            continue;
                        };
                        let Some(snapshot) = state.hit_snapshot(&label) else {
                            continue;
                        };
                        let Ok(outer_pos) = window.outer_position() else {
                            continue;
                        };
                        let Ok(outer_size) = window.outer_size() else {
                            continue;
                        };
                        let scale = window.scale_factor().unwrap_or(1.0);

                        let rel_x = (cursor_x - outer_pos.x as f64) / scale;
                        let rel_y = (cursor_y - outer_pos.y as f64) / scale;
                        let win_w = outer_size.width as f64 / scale;

                        let (hit_w, hit_y, hit_h) = dock_style.hit_bounds(
                            snapshot.collapsed_width,
                            snapshot.expanded_width,
                            snapshot.expanded_height,
                            snapshot.expanded,
                            snapshot.toast_visible,
                        );
                        let hit_x = (win_w - hit_w) / 2.0;

                        let inside = rel_x >= hit_x
                            && rel_x <= hit_x + hit_w
                            && rel_y >= hit_y
                            && rel_y <= hit_y + hit_h;

                        match state.evaluate_window_hit(&label, inside) {
                            HitEvalAction::Expand => {
                                let _ = window.set_ignore_cursor_events(false);
                                let _ = watch_app.emit_to(&label, "dock-hover", true);
                            }
                            HitEvalAction::Collapse => {
                                let _ = window.set_ignore_cursor_events(true);
                                let _ = watch_app.emit_to(&label, "dock-hover", false);
                            }
                            HitEvalAction::None => {}
                        }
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
    fn set_expanded_updates_visibility_expansion_and_grace_ticks_per_window() {
        let state = DockHitState::new();
        assert!(!state.hit_snapshot(MAIN_WINDOW_LABEL).unwrap().expanded);

        state.visible.store(false, Ordering::Relaxed);
        state.set_expanded(MAIN_WINDOW_LABEL, true);
        assert!(state.is_visible());
        assert!(state.hit_snapshot(MAIN_WINDOW_LABEL).unwrap().expanded);
        assert!(state.is_main_follow_locked());

        state.set_expanded("dock-1", true);
        assert!(state.hit_snapshot("dock-1").unwrap().expanded);

        state.set_expanded(MAIN_WINDOW_LABEL, false);
        assert!(!state.hit_snapshot(MAIN_WINDOW_LABEL).unwrap().expanded);
        assert!(state.hit_snapshot("dock-1").unwrap().expanded);
        assert!(!state.is_main_follow_locked());
    }

    #[test]
    fn per_window_hit_state_isolates_pinned_and_dimensions() {
        let state = DockHitState::new();
        state.set_collapsed_width(MAIN_WINDOW_LABEL, 220.0);
        state.set_collapsed_width("dock-1", 410.0);
        state.set_pinned("dock-1", true);

        let main_snap = state.hit_snapshot(MAIN_WINDOW_LABEL).unwrap();
        let dock1_snap = state.hit_snapshot("dock-1").unwrap();
        assert_eq!(main_snap.collapsed_width, 220.0);
        assert_eq!(dock1_snap.collapsed_width, 410.0);
        assert!(!state.is_main_follow_locked());

        state.set_expanded("dock-1", true);
        for _ in 0..10 {
            assert_eq!(state.evaluate_window_hit("dock-1", false), HitEvalAction::None);
        }
        assert!(state.hit_snapshot("dock-1").unwrap().expanded);
    }

    #[test]
    fn remove_window_never_removes_main() {
        let state = DockHitState::new();
        state.set_collapsed_width("dock-1", 300.0);
        state.remove_window(MAIN_WINDOW_LABEL);
        state.remove_window("dock-1");

        assert!(state.hit_snapshot(MAIN_WINDOW_LABEL).is_some());
        assert!(state.hit_snapshot("dock-1").is_none());
    }
}
