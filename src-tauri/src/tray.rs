use crate::DockHitState;
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, CheckMenuItemBuilder, MenuBuilder, MenuItem, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, Wry};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri_plugin_autostart::ManagerExt as _;

const TRAY_ID: &str = "noku-tray";
const MENU_TOGGLE_DOCK: &str = "toggle-dock";
const MENU_OPEN_SETTINGS: &str = "open-settings";
const MENU_TOGGLE_AUTOSTART: &str = "toggle-autostart";
const MENU_QUIT: &str = "quit-noku";

pub struct TrayState {
    toggle_item: Mutex<Option<MenuItem<Wry>>>,
    autostart_item: Mutex<Option<CheckMenuItem<Wry>>>,
}

impl TrayState {
    pub fn new() -> Self {
        Self {
            toggle_item: Mutex::new(None),
            autostart_item: Mutex::new(None),
        }
    }

    pub fn sync_visibility_label(&self, visible: bool) {
        if let Ok(guard) = self.toggle_item.lock() {
            if let Some(item) = guard.as_ref() {
                let label = if visible { "Hide Dock" } else { "Show Dock" };
                let _ = item.set_text(label);
            }
        }
    }

    pub fn sync_autostart_checked(&self, enabled: bool) {
        if let Ok(guard) = self.autostart_item.lock() {
            if let Some(item) = guard.as_ref() {
                let _ = item.set_checked(enabled);
            }
        }
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn read_autostart_state(app: &AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|err| format!("Failed to read startup setting: {err}"))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn read_autostart_state(_app: &AppHandle) -> Result<bool, String> {
    Ok(false)
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn write_autostart_state(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch
            .enable()
            .map_err(|err| format!("Failed to enable launch at startup: {err}"))?;
    } else {
        autolaunch
            .disable()
            .map_err(|err| format!("Failed to disable launch at startup: {err}"))?;
    }
    autolaunch
        .is_enabled()
        .map_err(|err| format!("Failed to verify startup setting: {err}"))
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn write_autostart_state(_app: &AppHandle, _enabled: bool) -> Result<bool, String> {
    Err(String::from("Launch at startup is only available on desktop"))
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let actual = write_autostart_state(app, enabled)?;
    let tray_state = app.state::<TrayState>();
    tray_state.sync_autostart_checked(actual);
    let _ = app.emit("autostart-changed", actual);
    Ok(actual)
}

fn toggle_dock_visibility(app: &AppHandle) {
    let hit_state = app.state::<DockHitState>();
    let tray_state = app.state::<TrayState>();
    if hit_state.is_visible() {
        crate::hide_dock(app, &hit_state);
        tray_state.sync_visibility_label(false);
    } else {
        crate::show_dock(app, &hit_state);
        tray_state.sync_visibility_label(true);
    }
}

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let initial_autostart = read_autostart_state(app).unwrap_or(false);

    let toggle_item = MenuItemBuilder::with_id(MENU_TOGGLE_DOCK, "Hide Dock").build(app)?;
    let settings_item = MenuItemBuilder::with_id(MENU_OPEN_SETTINGS, "Open Settings").build(app)?;
    let autostart_item = CheckMenuItemBuilder::with_id(MENU_TOGGLE_AUTOSTART, "Launch at Startup")
        .checked(initial_autostart)
        .build(app)?;
    let quit_item = MenuItemBuilder::with_id(MENU_QUIT, "Quit Noku").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&toggle_item)
        .item(&settings_item)
        .separator()
        .item(&autostart_item)
        .separator()
        .item(&quit_item)
        .build()?;

    let tray_state = app.state::<TrayState>();
    if let Ok(mut guard) = tray_state.toggle_item.lock() {
        *guard = Some(toggle_item);
    }
    if let Ok(mut guard) = tray_state.autostart_item.lock() {
        *guard = Some(autostart_item);
    }

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Noku")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_TOGGLE_DOCK => {
                toggle_dock_visibility(app);
            }
            MENU_OPEN_SETTINGS => {
                let hit_state = app.state::<DockHitState>();
                let tray_state = app.state::<TrayState>();
                crate::open_dock_tab(app, &hit_state, "settings");
                tray_state.sync_visibility_label(true);
            }
            MENU_TOGGLE_AUTOSTART => {
                let current = read_autostart_state(app).unwrap_or(false);
                if apply_autostart(app, !current).is_err() {
                    let tray_state = app.state::<TrayState>();
                    tray_state.sync_autostart_checked(current);
                }
            }
            MENU_QUIT => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_dock_visibility(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    read_autostart_state(&app)
}

#[tauri::command]
pub fn set_autostart_enabled(
    app: AppHandle,
    _tray_state: State<'_, TrayState>,
    enabled: bool,
) -> Result<bool, String> {
    apply_autostart(&app, enabled)
}
