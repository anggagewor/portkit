mod autostart;
mod commands;
pub mod config;
pub mod crypto;
mod db;
mod downloader;
mod error;
pub mod job;
pub mod junction;
mod logs;
mod mariadb;
mod phpext;
#[allow(dead_code)]
pub mod path;
mod services;
mod ssl;
mod vhost;

use config::ConfigCache;
use services::ServiceManager;
use tauri::{Manager, RunEvent};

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
            manager.cleanup_orphans();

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
            commands::db_list_databases,
            commands::db_list_tables,
            commands::db_describe_table,
            commands::db_run_query,
            commands::list_vhosts,
            commands::create_vhost,
            commands::delete_vhost,
            commands::toggle_vhost,
            commands::generate_ca,
            commands::install_ca,
            commands::check_ca_installed,
            commands::get_log_files,
            commands::read_log,
            commands::list_php_extensions,
            commands::toggle_php_extension,
            commands::db_export,
            commands::db_import,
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
            manager.shutdown_all();
        }
    });
}
