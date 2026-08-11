use serde::Serialize;
use tauri::State;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::config::{self, ConfigCache, DownloadEntry, PortkitConfig};
use crate::downloader;
use crate::junction;
use crate::job::JobObject;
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
pub fn get_app_state(
    manager: State<'_, ServiceManager>,
    cache: State<'_, ConfigCache>,
) -> Result<AppState, String> {
    let config = cache.read()?;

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
pub fn setup_workspace(base_path: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    let base = base_path.replace('\\', "/");

    // Scaffold directory structure
    config::scaffold_workspace(&base)?;

    // Create configured config and update cache
    let config = PortkitConfig::from_base_path(&base);
    cache.replace(config.clone())?;

    // Unblock scripts in all existing version directories (fixes .ps1 Zone.Identifier
    // blocks for versions downloaded before this fix or copied from another machine)
    unblock_existing_versions(&config);

    Ok(format!("Workspace created at {}", base))
}

/// Reset config to default (backup first)
#[tauri::command]
pub fn reset_config(cache: State<'_, ConfigCache>) -> Result<String, String> {
    let result = PortkitConfig::reset()?;
    cache.reload()?;
    Ok(result)
}

/// Switch a service to a different version
#[tauri::command]
pub fn switch_service_version(
    service_id: String,
    new_version: String,
    manager: State<'_, ServiceManager>,
    cache: State<'_, ConfigCache>,
) -> Result<String, String> {
    if manager.is_running(&service_id) {
        return Err("Stop the service before switching versions".to_string());
    }

    let config = cache.read()?;

    let service = config.services.get(&service_id)
        .ok_or_else(|| format!("Service '{}' not found", service_id))?;

    junction::switch_version(&service.bin_link, &service.versions_dir, &new_version)?;

    // Ensure the bin path is in User PATH
    let path_entry = crate::path::get_path_entry(&service.bin_link, &service_id);
    let _ = crate::path::add_to_user_path(&path_entry);

    cache.write(|cfg| {
        if let Some(svc) = cfg.services.get_mut(&service_id) {
            svc.active_version = new_version.clone();
        }
    })?;

    Ok(format!("Switched to {}", new_version))
}

/// Start a service
#[tauri::command]
pub fn start_service(
    service_id: String,
    manager: State<'_, ServiceManager>,
    cache: State<'_, ConfigCache>,
    job: State<'_, JobObject>,
) -> Result<String, String> {
    let config = cache.read()?;
    manager.start_service(&service_id, &config, &job)
}

/// Stop a service
#[tauri::command]
pub fn stop_service(
    service_id: String,
    manager: State<'_, ServiceManager>,
    cache: State<'_, ConfigCache>,
) -> Result<String, String> {
    let config = cache.read()?;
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
pub fn update_settings(settings: config::Settings, cache: State<'_, ConfigCache>) -> Result<(), String> {
    let old_settings = cache.read()?.settings.clone();

    cache.write(|cfg| {
        cfg.settings = settings.clone();
    })?;

    // Handle autostart toggle
    if settings.start_with_windows != old_settings.start_with_windows {
        if settings.start_with_windows {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to get exe path: {}", e))?
                .to_string_lossy()
                .to_string();
            crate::autostart::enable_autostart(&exe)?;
        } else {
            crate::autostart::disable_autostart()?;
        }
    }

    Ok(())
}

/// Download a binary from registry URL and extract it
#[tauri::command]
pub async fn download_binary(
    app: tauri::AppHandle,
    service_id: String,
    version: String,
    url: String,
    cache: State<'_, ConfigCache>,
) -> Result<String, String> {
    let config = cache.read()?;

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
    cache: State<'_, ConfigCache>,
) -> Result<String, String> {
    let config = cache.read()?;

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
    cache: State<'_, ConfigCache>,
    job: State<'_, JobObject>,
) -> Result<PhpInstance, String> {
    let config = cache.read()?;
    let php_service = config.services.get("php")
        .ok_or("PHP service not configured")?;
    let versions_dir = php_service.versions_dir.replace('/', "\\");
    manager.start_php_fpm(&version, &versions_dir, config.settings.php_port_min, config.settings.php_port_max, &job)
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
    cache: State<'_, ConfigCache>,
) -> Result<Vec<PhpInstance>, String> {
    let config = cache.read()?;
    let php_service = config.services.get("php")
        .ok_or("PHP service not configured")?;

    let versions = config::scan_versions(&php_service.versions_dir).unwrap_or_default();
    let versions_dir = php_service.versions_dir.replace('/', "\\");

    Ok(manager.get_php_instances(&versions, &versions_dir))
}

// ─── MariaDB Commands ─────────────────────────────────────────────

/// Initialize MariaDB for a specific version (first-time setup)
#[tauri::command]
pub fn initialize_mariadb(version: String, password: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    if password.is_empty() {
        return Err("Password cannot be empty".to_string());
    }
    if version.is_empty() {
        return Err("Version is required".to_string());
    }
    let result = crate::mariadb::initialize(&version, &password)?;
    // Reload cache since mariadb::initialize() writes directly to disk
    cache.reload()?;
    Ok(result)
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

// ─── Vhost Management Commands ────────────────────────────────────

/// List all configured vhosts
#[tauri::command]
pub fn list_vhosts(cache: State<'_, ConfigCache>) -> Result<Vec<config::VhostEntry>, String> {
    let config = cache.read()?;
    Ok(config.vhosts.clone())
}

/// Create a new vhost
#[tauri::command]
pub fn create_vhost(
    domain: String,
    root: String,
    php_version: Option<String>,
    php_port: Option<u16>,
    ssl: bool,
    cache: State<'_, ConfigCache>,
    manager: State<'_, ServiceManager>,
) -> Result<String, String> {
    let config = cache.read()?;

    // Check if domain already exists
    if config.vhosts.iter().any(|v| v.domain == domain) {
        return Err(format!("Vhost '{}' already exists", domain));
    }

    let entry = config::VhostEntry {
        domain: domain.clone(),
        root: root.replace('\\', "/"),
        php_version,
        php_port,
        ssl,
        enabled: true,
    };

    // Ensure nginx.conf has include directive
    crate::vhost::ensure_nginx_include(&config)?;

    // Create vhost (generates conf, SSL cert, hosts entry)
    crate::vhost::create_vhost(&entry, &config)?;

    // Save to config
    cache.write(|cfg| {
        cfg.vhosts.push(entry);
    })?;

    // Reload nginx if it's running
    if manager.is_running("nginx") {
        let config = cache.read()?;
        let _ = crate::vhost::reload_nginx(&config);
    }

    Ok(format!("Vhost {} created", domain))
}

/// Delete a vhost
#[tauri::command]
pub fn delete_vhost(
    domain: String,
    cache: State<'_, ConfigCache>,
    manager: State<'_, ServiceManager>,
) -> Result<String, String> {
    let config = cache.read()?;

    // Check if domain exists
    if !config.vhosts.iter().any(|v| v.domain == domain) {
        return Err(format!("Vhost '{}' not found", domain));
    }

    // Delete vhost (removes conf, SSL cert, hosts entry)
    crate::vhost::delete_vhost(&domain, &config)?;

    // Remove from config
    cache.write(|cfg| {
        cfg.vhosts.retain(|v| v.domain != domain);
    })?;

    // Reload nginx if it's running
    if manager.is_running("nginx") {
        let config = cache.read()?;
        let _ = crate::vhost::reload_nginx(&config);
    }

    Ok(format!("Vhost {} deleted", domain))
}

/// Toggle a vhost enabled/disabled
#[tauri::command]
pub fn toggle_vhost(
    domain: String,
    enabled: bool,
    cache: State<'_, ConfigCache>,
    manager: State<'_, ServiceManager>,
) -> Result<String, String> {
    let config = cache.read()?;

    // Check if domain exists
    if !config.vhosts.iter().any(|v| v.domain == domain) {
        return Err(format!("Vhost '{}' not found", domain));
    }

    // Toggle on filesystem
    crate::vhost::toggle_vhost(&domain, enabled, &config)?;

    // Update config
    cache.write(|cfg| {
        if let Some(entry) = cfg.vhosts.iter_mut().find(|v| v.domain == domain) {
            entry.enabled = enabled;
        }
    })?;

    // Reload nginx if it's running
    if manager.is_running("nginx") {
        let config = cache.read()?;
        let _ = crate::vhost::reload_nginx(&config);
    }

    let status = if enabled { "enabled" } else { "disabled" };
    Ok(format!("Vhost {} {}", domain, status))
}

// ─── PHP Extensions Commands ──────────────────────────────────────

/// List all PHP extensions for a specific version
#[tauri::command]
pub fn list_php_extensions(
    version: String,
    cache: State<'_, ConfigCache>,
) -> Result<Vec<crate::phpext::PhpExtension>, String> {
    let config = cache.read()?;
    crate::phpext::list_extensions(&version, &config)
}

/// Toggle a PHP extension on/off
#[tauri::command]
pub fn toggle_php_extension(
    version: String,
    ext_name: String,
    enabled: bool,
    cache: State<'_, ConfigCache>,
) -> Result<String, String> {
    let config = cache.read()?;
    crate::phpext::toggle_extension(&version, &ext_name, enabled, &config)
}

// ─── Database Import/Export Commands ──────────────────────────────

/// Export a database to SQL dump file
#[tauri::command]
pub fn db_export(database: String, output_path: String) -> Result<String, String> {
    crate::db::export_database(&database, &output_path)
}

/// Import a SQL file into a database
#[tauri::command]
pub fn db_import(database: String, sql_path: String) -> Result<String, String> {
    crate::db::import_database(&database, &sql_path)
}

// ─── SSL / CA Commands ────────────────────────────────────────────

/// Generate the local CA (if not already exists)
#[tauri::command]
pub fn generate_ca(cache: State<'_, ConfigCache>) -> Result<String, String> {
    let config = cache.read()?;
    crate::ssl::generate_ca(&config)
}

/// Install the local CA into Windows trusted root store
#[tauri::command]
pub fn install_ca(cache: State<'_, ConfigCache>) -> Result<String, String> {
    let config = cache.read()?;
    if !crate::ssl::ca_exists(&config) {
        crate::ssl::generate_ca(&config)?;
    }
    crate::ssl::install_ca_to_trust_store(&config)
}

/// Check if CA is installed in Windows trust store
#[tauri::command]
pub fn check_ca_installed(cache: State<'_, ConfigCache>) -> Result<bool, String> {
    let config = cache.read()?;
    crate::ssl::is_ca_installed(&config)
}

// ─── Log Viewer Commands ──────────────────────────────────────────

/// Get available log files for a service
#[tauri::command]
pub fn get_log_files(
    service_id: String,
    cache: State<'_, ConfigCache>,
) -> Result<Vec<crate::logs::LogFile>, String> {
    let config = cache.read()?;
    Ok(crate::logs::get_service_log_paths(&service_id, &config))
}

/// Read last N lines from a log file
#[tauri::command]
pub fn read_log(file_path: String, lines: Option<usize>) -> Result<Vec<String>, String> {
    let num_lines = lines.unwrap_or(200);
    crate::logs::read_log_tail(&file_path, num_lines)
}

// ─── Update Checker Commands ──────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub service_id: String,
    pub service_name: String,
    pub available: Vec<String>,
}

/// Check for new versions available to download
#[tauri::command]
pub fn check_updates(cache: State<'_, ConfigCache>) -> Result<Vec<UpdateInfo>, String> {
    let config = cache.read()?;
    let mut updates = Vec::new();

    for (id, service) in &config.services {
        let installed = config::scan_versions(&service.versions_dir).unwrap_or_default();
        let registry_versions = config.download_registry.get(id).cloned().unwrap_or_default();

        let not_installed: Vec<String> = registry_versions.iter()
            .filter(|entry| !installed.contains(&entry.version))
            .map(|entry| entry.label.clone())
            .collect();

        if !not_installed.is_empty() {
            updates.push(UpdateInfo {
                service_id: id.clone(),
                service_name: service.name.clone(),
                available: not_installed,
            });
        }
    }

    Ok(updates)
}

// ─── Backup/Restore Commands ──────────────────────────────────────

/// Backup config + vhosts to a zip file
#[tauri::command]
pub fn backup_config(output_path: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    let config = cache.read()?;
    let base = config.base_path.replace('/', "\\");

    // Collect files to backup
    let config_dir = format!("{}\\config", base);

    // Use PowerShell Compress-Archive
    let ps_command = format!(
        "Compress-Archive -Path '{}\\*' -DestinationPath '{}' -Force",
        config_dir, output_path
    );

    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps_command])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Backup failed: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Backup failed: {}", stderr));
    }

    Ok(format!("Backup saved to {}", output_path))
}

/// Restore config from a zip file
#[tauri::command]
pub fn restore_config(zip_path: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    let config = cache.read()?;
    let base = config.base_path.replace('/', "\\");
    let config_dir = format!("{}\\config", base);

    if !std::path::Path::new(&zip_path).exists() {
        return Err("Backup file not found".to_string());
    }

    // Extract to config dir
    let ps_command = format!(
        "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
        zip_path, config_dir
    );

    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps_command])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Restore failed: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Restore failed: {}", stderr));
    }

    // Reload config from disk
    cache.reload()?;

    Ok("Config restored successfully. Restart services for changes to take effect.".to_string())
}

// ─── Custom Download URLs Commands ────────────────────────────────

/// Add a custom download entry to the registry
#[tauri::command]
pub fn add_download_entry(
    service_id: String,
    version: String,
    url: String,
    label: String,
    cache: State<'_, ConfigCache>,
) -> Result<String, String> {
    if version.is_empty() || url.is_empty() || label.is_empty() {
        return Err("Version, URL, and label are required".to_string());
    }

    cache.write(|cfg| {
        let entries = cfg.download_registry.entry(service_id.clone()).or_insert_with(Vec::new);
        // Don't add duplicates
        if !entries.iter().any(|e| e.version == version) {
            entries.push(config::DownloadEntry {
                version,
                url,
                label,
            });
        }
    })?;

    Ok("Download entry added".to_string())
}

/// Remove a custom download entry from the registry
#[tauri::command]
pub fn remove_download_entry(
    service_id: String,
    version: String,
    cache: State<'_, ConfigCache>,
) -> Result<String, String> {
    cache.write(|cfg| {
        if let Some(entries) = cfg.download_registry.get_mut(&service_id) {
            entries.retain(|e| e.version != version);
        }
    })?;

    Ok("Download entry removed".to_string())
}

// ─── Internal Helpers ─────────────────────────────────────────────

/// Unblock .ps1/.cmd/.bat/.exe scripts in all existing service version directories.
/// Removes Zone.Identifier ADS (mark-of-the-web) that causes PowerShell to block
/// scripts under RemoteSigned execution policy. Called during setup_workspace to fix
/// versions that were downloaded/extracted before this unblock logic was added.
fn unblock_existing_versions(config: &PortkitConfig) {
    #[cfg(windows)]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    for service in config.services.values() {
        let versions_dir = service.versions_dir.replace('/', "\\");
        let path = std::path::Path::new(&versions_dir);
        if !path.exists() {
            continue;
        }

        // Unblock all script files recursively in the versions directory
        let mut cmd = std::process::Command::new("powershell");
        cmd.args([
            "-NoProfile", "-WindowStyle", "Hidden",
            "-ExecutionPolicy", "Bypass",
            "-Command",
            &format!(
                "Get-ChildItem -Path '{}' -Recurse -Include *.ps1,*.cmd,*.bat,*.exe -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue",
                versions_dir
            ),
        ]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output();
    }

    // Also unblock scripts in the bin directory (junctions point here)
    let bin_path = config.bin_path.replace('/', "\\");
    let bin_dir = std::path::Path::new(&bin_path);
    if bin_dir.exists() {
        let mut cmd = std::process::Command::new("powershell");
        cmd.args([
            "-NoProfile", "-WindowStyle", "Hidden",
            "-ExecutionPolicy", "Bypass",
            "-Command",
            &format!(
                "Get-ChildItem -Path '{}' -Recurse -Include *.ps1,*.cmd,*.bat,*.exe -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue",
                bin_path
            ),
        ]);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.output();
    }
}
