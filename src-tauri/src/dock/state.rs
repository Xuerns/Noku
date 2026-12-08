use super::display::{DisplayMode, FollowTracker, MonitorRect, MonitorTopology};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub(super) const MAIN_WINDOW_LABEL: &str = "main";
pub(super) const DOCK_WINDOW_WIDTH: f64 = 900.0;
pub(super) const DOCK_WINDOW_HEIGHT: f64 = 460.0;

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DockStyle {
    #[default]
    Notch,
    Capsule,
}

impl DockStyle {
    pub(super) const fn to_u8(self) -> u8 {
        match self {
            Self::Notch => 0,
            Self::Capsule => 1,
        }
    }

    pub(super) const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Capsule,
            _ => Self::Notch,
        }
    }

    pub(super) fn hit_bounds(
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
pub(super) struct WindowHitSnapshot {
    pub(super) collapsed_width: f64,
    pub(super) expanded_width: f64,
    pub(super) expanded_height: f64,
    pub(super) expanded: bool,
    pub(super) toast_visible: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HitEvalAction {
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
    pub(crate) fn new() -> Self {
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

    pub(super) fn set_reconcile_sender(&self, sender: Sender<bool>) {
        if let Ok(mut guard) = self.reconcile_tx.lock() {
            *guard = Some(sender);
        }
    }

    pub(super) fn request_reconcile(&self, move_follow_to_cursor: bool) {
        if let Ok(guard) = self.reconcile_tx.lock()
            && let Some(sender) = guard.as_ref()
        {
            let _ = sender.send(move_follow_to_cursor);
        }
    }

    pub(crate) fn is_visible(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
    }

    pub(super) fn set_visible(&self, visible: bool) {
        self.visible.store(visible, Ordering::Relaxed);
    }

    pub(super) fn dock_style(&self) -> DockStyle {
        DockStyle::from_u8(self.dock_style.load(Ordering::Relaxed))
    }

    pub(super) fn set_dock_style(&self, style: DockStyle) {
        self.dock_style.store(style.to_u8(), Ordering::Relaxed);
    }

    pub(super) fn display_mode(&self) -> DisplayMode {
        DisplayMode::from_u8(self.display_mode.load(Ordering::Relaxed))
    }

    pub(super) fn swap_display_mode(&self, mode: DisplayMode) -> DisplayMode {
        DisplayMode::from_u8(self.display_mode.swap(mode.to_u8(), Ordering::Relaxed))
    }

    pub(super) fn allocate_secondary_label(&self) -> String {
        let id = self.next_window_id.fetch_add(1, Ordering::Relaxed);
        format!("dock-{id}")
    }

    fn with_window_mut<R>(
        &self,
        label: &str,
        f: impl FnOnce(&mut WindowDockState) -> R,
    ) -> Option<R> {
        let mut guard = self.windows.lock().ok()?;
        let entry = guard.entry(label.to_string()).or_default();
        Some(f(entry))
    }

    pub(super) fn set_collapsed_width(&self, label: &str, width: f64) {
        let clamped = if width.is_finite() {
            width.clamp(MIN_COLLAPSED_W, MAX_COLLAPSED_W)
        } else {
            DEFAULT_COLLAPSED_W
        };
        let _ = self.with_window_mut(label, |state| {
            state.collapsed_width = clamped;
        });
    }

    pub(super) fn set_expanded_size(&self, label: &str, width: f64, height: f64) {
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

    pub(super) fn set_pinned(&self, label: &str, pinned: bool) {
        let _ = self.with_window_mut(label, |state| {
            state.pinned = pinned;
        });
    }

    pub(super) fn set_toast_visible(&self, label: &str, visible: bool) {
        let _ = self.with_window_mut(label, |state| {
            state.toast_visible = visible;
        });
    }

    pub(super) fn set_expanded(&self, label: &str, expanded: bool) {
        if expanded {
            self.visible.store(true, Ordering::Relaxed);
        }
        let _ = self.with_window_mut(label, |state| {
            state.expanded = expanded;
            state.leave_ticks = 0;
            state.open_grace_ticks = if expanded { TRAY_OPEN_GRACE_TICKS } else { 0 };
        });
    }

    pub(super) fn reset_all_windows_collapsed(&self) {
        if let Ok(mut guard) = self.windows.lock() {
            for state in guard.values_mut() {
                state.expanded = false;
                state.open_grace_ticks = 0;
                state.leave_ticks = 0;
            }
        }
    }

    pub(super) fn set_assigned_monitor(&self, label: &str, monitor: Option<MonitorRect>) {
        let _ = self.with_window_mut(label, |state| {
            state.assigned_monitor = monitor;
        });
    }

    pub(super) fn assigned_monitor(&self, label: &str) -> Option<MonitorRect> {
        let guard = self.windows.lock().ok()?;
        guard.get(label).and_then(|state| state.assigned_monitor)
    }

    pub(super) fn remove_window(&self, label: &str) {
        if label == MAIN_WINDOW_LABEL {
            return;
        }
        if let Ok(mut guard) = self.windows.lock() {
            guard.remove(label);
        }
    }

    pub(super) fn all_window_labels(&self) -> Vec<String> {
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

    pub(super) fn secondary_assignments(&self) -> Vec<(String, Option<MonitorRect>)> {
        let Ok(guard) = self.windows.lock() else {
            return Vec::new();
        };
        guard
            .iter()
            .filter(|(label, _)| label.as_str() != MAIN_WINDOW_LABEL)
            .map(|(label, state)| (label.clone(), state.assigned_monitor))
            .collect()
    }

    pub(super) fn window_for_monitor(&self, monitor: MonitorRect) -> Option<String> {
        let guard = self.windows.lock().ok()?;
        guard
            .iter()
            .find(|(_, state)| state.assigned_monitor == Some(monitor))
            .map(|(label, _)| label.clone())
    }

    pub(super) fn is_main_follow_locked(&self) -> bool {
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

    pub(super) fn reset_follow_monitor(&self, monitor: Option<MonitorRect>) {
        if let Ok(mut tracker) = self.follow_tracker.lock() {
            tracker.reset(monitor);
        }
    }

    pub(super) fn evaluate_follow(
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

    pub(super) fn hit_snapshot(&self, label: &str) -> Option<WindowHitSnapshot> {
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

    pub(super) fn on_drag_enter_or_over(&self, label: &str) -> (bool, bool) {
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

    pub(super) fn on_drag_end(&self, label: &str) {
        let _ = self.with_window_mut(label, |state| {
            state.dragging_files = false;
        });
    }

    pub(super) fn evaluate_window_hit(&self, label: &str, inside: bool) -> HitEvalAction {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_expanded_updates_visibility_expansion_and_grace_ticks_per_window() {
        let state = DockHitState::new();
        assert!(!state.hit_snapshot(MAIN_WINDOW_LABEL).unwrap().expanded);

        state.set_visible(false);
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
            assert_eq!(
                state.evaluate_window_hit("dock-1", false),
                HitEvalAction::None
            );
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
