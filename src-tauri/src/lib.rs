mod autostart;
mod commands;
pub mod config;
pub mod crypto;
pub mod downloader;
mod error;
pub mod job;
pub mod junction;
mod logs;
mod mariadb;
mod phpext;
#[allow(dead_code)]
pub mod path;
mod external_tools;
mod project_info;
mod services;
mod ssl;
mod vhost;

use config::ConfigCache;
use services::ServiceManager;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    Manager, RunEvent, WindowEvent,
};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config_cache = ConfigCache::new().expect("Failed to load initial config");

    // Create a Windows Job Object — all child processes will be assigned to it.
    // When Portkit exits (even via crash/force-kill), Windows automatically kills all children.
    let job_object = job::JobObject::new()
        .expect("Failed to create Job Object for process lifecycle management");

    let app = tauri::Builder::default()
        .manage(ServiceManager::new())
        .manage(config_cache)
        .manage(job_object)
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Clean up orphaned processes from previous sessions
            let manager = app.state::<ServiceManager>();
            let cache = app.state::<ConfigCache>();
            manager.cleanup_orphans(&cache);

            // Build the tray icon: left-click restores the window, menu offers
            // Show and Quit. The window itself is created hidden (see
            // tauri.conf.json) so we decide here whether to reveal it based on
            // the "Start minimized to tray" setting.
            let show_i = MenuItem::with_id(app, "show", "Show Portkit", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Portkit")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let tauri::tray::TrayIconEvent::Click {
                        button: tauri::tray::MouseButton::Left,
                        button_state: tauri::tray::MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.unminimize();
                            let _ = window.set_focus();
                        }
                    }
                })
                .build(app)?;

            // Reveal the main window on startup unless the user opted to start
            // minimized to the tray.
            let start_minimized = cache.read().map(|c| c.settings.start_minimized).unwrap_or(false);
            if !start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // Hitting the close (X) button hides the window to the tray instead
            // of quitting the app. Quitting is only done via the tray menu.
            if let WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    let _ = window.hide();
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_state,
            commands::setup_workspace,
            commands::reset_config,
            commands::switch_service_version,
            commands::start_service,
            commands::stop_service,
            commands::get_service_status,
            commands::update_settings,
            commands::download_binary,
            commands::import_binary,
            commands::start_php_fpm,
            commands::stop_php_fpm,
            commands::get_php_instances,
            commands::initialize_mariadb,
            commands::is_mariadb_initialized,
            commands::get_mariadb_password,
            commands::list_vhosts,
            commands::get_vhost_detail,
            commands::create_vhost,
            commands::delete_vhost,
            commands::toggle_vhost,
            commands::open_vhost_in_vscode,
            commands::open_vhost_in_terminal,
            commands::generate_ca,
            commands::install_ca,
            commands::check_ca_installed,
            commands::get_log_files,
            commands::read_log,
            commands::list_php_extensions,
            commands::toggle_php_extension,
            commands::check_updates,
            commands::backup_config,
            commands::restore_config,
            commands::add_download_entry,
            commands::remove_download_entry,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            // Gracefully stop all running services on app exit
            let manager = app_handle.state::<ServiceManager>();
            let cache = app_handle.state::<ConfigCache>();
            manager.shutdown_all(&cache);
        }
    });
}
