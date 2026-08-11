use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// Returns the config file path: ~/.config/portkit/settings.json
fn config_path() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    Path::new(&home).join(".config").join("portkit").join("settings.json")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceConfig {
    pub name: String,
    pub versions_dir: String,
    pub active_version: String,
    pub bin_link: String,
    pub executable: String,
    pub port: Option<u16>,
    pub autostart: bool,
    pub config_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub version: String,
    pub url: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub start_minimized: bool,
    pub start_with_windows: bool,
    pub auto_start_services: bool,
    /// Minimum port for PHP-CGI instances (default: 9000)
    #[serde(default = "default_php_port_min")]
    pub php_port_min: u16,
    /// Maximum port for PHP-CGI instances (default: 9099)
    #[serde(default = "default_php_port_max")]
    pub php_port_max: u16,
}

fn default_php_port_min() -> u16 { 9000 }
fn default_php_port_max() -> u16 { 9099 }

impl Default for Settings {
    fn default() -> Self {
        Self {
            start_minimized: false,
            start_with_windows: false,
            auto_start_services: false,
            php_port_min: 9000,
            php_port_max: 9099,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Credentials {
    /// Per-version encrypted MariaDB root passwords: { "mariadb-12.3.2-winx64": "encrypted..." }
    #[serde(default)]
    pub mariadb_passwords: HashMap<String, String>,
    /// Per-version initialization status: { "mariadb-12.3.2-winx64": true }
    #[serde(default)]
    pub mariadb_initialized: HashMap<String, bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VhostEntry {
    pub domain: String,
    pub root: String,
    #[serde(default)]
    pub php_version: Option<String>,
    #[serde(default)]
    pub php_port: Option<u16>,
    #[serde(default = "default_ssl")]
    pub ssl: bool,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_ssl() -> bool { true }
fn default_enabled() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortkitConfig {
    /// Base path where all services live. Empty string = not configured yet.
    pub base_path: String,
    pub bin_path: String,
    pub services: HashMap<String, ServiceConfig>,
    #[serde(default)]
    pub download_registry: HashMap<String, Vec<DownloadEntry>>,
    pub www_path: String,
    pub settings: Settings,
    #[serde(default)]
    pub credentials: Credentials,
    /// Virtual hosts managed by Portkit
    #[serde(default)]
    pub vhosts: Vec<VhostEntry>,
}

impl PortkitConfig {
    /// Check if the workspace has been configured (base_path is set)
    pub fn is_configured(&self) -> bool {
        !self.base_path.is_empty()
    }

    /// Create a default (unconfigured) config with download registry pre-populated
    pub fn default_config() -> Self {
        let mut download_registry: HashMap<String, Vec<DownloadEntry>> = HashMap::new();

        download_registry.insert("php".to_string(), vec![
            DownloadEntry { version: "php-8.5.9-nts-Win32-vs17-x64".to_string(), url: "https://windows.php.net/downloads/releases/php-8.5.9-nts-Win32-vs17-x64.zip".to_string(), label: "PHP 8.5.9 (NTS, VS17, x64)".to_string() },
            DownloadEntry { version: "php-8.4.24-nts-Win32-vs17-x64".to_string(), url: "https://windows.php.net/downloads/releases/php-8.4.24-nts-Win32-vs17-x64.zip".to_string(), label: "PHP 8.4.24 (NTS, VS17, x64)".to_string() },
            DownloadEntry { version: "php-8.3.33-nts-Win32-vs16-x64".to_string(), url: "https://windows.php.net/downloads/releases/php-8.3.33-nts-Win32-vs16-x64.zip".to_string(), label: "PHP 8.3.33 (NTS, VS16, x64)".to_string() },
            DownloadEntry { version: "php-8.2.33-nts-Win32-vs16-x64".to_string(), url: "https://windows.php.net/downloads/releases/php-8.2.33-nts-Win32-vs16-x64.zip".to_string(), label: "PHP 8.2.33 (NTS, VS16, x64)".to_string() },
        ]);

        download_registry.insert("nginx".to_string(), vec![
            DownloadEntry { version: "nginx-1.30.4".to_string(), url: "https://nginx.org/download/nginx-1.30.4.zip".to_string(), label: "Nginx 1.30.4 (Mainline)".to_string() },
            DownloadEntry { version: "nginx-1.28.4".to_string(), url: "https://nginx.org/download/nginx-1.28.4.zip".to_string(), label: "Nginx 1.28.4 (Stable)".to_string() },
        ]);

        download_registry.insert("mariadb".to_string(), vec![
            DownloadEntry { version: "mariadb-12.3.2-winx64".to_string(), url: "https://archive.mariadb.org/mariadb-12.3.2/winx64-packages/mariadb-12.3.2-winx64.zip".to_string(), label: "MariaDB 12.3.2 (x64)".to_string() },
            DownloadEntry { version: "mariadb-11.4.6-winx64".to_string(), url: "https://archive.mariadb.org/mariadb-11.4.6/winx64-packages/mariadb-11.4.6-winx64.zip".to_string(), label: "MariaDB 11.4.6 LTS (x64)".to_string() },
        ]);

        download_registry.insert("node".to_string(), vec![
            DownloadEntry { version: "node-v26.7.0-win-x64".to_string(), url: "https://nodejs.org/dist/v26.7.0/node-v26.7.0-win-x64.zip".to_string(), label: "Node.js 26.7.0 (Current)".to_string() },
            DownloadEntry { version: "node-v24.19.0-win-x64".to_string(), url: "https://nodejs.org/dist/v24.19.0/node-v24.19.0-win-x64.zip".to_string(), label: "Node.js 24.19.0 (LTS)".to_string() },
            DownloadEntry { version: "node-v22.23.2-win-x64".to_string(), url: "https://nodejs.org/dist/v22.23.2/node-v22.23.2-win-x64.zip".to_string(), label: "Node.js 22.23.2 (LTS)".to_string() },
        ]);

        Self {
            base_path: String::new(),
            bin_path: String::new(),
            services: HashMap::new(),
            download_registry,
            www_path: String::new(),
            settings: Settings::default(),
            credentials: Credentials::default(),
            vhosts: Vec::new(),
        }
    }

    /// Build a configured config from a base_path.
    /// If the workspace already exists (e.g., re-setup), detect existing junctions,
    /// preserve credentials, and preserve vhosts.
    pub fn from_base_path(base_path: &str) -> Self {
        let base = base_path.replace('\\', "/");
        let bin_path = format!("{}/bin", base);
        let www_path = format!("{}/www", base);

        // Try to load existing config to preserve credentials, vhosts, settings
        let existing = Self::load().ok();

        let mut services: HashMap<String, ServiceConfig> = HashMap::new();

        services.insert("nginx".to_string(), ServiceConfig {
            name: "Nginx".to_string(),
            versions_dir: format!("{}/nginx", base),
            active_version: detect_active_version(&format!("{}/bin/nginx", base), &format!("{}/nginx", base)),
            bin_link: format!("{}/bin/nginx", base),
            executable: "nginx.exe".to_string(),
            port: Some(80),
            autostart: false,
            config_file: Some(format!("{}/bin/nginx/conf/nginx.conf", base)),
        });

        services.insert("mariadb".to_string(), ServiceConfig {
            name: "MariaDB".to_string(),
            versions_dir: format!("{}/mariadb", base),
            active_version: detect_active_version(&format!("{}/bin/mariadb", base), &format!("{}/mariadb", base)),
            bin_link: format!("{}/bin/mariadb", base),
            executable: "bin/mariadbd.exe".to_string(),
            port: Some(3306),
            autostart: false,
            config_file: Some(format!("{}/config/my.ini", base)),
        });

        services.insert("php".to_string(), ServiceConfig {
            name: "PHP".to_string(),
            versions_dir: format!("{}/php", base),
            active_version: detect_active_version(&format!("{}/bin/php", base), &format!("{}/php", base)),
            bin_link: format!("{}/bin/php", base),
            executable: "php-cgi.exe".to_string(),
            port: Some(9000),
            autostart: false,
            config_file: Some(format!("{}/bin/php/php.ini", base)),
        });

        services.insert("node".to_string(), ServiceConfig {
            name: "Node.js".to_string(),
            versions_dir: format!("{}/nodejs", base),
            active_version: detect_active_version(&format!("{}/bin/node", base), &format!("{}/nodejs", base)),
            bin_link: format!("{}/bin/node", base),
            executable: "node.exe".to_string(),
            port: None,
            autostart: false,
            config_file: None,
        });

        let default = Self::default_config();

        // Preserve existing credentials, vhosts, and settings if same base_path
        // Use case-insensitive comparison for Windows path compatibility
        let (credentials, vhosts, settings) = match existing {
            Some(ref old) if old.base_path.eq_ignore_ascii_case(&base) => (
                old.credentials.clone(),
                old.vhosts.clone(),
                old.settings.clone(),
            ),
            _ => (Credentials::default(), Vec::new(), Settings::default()),
        };

        // Also try to recover vhosts from filesystem if config was lost
        let vhosts = if vhosts.is_empty() {
            recover_vhosts_from_filesystem(&base)
        } else {
            vhosts
        };

        Self {
            base_path: base.clone(),
            bin_path,
            services,
            download_registry: default.download_registry,
            www_path,
            settings,
            credentials,
            vhosts,
        }
    }

    /// Load config from ~/.config/portkit/settings.json. Creates default if not exists.
    pub fn load() -> Result<Self, String> {
        let path = config_path();

        if !path.exists() {
            let config = Self::default_config();
            config.save()?;
            return Ok(config);
        }

        let content = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read config at '{}': {}", path.display(), e))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse config: {}", e))
    }

    /// Save config to ~/.config/portkit/settings.json
    pub fn save(&self) -> Result<(), String> {
        let path = config_path();

        // Ensure parent directory exists
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create config directory: {}", e))?;
        }

        let content = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {}", e))?;
        fs::write(&path, content)
            .map_err(|e| format!("Failed to write config: {}", e))
    }

    /// Backup current config and reset to default
    pub fn reset() -> Result<String, String> {
        let path = config_path();

        if path.exists() {
            // Create backup with timestamp
            let timestamp = chrono_timestamp();
            let backup_name = format!("settings.backup.{}.json", timestamp);
            let backup_path = path.parent().unwrap().join(backup_name);
            fs::copy(&path, &backup_path)
                .map_err(|e| format!("Failed to backup config: {}", e))?;
        }

        let config = Self::default_config();
        config.save()?;

        Ok("Config reset to default. Backup saved.".to_string())
    }
}

/// Detect the active version for a service by reading the junction target.
/// If the junction at bin_link points to a subdirectory of versions_dir,
/// extract the version name from it. Returns empty string if no junction or broken.
fn detect_active_version(bin_link: &str, versions_dir: &str) -> String {
    let bin_link_win = bin_link.replace('/', "\\");
    let link_path = Path::new(&bin_link_win);

    // Read the junction/symlink target
    match fs::read_link(link_path) {
        Ok(target) => {
            // Junction target should be something like D:\servers\nginx\nginx-1.28.4
            // We want just "nginx-1.28.4"
            let target_str = target.to_string_lossy().to_string();
            let versions_normalized = versions_dir.replace('/', "\\");

            // If target starts with versions_dir, extract the remainder
            let target_lower = target_str.to_lowercase();
            let versions_lower = versions_normalized.to_lowercase();

            if target_lower.starts_with(&versions_lower) {
                let remainder = &target_str[versions_normalized.len()..];
                let version = remainder.trim_start_matches('\\').trim_start_matches('/');
                if !version.is_empty() {
                    return version.to_string();
                }
            }

            // Fallback: just use the last path component
            if let Some(name) = target.file_name() {
                return name.to_string_lossy().to_string();
            }

            String::new()
        }
        Err(_) => String::new(),
    }
}

/// Recover vhost entries from existing .conf files on the filesystem.
/// Parses domain name from filenames like "granary.test.conf".
fn recover_vhosts_from_filesystem(base_path: &str) -> Vec<VhostEntry> {
    let vhosts_dir = Path::new(&base_path.replace('/', "\\")).join("config").join("vhosts");
    let mut vhosts = Vec::new();

    if !vhosts_dir.exists() {
        return vhosts;
    }

    let entries = match fs::read_dir(&vhosts_dir) {
        Ok(e) => e,
        Err(_) => return vhosts,
    };

    for entry in entries.flatten() {
        let filename = entry.file_name().to_string_lossy().to_string();

        let (domain, enabled) = if filename.ends_with(".conf") {
            (filename.strip_suffix(".conf").unwrap().to_string(), true)
        } else if filename.ends_with(".conf.disabled") {
            (filename.strip_suffix(".conf.disabled").unwrap().to_string(), false)
        } else {
            continue;
        };

        // Try to parse root from the conf file content
        let root = if let Ok(content) = fs::read_to_string(entry.path()) {
            content.lines()
                .find(|line| line.trim().starts_with("root "))
                .map(|line| {
                    line.trim()
                        .strip_prefix("root ")
                        .unwrap_or("")
                        .trim_end_matches(';')
                        .trim()
                        .to_string()
                })
                .unwrap_or_default()
        } else {
            String::new()
        };

        // Check if SSL is configured
        let ssl = if let Ok(content) = fs::read_to_string(entry.path()) {
            content.contains("listen 443 ssl")
        } else {
            false
        };

        // Try to detect PHP version/port
        let (php_version, php_port) = if let Ok(content) = fs::read_to_string(entry.path()) {
            let version = content.lines()
                .find(|line| line.contains("# PHP-CGI:"))
                .map(|line| {
                    line.trim()
                        .strip_prefix("# PHP-CGI: ")
                        .unwrap_or("")
                        .split(" on port ")
                        .next()
                        .unwrap_or("")
                        .to_string()
                });
            let port = content.lines()
                .find(|line| line.contains("fastcgi_pass"))
                .and_then(|line| {
                    line.trim()
                        .strip_prefix("fastcgi_pass 127.0.0.1:")
                        .map(|s| s.trim_end_matches(';').trim().parse::<u16>().ok())
                })
                .flatten();
            (version, port)
        } else {
            (None, None)
        };

        vhosts.push(VhostEntry {
            domain,
            root,
            php_version,
            php_port,
            ssl,
            enabled,
        });
    }

    vhosts
}

/// Simple timestamp string for backup filenames
fn chrono_timestamp() -> String {
    use std::time::SystemTime;
    let duration = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}", duration.as_secs())
}

/// Scaffold the workspace folder structure at base_path
pub fn scaffold_workspace(base_path: &str) -> Result<(), String> {
    let base = Path::new(base_path);

    let dirs = ["bin", "config", "config/vhosts", "config/ssl", "php", "nginx", "mariadb", "nodejs", "www", "data", "data/mariadb"];

    for dir in &dirs {
        let dir_path = base.join(dir);
        if !dir_path.exists() {
            fs::create_dir_all(&dir_path)
                .map_err(|e| format!("Failed to create '{}': {}", dir_path.display(), e))?;
        }
    }

    // Generate default my.ini for MariaDB
    let my_ini_path = base.join("config").join("my.ini");
    if !my_ini_path.exists() {
        let base_fwd = base_path.replace('\\', "/");
        let my_ini_content = format!(
r#"[mysqld]
datadir={base}/data/mariadb
port=3306
bind-address=127.0.0.1
skip-networking=0
character-set-server=utf8mb4
collation-server=utf8mb4_unicode_ci

[client]
port=3306
"#, base = base_fwd);

        fs::write(&my_ini_path, my_ini_content)
            .map_err(|e| format!("Failed to write my.ini: {}", e))?;
    }

    Ok(())
}

/// Scan a versions directory and return available version folder names.
/// Skips symlinks/junctions to avoid counting bin links as versions.
pub fn scan_versions(versions_dir: &str) -> Result<Vec<String>, String> {
    let path = Path::new(versions_dir);
    if !path.exists() {
        return Ok(Vec::new());
    }

    let mut versions: Vec<String> = Vec::new();
    let entries = fs::read_dir(path)
        .map_err(|e| format!("Failed to read directory: {}", e))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("Failed to read entry: {}", e))?;
        let entry_path = entry.path();

        // Use symlink_metadata to detect junctions/symlinks without following them.
        // On Windows, junctions have file_type().is_symlink() == true via symlink_metadata.
        let meta = match fs::symlink_metadata(&entry_path) {
            Ok(m) => m,
            Err(_) => continue,
        };

        // Skip symlinks and junctions — only count real directories as versions
        if meta.file_type().is_symlink() {
            continue;
        }

        if meta.is_dir() {
            if let Some(name) = entry.file_name().to_str() {
                // Also skip temp extraction directories
                if name.starts_with("_extract_temp_") {
                    continue;
                }
                versions.push(name.to_string());
            }
        }
    }

    versions.sort();
    Ok(versions)
}

/// Thread-safe config cache. Avoids reading from disk on every command invocation.
/// Wraps PortkitConfig in an RwLock so multiple readers can access simultaneously,
/// and writers get exclusive access to update + persist.
pub struct ConfigCache {
    inner: RwLock<PortkitConfig>,
}

impl ConfigCache {
    /// Create a new ConfigCache, loading the initial config from disk.
    pub fn new() -> Result<Self, String> {
        let config = PortkitConfig::load()?;
        Ok(Self {
            inner: RwLock::new(config),
        })
    }

    /// Get a read-only clone of the current config (no disk I/O).
    pub fn read(&self) -> Result<PortkitConfig, String> {
        let guard = self.inner.read().map_err(|e| format!("Config lock poisoned: {}", e))?;
        Ok(guard.clone())
    }

    /// Update the config using a closure, then persist to disk.
    /// The closure receives a mutable reference to the config.
    pub fn write<F>(&self, updater: F) -> Result<(), String>
    where
        F: FnOnce(&mut PortkitConfig),
    {
        let mut guard = self.inner.write().map_err(|e| format!("Config lock poisoned: {}", e))?;
        updater(&mut guard);
        guard.save()
    }

    /// Replace the entire config (e.g., after setup_workspace or reset).
    pub fn replace(&self, new_config: PortkitConfig) -> Result<(), String> {
        let mut guard = self.inner.write().map_err(|e| format!("Config lock poisoned: {}", e))?;
        new_config.save()?;
        *guard = new_config;
        Ok(())
    }

    /// Force reload from disk (useful after external changes).
    pub fn reload(&self) -> Result<(), String> {
        let fresh = PortkitConfig::load()?;
        let mut guard = self.inner.write().map_err(|e| format!("Config lock poisoned: {}", e))?;
        *guard = fresh;
        Ok(())
    }
}
