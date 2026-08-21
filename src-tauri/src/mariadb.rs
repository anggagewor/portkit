use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::config::ConfigCache;
use crate::crypto;

/// Initialize MariaDB for a specific version: run mysql_install_db, set root password, store encrypted.
///
/// Writes go through the [`ConfigCache`] so there is a single writer path for
/// credentials and settings; callers no longer need to `reload()` after this.
pub fn initialize(version: &str, password: &str, cache: &ConfigCache) -> Result<String, String> {
    let config = cache.read()?;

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
        // Fresh init: run mysql_install_db.
        // The root password must not be passed as a CLI argument because Windows
        // exposes command lines to any process with PROCESS_QUERY_INFORMATION.
        // Instead we write a short-lived defaults file with the password and
        // pass it via --defaults-file.
        let install_exe = find_install_db(&version_bin)?;

        let defaults_file = write_temp_defaults(password)?;

        let result = Command::new(&install_exe)
            .arg(format!("--defaults-file={}", defaults_file.display()))
            .arg(format!("--datadir={}", data_dir))
            .creation_flags(0x08000000)
            .output();

        // Best-effort cleanup regardless of outcome.
        let _ = std::fs::remove_file(&defaults_file);

        let output = result.map_err(|e| format!("Failed to run mysql_install_db: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let msg = if stderr.is_empty() { stdout } else { stderr };
            return Err(format!("mysql_install_db failed: {}", msg));
        }
    }

    // Encrypt and persist through the cache so in-memory and on-disk stay in sync.
    let encrypted = crypto::encrypt(password)?;
    let version_owned = version.to_string();
    cache.write(|cfg| {
        cfg.credentials.mariadb_passwords.insert(version_owned.clone(), encrypted);
        cfg.credentials.mariadb_initialized.insert(version_owned, true);
    })?;

    Ok(format!("MariaDB {} initialized successfully", version))
}

/// Get the decrypted MariaDB root password for a specific version
pub fn get_password(version: &str, cache: &ConfigCache) -> Result<String, String> {
    let config = cache.read()?;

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
pub fn is_initialized(version: &str, cache: &ConfigCache) -> Result<bool, String> {
    let config = cache.read()?;
    Ok(config.credentials.mariadb_initialized.get(version).copied().unwrap_or(false))
}

/// Write a temporary MariaDB defaults file with the given root password.
/// The file is created in the user's temp directory with a unique name and
/// should be deleted by the caller after use. Passing the password this way
/// avoids exposing it in the process command line.
fn write_temp_defaults(password: &str) -> Result<std::path::PathBuf, String> {
    use std::io::Write;

    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("portkit_mysql_{}.cnf", unique));

    let content = format!(
        "[mysql_install_db]\npassword={}\n\n[client]\npassword={}\n",
        password, password
    );

    let mut file = std::fs::File::create(&path)
        .map_err(|e| format!("Failed to create temp defaults file: {}", e))?;
    file.write_all(content.as_bytes())
        .map_err(|e| format!("Failed to write temp defaults file: {}", e))?;
    file.sync_all().ok();

    Ok(path)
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
