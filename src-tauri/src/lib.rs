mod clipboard;
mod converter;
mod dock;
mod lyrics;
mod media;
mod pomodoro;
mod power;
mod tray;
mod wallpaper;

use tauri::Manager;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri_plugin_autostart::MacosLauncher;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let state = app.state::<dock::DockHitState>();
            let tray_state = app.state::<tray::TrayState>();
            dock::show_dock(app, &state);
            tray_state.sync_visibility_label(true);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(dock::DockHitState::new())
        .manage(tray::TrayState::new())
        .manage(media::MediaController::new())
        .manage(lyrics::LyricsCache::new())
        .manage(converter::ConverterAccessState::new())
        .manage(clipboard::ClipboardManager::new())
        .manage(wallpaper::WallpaperManager::new())
        .manage(pomodoro::PomodoroRuntime::new())
        .invoke_handler(tauri::generate_handler![
            dock::set_collapsed_width,
            dock::set_expanded_size,
            dock::set_dock_pinned,
            dock::set_toast_visible,
            dock::set_dock_style,
            dock::set_display_mode,
            dock::set_dock_expanded,
            dock::open_github_repo,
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
            wallpaper::open_wallpaper_directory,
            pomodoro::pomodoro_get_state,
            pomodoro::pomodoro_start,
            pomodoro::pomodoro_pause,
            pomodoro::pomodoro_resume,
            pomodoro::pomodoro_skip,
            pomodoro::pomodoro_reset,
            pomodoro::pomodoro_reset_cycle,
            pomodoro::pomodoro_update_settings,
            pomodoro::pomodoro_pick_custom_sound,
            pomodoro::pomodoro_read_custom_sound,
            pomodoro::pomodoro_remove_custom_sound,
            pomodoro::pomodoro_dismiss_alert
        ])
        .setup(|app| {
            let controller = app.state::<media::MediaController>();
            controller.start(app.handle().clone());

            let clipboard_manager = app.state::<clipboard::ClipboardManager>();
            clipboard_manager.start(app.handle().clone());

            tray::setup_tray(app.handle())?;
            dock::setup_dock(app.handle());

            let pomodoro_runtime = app.state::<pomodoro::PomodoroRuntime>();
            pomodoro_runtime.start(app.handle().clone());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
