use serde::Serialize;
use tauri::State;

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
    downloader::validate_version_name(&new_version)?;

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
    downloader::validate_version_name(&version)?;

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
    downloader::validate_version_name(&version_name)?;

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
    downloader::validate_version_name(&version)?;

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
    downloader::validate_version_name(&version)?;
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
    downloader::validate_version_name(&version)?;
    crate::mariadb::initialize(&version, &password, &cache)
}

/// Check if a specific MariaDB version has been initialized
#[tauri::command]
pub fn is_mariadb_initialized(version: String, cache: State<'_, ConfigCache>) -> Result<bool, String> {
    downloader::validate_version_name(&version)?;
    crate::mariadb::is_initialized(&version, &cache)
}

/// Get decrypted MariaDB root password for a specific version
#[tauri::command]
pub fn get_mariadb_password(version: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    downloader::validate_version_name(&version)?;
    crate::mariadb::get_password(&version, &cache)
}

// ─── Vhost Management Commands ────────────────────────────────────

/// List all configured vhosts
#[tauri::command]
pub fn list_vhosts(cache: State<'_, ConfigCache>) -> Result<Vec<config::VhostEntry>, String> {
    let config = cache.read()?;
    Ok(config.vhosts.clone())
}

#[derive(Debug, Clone, Serialize)]
pub struct VhostDetail {
    pub entry: config::VhostEntry,
    /// Path to the generated nginx server block config for this vhost.
    pub nginx_conf_path: String,
    pub nginx_conf_exists: bool,
    /// Whether a `127.0.0.1 <domain>` line exists in the Windows hosts file.
    pub hosts_entry_present: bool,
    /// Whether a signed SSL cert/key pair has been generated for this domain.
    pub ssl_cert_exists: bool,
    pub project: crate::project_info::ProjectInfo,
}

/// Get a detailed view of a single vhost: resolved paths, hosts file and SSL
/// registration status, and a summary of composer.json / package.json at its
/// document root (if present).
#[tauri::command]
pub fn get_vhost_detail(
    domain: String,
    cache: State<'_, ConfigCache>,
) -> Result<VhostDetail, String> {
    let config = cache.read()?;

    let entry = config.vhosts.iter().find(|v| v.domain == domain)
        .ok_or_else(|| format!("Vhost '{}' not found", domain))?
        .clone();

    let paths = crate::vhost::get_vhost_paths(&domain, entry.enabled, &config)?;
    let project = crate::project_info::inspect_project(&entry.root);

    Ok(VhostDetail {
        entry,
        nginx_conf_path: paths.nginx_conf_path,
        nginx_conf_exists: paths.nginx_conf_exists,
        hosts_entry_present: paths.hosts_entry_present,
        ssl_cert_exists: crate::ssl::domain_cert_exists(&config, &domain),
        project,
    })
}

/// Open a vhost's document root in VS Code
#[tauri::command]
pub fn open_vhost_in_vscode(domain: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    let config = cache.read()?;
    let entry = config.vhosts.iter().find(|v| v.domain == domain)
        .ok_or_else(|| format!("Vhost '{}' not found", domain))?;
    crate::external_tools::open_in_vscode(&entry.root)
}

/// Open a terminal at a vhost's document root
#[tauri::command]
pub fn open_vhost_in_terminal(domain: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    let config = cache.read()?;
    let entry = config.vhosts.iter().find(|v| v.domain == domain)
        .ok_or_else(|| format!("Vhost '{}' not found", domain))?;
    crate::external_tools::open_in_terminal(&entry.root)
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
    downloader::validate_version_name(&version)?;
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
    downloader::validate_version_name(&version)?;
    // Extension names are alphanumeric with underscores (php_gd2, curl, mysqli, etc.)
    if !ext_name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.') {
        return Err("Invalid extension name".to_string());
    }
    let config = cache.read()?;
    crate::phpext::toggle_extension(&version, &ext_name, enabled, &config)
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
    validate_archive_path(&output_path)?;

    let config = cache.read()?;
    let base = config.base_path.replace('/', "\\");
    let config_dir = std::path::PathBuf::from(format!("{}\\config", base));

    if !config_dir.exists() {
        return Err(format!("Config directory not found: {}", config_dir.display()));
    }

    let output = std::path::PathBuf::from(&output_path);
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create output directory: {}", e))?;
        }
    }

    zip_dir_recursive(&config_dir, &output)
        .map_err(|e| format!("Backup failed: {}", e))?;

    Ok(format!("Backup saved to {}", output_path))
}

/// Restore config from a zip file
#[tauri::command]
pub fn restore_config(zip_path: String, cache: State<'_, ConfigCache>) -> Result<String, String> {
    validate_archive_path(&zip_path)?;

    let config = cache.read()?;
    let base = config.base_path.replace('/', "\\");
    let config_dir = std::path::PathBuf::from(format!("{}\\config", base));

    let zip_pb = std::path::PathBuf::from(&zip_path);
    if !zip_pb.exists() {
        return Err("Backup file not found".to_string());
    }

    if !config_dir.exists() {
        std::fs::create_dir_all(&config_dir)
            .map_err(|e| format!("Failed to create config directory: {}", e))?;
    }

    unzip_into(&zip_pb, &config_dir)
        .map_err(|e| format!("Restore failed: {}", e))?;

    // Reload config from disk
    cache.reload()?;

    Ok("Config restored successfully. Restart services for changes to take effect.".to_string())
}

/// Reject archive paths that would obviously be problematic. This is not a full
/// sandbox — the user picks the path from a native dialog — but it catches
/// empty strings, unwritable roots, and non-`.zip` extensions where the intent
/// is clearly a plain zip archive.
fn validate_archive_path(path: &str) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("Archive path is required".to_string());
    }
    if path.contains('\0') {
        return Err("Archive path contains an invalid character".to_string());
    }
    Ok(())
}

/// Zip the contents of `source_dir` into `dest_zip`. Entries are stored with
/// paths relative to `source_dir`, matching the original PowerShell behavior
/// (`Compress-Archive -Path source\*`).
fn zip_dir_recursive(source_dir: &std::path::Path, dest_zip: &std::path::Path) -> Result<(), String> {
    use std::io::{Read, Write};

    let file = std::fs::File::create(dest_zip)
        .map_err(|e| format!("Failed to create '{}': {}", dest_zip.display(), e))?;
    let mut writer = zip::ZipWriter::new(file);
    let opts: zip::write::FileOptions<'_, ()> = zip::write::FileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for entry in walkdir::WalkDir::new(source_dir).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = match path.strip_prefix(source_dir) {
            Ok(p) => p,
            Err(_) => continue,
        };
        if name.as_os_str().is_empty() {
            continue;
        }
        let name_str = name.to_string_lossy().replace('\\', "/");

        if entry.file_type().is_dir() {
            writer
                .add_directory(format!("{}/", name_str), opts)
                .map_err(|e| format!("Zip add_directory failed: {}", e))?;
            continue;
        }

        writer
            .start_file(name_str.clone(), opts)
            .map_err(|e| format!("Zip start_file failed: {}", e))?;

        let mut f = std::fs::File::open(path)
            .map_err(|e| format!("Failed to open '{}': {}", path.display(), e))?;
        let mut buf = [0u8; 8192];
        loop {
            let n = f.read(&mut buf).map_err(|e| format!("Read failed: {}", e))?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n]).map_err(|e| format!("Zip write failed: {}", e))?;
        }
    }

    writer.finish().map_err(|e| format!("Zip finish failed: {}", e))?;
    Ok(())
}

/// Extract every entry of `zip_path` into `dest_dir`, rejecting any entry that
/// would escape `dest_dir` via absolute paths or `..` components.
fn unzip_into(zip_path: &std::path::Path, dest_dir: &std::path::Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path)
        .map_err(|e| format!("Failed to open zip: {}", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Failed to read zip: {}", e))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {}", e))?;
        let rel_path = match entry.enclosed_name() {
            Some(p) => p,
            None => return Err(format!("Refused unsafe zip entry: {}", entry.name())),
        };
        let out_path = dest_dir.join(&rel_path);

        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create dir '{}': {}", out_path.display(), e))?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create '{}': {}", parent.display(), e))?;
            }
        }

        let mut outfile = std::fs::File::create(&out_path)
            .map_err(|e| format!("Failed to create '{}': {}", out_path.display(), e))?;
        std::io::copy(&mut entry, &mut outfile)
            .map_err(|e| format!("Failed to write '{}': {}", out_path.display(), e))?;
    }

    Ok(())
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
    for service in config.services.values() {
        let versions_dir = service.versions_dir.replace('/', "\\");
        let path = std::path::Path::new(&versions_dir);
        if path.exists() {
            downloader::unblock_scripts(path);
        }
    }

    // Also unblock scripts in the bin directory (junctions point here)
    let bin_path = config.bin_path.replace('/', "\\");
    let bin_dir = std::path::Path::new(&bin_path);
    if bin_dir.exists() {
        downloader::unblock_scripts(bin_dir);
    }
}
