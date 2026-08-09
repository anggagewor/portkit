use std::path::Path;
use std::process::Command;

use crate::config::PortkitConfig;
use crate::crypto;

/// Initialize MariaDB: run mysql_install_db, start server, set root password, store encrypted.
pub fn initialize(password: &str) -> Result<String, String> {
    let mut config = PortkitConfig::load()?;

    let service = config.services.get("mariadb")
        .ok_or("MariaDB service not configured")?;

    let bin_link = service.bin_link.replace('/', "\\");
    let data_dir = format!("{}\\data\\mariadb", config.base_path.replace('/', "\\"));

    // Check if mariadb binary exists
    let install_db_exe = Path::new(&bin_link).join("bin").join("mysql_install_db.exe");
    if !install_db_exe.exists() {
        // Try mariadb-install-db (some versions)
        let alt = Path::new(&bin_link).join("bin").join("mariadb-install-db.exe");
        if !alt.exists() {
            return Err(format!("mysql_install_db not found in {}", bin_link));
        }
    }

    // Determine which install_db binary to use
    let install_exe = if Path::new(&bin_link).join("bin").join("mysql_install_db.exe").exists() {
        Path::new(&bin_link).join("bin").join("mysql_install_db.exe")
    } else {
        Path::new(&bin_link).join("bin").join("mariadb-install-db.exe")
    };

    // Create data directory
    let data_path = Path::new(&data_dir);
    if !data_path.exists() {
        std::fs::create_dir_all(data_path)
            .map_err(|e| format!("Failed to create data directory: {}", e))?;
    }

    // Run mysql_install_db
    let output = Command::new(&install_exe)
        .arg(format!("--datadir={}", data_dir))
        .arg(format!("--password={}", password))
        .output()
        .map_err(|e| format!("Failed to run mysql_install_db: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        // mysql_install_db sometimes outputs to stdout
        let msg = if stderr.is_empty() { stdout } else { stderr };
        return Err(format!("mysql_install_db failed: {}", msg));
    }

    // Encrypt and store password
    let encrypted = crypto::encrypt(password)?;
    config.credentials.mariadb_root_password = encrypted;
    config.credentials.mariadb_initialized = true;
    config.save()?;

    Ok("MariaDB initialized successfully".to_string())
}

/// Get the decrypted MariaDB root password
pub fn get_password() -> Result<String, String> {
    let config = PortkitConfig::load()?;

    if !config.credentials.mariadb_initialized {
        return Err("MariaDB has not been initialized yet".to_string());
    }

    if config.credentials.mariadb_root_password.is_empty() {
        return Err("No password stored".to_string());
    }

    crypto::decrypt(&config.credentials.mariadb_root_password)
}

/// Check if MariaDB has been initialized
pub fn is_initialized() -> Result<bool, String> {
    let config = PortkitConfig::load()?;
    Ok(config.credentials.mariadb_initialized)
}
