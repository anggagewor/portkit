use serde::Serialize;
use std::fs;
use std::path::Path;

use crate::config::PortkitConfig;

#[derive(Debug, Clone, Serialize)]
pub struct PhpExtension {
    pub name: String,
    pub enabled: bool,
}

/// Get the php.ini path for a specific PHP version
pub fn get_php_ini_path(version: &str, config: &PortkitConfig) -> Result<String, String> {
    let php_service = config.services.get("php").ok_or("PHP not configured")?;
    let version_dir = Path::new(&php_service.versions_dir.replace('/', "\\")).join(version);
    let ini_path = version_dir.join("php.ini");

    // If php.ini doesn't exist, copy from php.ini-development
    if !ini_path.exists() {
        let dev_ini = version_dir.join("php.ini-development");
        if dev_ini.exists() {
            fs::copy(&dev_ini, &ini_path)
                .map_err(|e| format!("Failed to create php.ini: {}", e))?;
        } else {
            return Err("No php.ini or php.ini-development found".to_string());
        }
    }

    Ok(ini_path.to_string_lossy().to_string())
}

/// List all extensions from php.ini (lines starting with ;extension= or extension=)
pub fn list_extensions(version: &str, config: &PortkitConfig) -> Result<Vec<PhpExtension>, String> {
    let ini_path = get_php_ini_path(version, config)?;
    let content =
        fs::read_to_string(&ini_path).map_err(|e| format!("Failed to read php.ini: {}", e))?;

    let mut extensions = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("extension=") {
            let name = trimmed
                .strip_prefix("extension=")
                .unwrap()
                .trim()
                .to_string();
            extensions.push(PhpExtension { name, enabled: true });
        } else if trimmed.starts_with(";extension=") {
            let name = trimmed
                .strip_prefix(";extension=")
                .unwrap()
                .trim()
                .to_string();
            extensions.push(PhpExtension {
                name,
                enabled: false,
            });
        }
    }

    extensions.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(extensions)
}

/// Toggle an extension on/off in php.ini
pub fn toggle_extension(
    version: &str,
    ext_name: &str,
    enabled: bool,
    config: &PortkitConfig,
) -> Result<String, String> {
    let ini_path = get_php_ini_path(version, config)?;
    let content =
        fs::read_to_string(&ini_path).map_err(|e| format!("Failed to read php.ini: {}", e))?;

    // Detect original line ending style (CRLF vs LF)
    let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };

    let new_content: String = content
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if enabled {
                // Enable: remove leading semicolon
                if trimmed == format!(";extension={}", ext_name) {
                    return format!("extension={}", ext_name);
                }
            } else {
                // Disable: add leading semicolon
                if trimmed == format!("extension={}", ext_name) {
                    return format!(";extension={}", ext_name);
                }
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join(line_ending);

    fs::write(&ini_path, new_content).map_err(|e| format!("Failed to write php.ini: {}", e))?;

    let status = if enabled { "enabled" } else { "disabled" };
    Ok(format!("Extension {} {}", ext_name, status))
}
