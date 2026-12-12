use super::machine::PomodoroNotification;
use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::{NotificationExt, PermissionState};

pub fn show<R: Runtime>(app: &AppHandle<R>, notification: &PomodoroNotification) {
    let manager = app.notification();
    let granted = matches!(manager.permission_state(), Ok(PermissionState::Granted))
        || matches!(manager.request_permission(), Ok(PermissionState::Granted));

    if !granted {
        return;
    }

    let _ = manager
        .builder()
        .title("Noku")
        .body(notification.message.clone())
        .show();
}
