mod display;
mod state;
mod window;

pub(crate) use state::DockHitState;
pub(crate) use window::{hide_dock, open_dock_tab, setup_dock, show_dock};

use display::DisplayMode;
use state::DockStyle;
use tauri::{AppHandle, Emitter, State, WebviewWindow};
use window::position_window_on_monitor;

#[tauri::command]
pub(crate) fn set_collapsed_width(
    window: WebviewWindow,
    hit_state: State<'_, DockHitState>,
    width: f64,
) {
    hit_state.set_collapsed_width(window.label(), width);
}

#[tauri::command]
pub(crate) fn set_expanded_size(
    window: WebviewWindow,
    hit_state: State<'_, DockHitState>,
    width: f64,
    height: f64,
) {
    hit_state.set_expanded_size(window.label(), width, height);
}

#[tauri::command]
pub(crate) fn set_dock_pinned(
    window: WebviewWindow,
    hit_state: State<'_, DockHitState>,
    pinned: bool,
) {
    hit_state.set_pinned(window.label(), pinned);
}

#[tauri::command]
pub(crate) fn set_toast_visible(
    window: WebviewWindow,
    hit_state: State<'_, DockHitState>,
    visible: bool,
) {
    hit_state.set_toast_visible(window.label(), visible);
}

#[tauri::command]
pub(crate) fn set_dock_style(hit_state: State<'_, DockHitState>, style: DockStyle) {
    hit_state.set_dock_style(style);
}

#[tauri::command]
pub(crate) async fn set_display_mode(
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
pub(crate) fn open_github_repo(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("https://github.com/Xuerns/Noku", None::<&str>)
        .map_err(|err| format!("Failed to open repository URL: {err}"))
}

#[tauri::command]
pub(crate) fn set_dock_expanded(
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
