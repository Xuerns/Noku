use super::display::{DisplayMode, MonitorRect, MonitorTopology, plan_secondary_windows};
use super::state::{
    DOCK_WINDOW_HEIGHT, DOCK_WINDOW_WIDTH, DockHitState, HitEvalAction, MAIN_WINDOW_LABEL,
};
use crate::converter;
use std::sync::mpsc;
use std::time::Duration;
use tauri::{
    AppHandle, DragDropEvent, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent,
};

const MONITOR_CHECK_INTERVAL_TICKS: u8 = 25;

pub(super) fn position_window_on_monitor(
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

fn start_hover_watcher(watch_app: AppHandle) {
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
            if monitor_check_ticks >= MONITOR_CHECK_INTERVAL_TICKS || last_topology.is_none() {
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
}

pub(crate) fn setup_dock(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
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

    attach_window_handlers(app, &window);
    start_reconcile_worker(app.clone());
    start_hover_watcher(app.clone());
}

pub(crate) fn show_dock(app: &AppHandle, hit_state: &DockHitState) {
    hit_state.set_visible(true);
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
    hit_state.set_visible(false);
    hit_state.reset_all_windows_collapsed();

    for (label, window) in app.webview_windows() {
        let _ = window.set_ignore_cursor_events(true);
        let _ = app.emit_to(&label, "dock-hover", false);
        let _ = window.hide();
    }
}

pub(crate) fn open_dock_tab(app: &AppHandle, hit_state: &DockHitState, tab: &str) {
    hit_state.set_visible(true);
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
