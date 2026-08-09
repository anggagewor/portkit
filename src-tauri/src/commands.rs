use serde::Serialize;
use tauri::State;

use crate::config::{self, DownloadEntry, PortkitConfig};
use crate::downloader;
use crate::junction;
use crate::services::{PhpInstance, ServiceManager};

#[derive(Debug, Clone, Serialize)]
pub struct ServiceStatus {
    pub id: String,
    pub name: String,
    pub active_version: String,
    pub running: bool,
    pub port: Option<u16>,
    pub available_versions: Vec<String>,
    pub download_options: Vec<DownloadEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppState {
    pub is_configured: bool,
    pub base_path: String,
    pub services: Vec<ServiceStatus>,
    pub www_path: String,
    pub settings: config::Settings,
}

/// Get full app state - all services with their status and available versions
#[tauri::command]
pub fn get_app_state(manager: State<'_, ServiceManager>) -> Result<AppState, String> {
    let config = PortkitConfig::load()?;

    if !config.is_configured() {
        return Ok(AppState {
            is_configured: false,
            base_path: String::new(),
            services: Vec::new(),
            www_path: String::new(),
            settings: config.settings,
        });
    }

    let mut services: Vec<ServiceStatus> = Vec::new();

    for (id, svc) in &config.services {
        let versions = config::scan_versions(&svc.versions_dir).unwrap_or_default();
        let running = manager.is_running(id);
        let download_options = config.download_registry.get(id).cloned().unwrap_or_default();

        services.push(ServiceStatus {
            id: id.clone(),
            name: svc.name.clone(),
            active_version: svc.active_version.clone(),
            running,
            port: svc.port,
            available_versions: versions,
            download_options,
        });
    }

    services.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(AppState {
        is_configured: true,
        base_path: config.base_path.clone(),
        services,
        www_path: config.www_path.clone(),
        settings: config.settings.clone(),
    })
}

/// Setup workspace: scaffold folders and save configured config
#[tauri::command]
pub fn setup_workspace(base_path: String) -> Result<String, String> {
    let base = base_path.replace('\\', "/");

    // Scaffold directory structure
    config::scaffold_workspace(&base)?;

    // Create configured config
    let config = PortkitConfig::from_base_path(&base);
    config.save()?;

    Ok(format!("Workspace created at {}", base))
}

/// Reset config to default (backup first)
#[tauri::command]
pub fn reset_config() -> Result<String, String> {
    PortkitConfig::reset()
}

/// Switch a service to a different version
#[tauri::command]
pub fn switch_service_version(
    service_id: String,
    new_version: String,
    manager: State<'_, ServiceManager>,
) -> Result<String, String> {
    if manager.is_running(&service_id) {
        return Err("Stop the service before switching versions".to_string());
    }

    let mut config = PortkitConfig::load()?;

    let service = config.services.get_mut(&service_id)
        .ok_or_else(|| format!("Service '{}' not found", service_id))?;

    junction::switch_version(&service.bin_link, &service.versions_dir, &new_version)?;

    service.active_version = new_version.clone();
    config.save()?;

    Ok(format!("Switched to {}", new_version))
}

/// Start a service
#[tauri::command]
pub fn start_service(
    service_id: String,
    manager: State<'_, ServiceManager>,
) -> Result<String, String> {
    let config = PortkitConfig::load()?;
    manager.start_service(&service_id, &config)
}

/// Stop a service
#[tauri::command]
pub fn stop_service(
    service_id: String,
    manager: State<'_, ServiceManager>,
) -> Result<String, String> {
    let config = PortkitConfig::load()?;
    manager.stop_service(&service_id, &config)
}

/// Get service status
#[tauri::command]
pub fn get_service_status(
    service_id: String,
    manager: State<'_, ServiceManager>,
) -> Result<bool, String> {
    Ok(manager.is_running(&service_id))
}

/// Update app settings
#[tauri::command]
pub fn update_settings(settings: config::Settings) -> Result<(), String> {
    let mut config = PortkitConfig::load()?;
    config.settings = settings;
    config.save()
}

/// Download a binary from registry URL and extract it
#[tauri::command]
pub async fn download_binary(
    app: tauri::AppHandle,
    service_id: String,
    version: String,
    url: String,
) -> Result<String, String> {
    let config = PortkitConfig::load()?;

    let service = config.services.get(&service_id)
        .ok_or_else(|| format!("Service '{}' not found", service_id))?;

    let versions_dir = service.versions_dir.replace('/', "\\");

    downloader::download_and_extract(&app, &url, &versions_dir, &version, &service_id).await
}

/// Import a local zip file for a service
#[tauri::command]
pub async fn import_binary(
    service_id: String,
    zip_path: String,
    version_name: String,
) -> Result<String, String> {
    let config = PortkitConfig::load()?;

    let service = config.services.get(&service_id)
        .ok_or_else(|| format!("Service '{}' not found", service_id))?;

    let versions_dir = service.versions_dir.replace('/', "\\");

    let result = tokio::task::spawn_blocking(move || {
        downloader::import_zip_file(&zip_path, &versions_dir, &version_name)
    })
    .await
    .map_err(|e| format!("Task failed: {}", e))?;

    result
}

// ─── PHP FPM Commands ─────────────────────────────────────────────

/// Start PHP-CGI for a specific version
#[tauri::command]
pub fn start_php_fpm(
    version: String,
    manager: State<'_, ServiceManager>,
) -> Result<PhpInstance, String> {
    let config = PortkitConfig::load()?;
    let php_service = config.services.get("php")
        .ok_or("PHP service not configured")?;
    let versions_dir = php_service.versions_dir.replace('/', "\\");
    manager.start_php_fpm(&version, &versions_dir)
}

/// Stop PHP-CGI for a specific version
#[tauri::command]
pub fn stop_php_fpm(
    version: String,
    manager: State<'_, ServiceManager>,
) -> Result<String, String> {
    manager.stop_php_fpm(&version)
}

/// Get all PHP instances (installed versions with running state)
#[tauri::command]
pub fn get_php_instances(
    manager: State<'_, ServiceManager>,
) -> Result<Vec<PhpInstance>, String> {
    let config = PortkitConfig::load()?;
    let php_service = config.services.get("php")
        .ok_or("PHP service not configured")?;

    let versions = config::scan_versions(&php_service.versions_dir).unwrap_or_default();
    let versions_dir = php_service.versions_dir.replace('/', "\\");

    Ok(manager.get_php_instances(&versions, &versions_dir))
}

// ─── MariaDB Commands ─────────────────────────────────────────────

/// Initialize MariaDB for a specific version (first-time setup)
#[tauri::command]
pub fn initialize_mariadb(version: String, password: String) -> Result<String, String> {
    if password.is_empty() {
        return Err("Password cannot be empty".to_string());
    }
    if version.is_empty() {
        return Err("Version is required".to_string());
    }
    crate::mariadb::initialize(&version, &password)
}

/// Check if a specific MariaDB version has been initialized
#[tauri::command]
pub fn is_mariadb_initialized(version: String) -> Result<bool, String> {
    crate::mariadb::is_initialized(&version)
}

/// Get decrypted MariaDB root password for a specific version
#[tauri::command]
pub fn get_mariadb_password(version: String) -> Result<String, String> {
    crate::mariadb::get_password(&version)
}

// ─── Database Manager Commands ────────────────────────────────────

/// List all databases
#[tauri::command]
pub fn db_list_databases() -> Result<Vec<String>, String> {
    crate::db::list_databases()
}

/// List tables in a database
#[tauri::command]
pub fn db_list_tables(database: String) -> Result<Vec<String>, String> {
    crate::db::list_tables(&database)
}

/// Describe a table structure
#[tauri::command]
pub fn db_describe_table(database: String, table: String) -> Result<crate::db::QueryResult, String> {
    crate::db::describe_table(&database, &table)
}

/// Run an arbitrary SQL query
#[tauri::command]
pub fn db_run_query(sql: String, database: Option<String>) -> Result<crate::db::QueryResult, String> {
    crate::db::execute_query(&sql, database.as_deref())
}
