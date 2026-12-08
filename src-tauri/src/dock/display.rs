use serde::{Deserialize, Serialize};
use tauri::{PhysicalPosition, WebviewWindow};

pub(crate) const FOLLOW_SWITCH_DEBOUNCE_TICKS: u8 = 10;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DisplayMode {
    #[default]
    Primary,
    Follow,
    All,
}

impl DisplayMode {
    pub(crate) const fn to_u8(self) -> u8 {
        match self {
            Self::Primary => 0,
            Self::Follow => 1,
            Self::All => 2,
        }
    }

    pub(crate) const fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::Follow,
            2 => Self::All,
            _ => Self::Primary,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MonitorRect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) scale_bits: u64,
}

impl MonitorRect {
    pub(crate) fn from_tauri(monitor: &tauri::Monitor) -> Self {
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

    pub(crate) fn scale_factor(self) -> f64 {
        let scale = f64::from_bits(self.scale_bits);
        if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        }
    }

    pub(crate) fn expected_physical_width(self, logical_width: f64) -> u32 {
        (logical_width * self.scale_factor()).round().max(1.0) as u32
    }

    pub(crate) fn top_center_position(self, win_width: u32) -> PhysicalPosition<i32> {
        let x = self.x + ((self.width as i32 - win_width as i32) / 2);
        PhysicalPosition::new(x, self.y)
    }

    pub(crate) fn contains_point(self, x: f64, y: f64) -> bool {
        let left = self.x as f64;
        let top = self.y as f64;
        let right = left + self.width as f64;
        let bottom = top + self.height as f64;
        x >= left && x < right && y >= top && y < bottom
    }

    fn sort_key(self) -> (i32, i32, u32, u32) {
        (self.x, self.y, self.width, self.height)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MonitorTopology {
    pub(crate) monitors: Vec<MonitorRect>,
    pub(crate) primary: Option<MonitorRect>,
}

impl MonitorTopology {
    pub(crate) fn capture(window: &WebviewWindow) -> Self {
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

    pub(crate) fn primary_monitor(&self) -> Option<MonitorRect> {
        if let Some(primary) = self.primary
            && (self.monitors.is_empty() || self.monitors.contains(&primary))
        {
            return Some(primary);
        }
        self.monitors.first().copied().or(self.primary)
    }

    pub(crate) fn contains(&self, monitor: MonitorRect) -> bool {
        if self.monitors.is_empty() {
            return self.primary == Some(monitor);
        }
        self.monitors.contains(&monitor)
    }

    pub(crate) fn monitor_at_point(&self, x: f64, y: f64) -> Option<MonitorRect> {
        if let Some(found) = self
            .monitors
            .iter()
            .copied()
            .find(|monitor| monitor.contains_point(x, y))
        {
            return Some(found);
        }
        if self.monitors.is_empty() {
            return self.primary.filter(|monitor| monitor.contains_point(x, y));
        }
        None
    }

    pub(crate) fn secondary_monitors(&self) -> Vec<MonitorRect> {
        let primary = self.primary_monitor();
        let mut secondaries = Vec::new();
        for monitor in &self.monitors {
            if Some(*monitor) == primary {
                continue;
            }
            if !secondaries.contains(monitor) {
                secondaries.push(*monitor);
            }
        }
        secondaries.sort_by_key(|monitor| monitor.sort_key());
        secondaries
    }

    pub(crate) fn resolve_monitor(&self, previous: Option<MonitorRect>) -> Option<MonitorRect> {
        if let Some(prev) = previous {
            if self.contains(prev) {
                return Some(prev);
            }
            if let Some(same_origin) = self
                .monitors
                .iter()
                .copied()
                .find(|monitor| monitor.x == prev.x && monitor.y == prev.y)
            {
                return Some(same_origin);
            }
        }
        self.primary_monitor()
    }

    pub(crate) fn needs_reposition(
        &self,
        previous: Option<&Self>,
        target: MonitorRect,
        outer_pos: PhysicalPosition<i32>,
        win_width: u32,
    ) -> bool {
        if previous != Some(self) {
            return true;
        }
        target.top_center_position(win_width) != outer_pos
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct FollowTracker {
    active_monitor: Option<MonitorRect>,
    candidate_monitor: Option<MonitorRect>,
    candidate_ticks: u8,
}

impl FollowTracker {
    #[cfg(test)]
    pub(crate) fn active_monitor(&self) -> Option<MonitorRect> {
        self.active_monitor
    }

    pub(crate) fn reset(&mut self, monitor: Option<MonitorRect>) {
        self.active_monitor = monitor;
        self.candidate_monitor = None;
        self.candidate_ticks = 0;
    }

    pub(crate) fn evaluate(
        &mut self,
        cursor_pos: Option<(f64, f64)>,
        topology: &MonitorTopology,
        locked_out: bool,
    ) -> Option<MonitorRect> {
        let active = match self.active_monitor {
            Some(prev) if topology.contains(prev) => prev,
            Some(prev) => {
                let fallback = topology.resolve_monitor(Some(prev));
                self.reset(fallback);
                return fallback;
            }
            None => {
                let initial = cursor_pos
                    .and_then(|(x, y)| topology.monitor_at_point(x, y))
                    .or_else(|| topology.primary_monitor());
                self.reset(initial);
                return initial;
            }
        };

        if locked_out {
            self.candidate_monitor = None;
            self.candidate_ticks = 0;
            return None;
        }

        let Some(cursor_monitor) = cursor_pos.and_then(|(x, y)| topology.monitor_at_point(x, y))
        else {
            self.candidate_monitor = None;
            self.candidate_ticks = 0;
            return None;
        };

        if cursor_monitor == active {
            self.candidate_monitor = None;
            self.candidate_ticks = 0;
            return None;
        }

        if self.candidate_monitor == Some(cursor_monitor) {
            self.candidate_ticks = self.candidate_ticks.saturating_add(1);
        } else {
            self.candidate_monitor = Some(cursor_monitor);
            self.candidate_ticks = 1;
        }

        if self.candidate_ticks >= FOLLOW_SWITCH_DEBOUNCE_TICKS {
            self.active_monitor = Some(cursor_monitor);
            self.candidate_monitor = None;
            self.candidate_ticks = 0;
            return Some(cursor_monitor);
        }

        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SecondaryAssignment {
    pub(crate) label: String,
    pub(crate) monitor: MonitorRect,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SecondaryReconcilePlan {
    pub(crate) keep: Vec<SecondaryAssignment>,
    pub(crate) spawn: Vec<MonitorRect>,
    pub(crate) close: Vec<String>,
}

pub(crate) fn plan_secondary_windows(
    existing: &[(String, Option<MonitorRect>)],
    desired: &[MonitorRect],
) -> SecondaryReconcilePlan {
    let mut plan = SecondaryReconcilePlan::default();
    let mut unmatched_desired: Vec<MonitorRect> = desired.to_vec();
    let mut remaining_existing: Vec<(String, Option<MonitorRect>)> = existing.to_vec();
    remaining_existing.sort_by(|a, b| a.0.cmp(&b.0));

    let mut after_exact = Vec::new();
    for (label, assigned) in remaining_existing {
        if let Some(prev) = assigned
            && let Some(pos) = unmatched_desired.iter().position(|m| *m == prev)
        {
            let matched = unmatched_desired.remove(pos);
            plan.keep.push(SecondaryAssignment {
                label,
                monitor: matched,
            });
        } else {
            after_exact.push((label, assigned));
        }
    }

    let mut after_origin = Vec::new();
    for (label, assigned) in after_exact {
        if let Some(prev) = assigned
            && let Some(pos) = unmatched_desired
                .iter()
                .position(|m| m.x == prev.x && m.y == prev.y)
        {
            let matched = unmatched_desired.remove(pos);
            plan.keep.push(SecondaryAssignment {
                label,
                monitor: matched,
            });
        } else {
            after_origin.push(label);
        }
    }

    for label in after_origin {
        if !unmatched_desired.is_empty() {
            let monitor = unmatched_desired.remove(0);
            plan.keep.push(SecondaryAssignment { label, monitor });
        } else {
            plan.close.push(label);
        }
    }

    plan.spawn = unmatched_desired;
    plan
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn display_mode_roundtrips_through_u8() {
        assert_eq!(
            DisplayMode::from_u8(DisplayMode::Primary.to_u8()),
            DisplayMode::Primary
        );
        assert_eq!(
            DisplayMode::from_u8(DisplayMode::Follow.to_u8()),
            DisplayMode::Follow
        );
        assert_eq!(
            DisplayMode::from_u8(DisplayMode::All.to_u8()),
            DisplayMode::All
        );
        assert_eq!(DisplayMode::from_u8(99), DisplayMode::Primary);
    }

    #[test]
    fn target_monitor_prefers_active_primary() {
        let primary = monitor(0, 0, 1920, 1080, 1.0);
        let secondary = monitor(1920, 0, 2560, 1440, 1.25);
        let topology = MonitorTopology {
            monitors: vec![secondary, primary],
            primary: Some(primary),
        };

        assert_eq!(topology.primary_monitor(), Some(primary));
    }

    #[test]
    fn target_monitor_falls_back_when_primary_missing() {
        let disconnected_primary = monitor(0, 0, 1920, 1080, 1.0);
        let remaining = monitor(1920, 0, 2560, 1440, 1.0);
        let topology = MonitorTopology {
            monitors: vec![remaining],
            primary: Some(disconnected_primary),
        };

        assert_eq!(topology.primary_monitor(), Some(remaining));

        let no_primary = MonitorTopology {
            monitors: vec![remaining],
            primary: None,
        };
        assert_eq!(no_primary.primary_monitor(), Some(remaining));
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
    fn contains_point_and_monitor_at_point_handle_negative_and_boundary_coords() {
        let left = monitor(-1920, 0, 1920, 1080, 1.0);
        let primary = monitor(0, 0, 1920, 1080, 1.25);
        let topology = MonitorTopology {
            monitors: vec![primary, left],
            primary: Some(primary),
        };

        assert!(left.contains_point(-1920.0, 0.0));
        assert!(left.contains_point(-1.0, 1079.0));
        assert!(!left.contains_point(0.0, 0.0));
        assert_eq!(topology.monitor_at_point(-500.0, 300.0), Some(left));
        assert_eq!(topology.monitor_at_point(0.0, 0.0), Some(primary));
        assert_eq!(topology.monitor_at_point(1920.0, 500.0), None);
    }

    #[test]
    fn secondary_monitors_excludes_primary_and_sorts_deterministically() {
        let left = monitor(-1920, 0, 1920, 1080, 1.0);
        let primary = monitor(0, 0, 1920, 1080, 1.0);
        let right = monitor(1920, 0, 2560, 1440, 1.5);
        let topology = MonitorTopology {
            monitors: vec![right, primary, left, right],
            primary: Some(primary),
        };

        assert_eq!(topology.secondary_monitors(), vec![left, right]);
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
        assert!(dual.needs_reposition(None, primary, centered_primary, 900));
        assert!(!dual.needs_reposition(Some(&dual), primary, centered_primary, 900));
        assert!(dual.needs_reposition(
            Some(&dual),
            primary,
            PhysicalPosition::new(centered_primary.x + 40, centered_primary.y),
            900
        ));
        assert!(single_after_disconnect.needs_reposition(
            Some(&dual),
            secondary,
            centered_primary,
            900
        ));
    }

    #[test]
    fn follow_tracker_debounces_and_respects_lockout() {
        let primary = monitor(0, 0, 1920, 1080, 1.0);
        let secondary = monitor(1920, 0, 2560, 1440, 1.25);
        let third = monitor(-1920, 0, 1920, 1080, 1.0);
        let topology = MonitorTopology {
            monitors: vec![primary, secondary, third],
            primary: Some(primary),
        };

        let mut tracker = FollowTracker::default();
        assert_eq!(
            tracker.evaluate(Some((500.0, 500.0)), &topology, false),
            Some(primary)
        );

        for _ in 0..(FOLLOW_SWITCH_DEBOUNCE_TICKS - 1) {
            assert_eq!(
                tracker.evaluate(Some((2100.0, 400.0)), &topology, false),
                None
            );
        }
        assert_eq!(
            tracker.evaluate(Some((500.0, 500.0)), &topology, false),
            None
        );

        for _ in 0..(FOLLOW_SWITCH_DEBOUNCE_TICKS - 1) {
            assert_eq!(
                tracker.evaluate(Some((2100.0, 400.0)), &topology, false),
                None
            );
        }
        assert_eq!(
            tracker.evaluate(Some((2100.0, 400.0)), &topology, true),
            None
        );
        assert_eq!(tracker.active_monitor(), Some(primary));

        for _ in 0..(FOLLOW_SWITCH_DEBOUNCE_TICKS - 1) {
            assert_eq!(
                tracker.evaluate(Some((2100.0, 400.0)), &topology, false),
                None
            );
        }
        assert_eq!(
            tracker.evaluate(Some((2100.0, 400.0)), &topology, false),
            Some(secondary)
        );
        assert_eq!(tracker.active_monitor(), Some(secondary));

        for _ in 0..5 {
            assert_eq!(
                tracker.evaluate(Some((-500.0, 300.0)), &topology, false),
                None
            );
        }
        for _ in 0..(FOLLOW_SWITCH_DEBOUNCE_TICKS - 1) {
            assert_eq!(
                tracker.evaluate(Some((500.0, 300.0)), &topology, false),
                None
            );
        }
        assert_eq!(
            tracker.evaluate(Some((500.0, 300.0)), &topology, false),
            Some(primary)
        );
    }

    #[test]
    fn follow_tracker_falls_back_immediately_on_disconnect() {
        let primary = monitor(0, 0, 1920, 1080, 1.0);
        let secondary = monitor(1920, 0, 2560, 1440, 1.0);
        let dual = MonitorTopology {
            monitors: vec![primary, secondary],
            primary: Some(primary),
        };
        let single = MonitorTopology {
            monitors: vec![primary],
            primary: Some(primary),
        };

        let mut tracker = FollowTracker::default();
        tracker.reset(Some(secondary));
        assert_eq!(tracker.evaluate(Some((2100.0, 200.0)), &dual, true), None);
        assert_eq!(
            tracker.evaluate(Some((2100.0, 200.0)), &single, true),
            Some(primary)
        );
        assert_eq!(tracker.active_monitor(), Some(primary));
    }

    #[test]
    fn plan_secondary_windows_handles_spawn_reuse_dpi_change_and_close() {
        let m2 = monitor(1920, 0, 1920, 1080, 1.0);
        let m2_hidpi = monitor(1920, 0, 2560, 1440, 1.5);
        let m3 = monitor(-1920, 0, 1920, 1080, 1.0);

        let initial = plan_secondary_windows(&[], &[m2, m3]);
        assert!(initial.keep.is_empty());
        assert!(initial.close.is_empty());
        assert_eq!(initial.spawn, vec![m2, m3]);

        let existing = vec![
            (String::from("dock-1"), Some(m2)),
            (String::from("dock-2"), Some(m3)),
        ];
        let dpi_changed = plan_secondary_windows(&existing, &[m2_hidpi, m3]);
        assert!(dpi_changed.spawn.is_empty());
        assert!(dpi_changed.close.is_empty());
        assert_eq!(
            dpi_changed.keep,
            vec![
                SecondaryAssignment {
                    label: String::from("dock-2"),
                    monitor: m3,
                },
                SecondaryAssignment {
                    label: String::from("dock-1"),
                    monitor: m2_hidpi,
                },
            ]
        );

        let disconnected = plan_secondary_windows(&existing, &[m3]);
        assert!(disconnected.spawn.is_empty());
        assert_eq!(disconnected.close, vec![String::from("dock-1")]);
        assert_eq!(
            disconnected.keep,
            vec![SecondaryAssignment {
                label: String::from("dock-2"),
                monitor: m3,
            }]
        );

        let cleared = plan_secondary_windows(&existing, &[]);
        assert!(cleared.keep.is_empty());
        assert!(cleared.spawn.is_empty());
        assert_eq!(
            cleared.close,
            vec![String::from("dock-1"), String::from("dock-2")]
        );
    }
}
