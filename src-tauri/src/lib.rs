pub mod commands;
pub mod db;
pub mod desktop;
pub mod google;
pub mod i18n;
pub mod models;
pub mod recurrence;
pub mod state;

use std::sync::atomic::Ordering;
use tauri::{Manager, RunEvent};
use tokio::sync::mpsc::unbounded_channel;

use crate::db::Db;
use crate::state::{AppState, DesktopSignal, SyncSignal};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            desktop::handle_single_instance_args(app, &argv);
        }))
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().args(["--minimized"]).build())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let db_path = app_data_dir.join("gcalender.db");
            let db = Db::open(&db_path).map_err(|e| std::io::Error::other(e.to_string()))?;
            let _ = db.ensure_demo_seed_if_empty(chrono::Utc::now());

            let local_tz = iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".to_string());
            let (sync_tx, sync_rx) = unbounded_channel::<SyncSignal>();
            let (desktop_tx, desktop_rx) = unbounded_channel::<DesktopSignal>();

            let state = AppState::new(db, sync_tx, desktop_tx, local_tz);
            app.manage(state);

            google::spawn_sync_worker(app.handle().clone(), sync_rx);
            desktop::init_desktop(app.handle(), desktop_rx)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::core::get_bootstrap_state,
            commands::core::query_event_instances,
            commands::core::search_fts,
            commands::core::create_event,
            commands::core::update_event,
            commands::core::delete_event,
            commands::core::rsvp_event,
            commands::core::update_calendar,
            commands::core::list_task_lists,
            commands::core::list_tasks,
            commands::core::create_task,
            commands::core::toggle_task,
            commands::core::update_task,
            commands::core::delete_task,
            commands::core::get_settings,
            commands::core::update_settings,
            commands::core::oauth_start,
            commands::core::oauth_status,
            commands::core::oauth_disconnect,
            commands::core::sync_now,
            commands::core::get_sync_status,
            commands::core::list_conflicts,
            commands::core::restore_conflict,
            commands::core::dismiss_conflict,
            commands::core::migrate_local_to_google,
            commands::core::discard_local_data,
            commands::desktop::open_window,
            commands::desktop::close_current_window,
            commands::desktop::get_taskbar_host_status,
            commands::desktop::test_toast_notification,
            commands::desktop::snooze_reminder,
        ]);

    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building GCalender application");

    app.run(|app_handle, event| {
        if let RunEvent::ExitRequested { code, api, .. } = event {
            if code.is_none() {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    if !state.tray_quit_requested.load(Ordering::SeqCst) {
                        api.prevent_exit();
                    }
                } else {
                    api.prevent_exit();
                }
            }
        }
    });
}
