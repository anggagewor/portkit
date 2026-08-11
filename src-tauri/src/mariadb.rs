use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::config::PortkitConfig;
use crate::crypto;

/// Initialize MariaDB for a specific version: run mysql_install_db, set root password, store encrypted.
pub fn initialize(version: &str, password: &str) -> Result<String, String> {
    let mut config = PortkitConfig::load()?;

    let service = config.services.get("mariadb")
        .ok_or("MariaDB service not configured")?;

    let versions_dir = service.versions_dir.replace('/', "\\");
    let version_bin = Path::new(&versions_dir).join(version);

    if !version_bin.exists() {
        return Err(format!("MariaDB version directory not found: {}", version_bin.display()));
    }

    // Per-version data directory
    let data_dir = format!("{}\\data\\mariadb\\{}", config.base_path.replace('/', "\\"), version);
    let data_path = Path::new(&data_dir);

    if !data_path.exists() {
        std::fs::create_dir_all(data_path)
            .map_err(|e| format!("Failed to create data directory: {}", e))?;
    }

    // Check if data directory already has MariaDB data (ibdata1 = system tablespace)
    let already_has_data = data_path.join("ibdata1").exists();

    if already_has_data {
        // Data directory exists from a previous session — skip mysql_install_db,
        // just re-register credentials so the service can start.
        log::info!("MariaDB {} data directory already exists, re-registering credentials", version);
    } else {
        // Fresh init: run mysql_install_db
        let install_exe = find_install_db(&version_bin)?;

        let output = Command::new(&install_exe)
            .arg(format!("--datadir={}", data_dir))
            .arg(format!("--password={}", password))
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| format!("Failed to run mysql_install_db: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let msg = if stderr.is_empty() { stdout } else { stderr };
            return Err(format!("mysql_install_db failed: {}", msg));
        }
    }

    // Encrypt and store password for this version
    let encrypted = crypto::encrypt(password)?;
    config.credentials.mariadb_passwords.insert(version.to_string(), encrypted);
    config.credentials.mariadb_initialized.insert(version.to_string(), true);
    config.save()?;

    Ok(format!("MariaDB {} initialized successfully", version))
}

/// Get the decrypted MariaDB root password for a specific version
pub fn get_password(version: &str) -> Result<String, String> {
    let config = PortkitConfig::load()?;

    let is_init = config.credentials.mariadb_initialized.get(version).copied().unwrap_or(false);
    if !is_init {
        return Err(format!("MariaDB {} has not been initialized yet", version));
    }

    let encrypted = config.credentials.mariadb_passwords.get(version)
        .ok_or_else(|| format!("No password stored for MariaDB {}", version))?;

    if encrypted.is_empty() {
        return Err(format!("Empty password for MariaDB {}", version));
    }

    crypto::decrypt(encrypted)
}

/// Check if a specific MariaDB version has been initialized
pub fn is_initialized(version: &str) -> Result<bool, String> {
    let config = PortkitConfig::load()?;
    Ok(config.credentials.mariadb_initialized.get(version).copied().unwrap_or(false))
}

/// Find the mysql_install_db executable in a MariaDB version directory
fn find_install_db(version_dir: &Path) -> Result<std::path::PathBuf, String> {
    let candidates = [
        version_dir.join("bin").join("mysql_install_db.exe"),
        version_dir.join("bin").join("mariadb-install-db.exe"),
    ];

    for candidate in &candidates {
        if candidate.exists() {
            return Ok(candidate.clone());
        }
    }

    Err(format!("mysql_install_db not found in {}", version_dir.join("bin").display()))
}
