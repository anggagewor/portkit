mod commands;
mod config;
mod crypto;
mod downloader;
mod junction;
mod mariadb;
mod services;

use services::ServiceManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(ServiceManager::new())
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
            Ok(())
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
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
