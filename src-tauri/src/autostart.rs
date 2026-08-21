//! Windows startup registry management.
//!
//! Writes directly to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` via
//! `winreg` so we don't have to shell out to PowerShell (which is slow, requires
//! a permissive execution policy, and would flash a console window without
//! extra flags).

use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Portkit";

/// Add Portkit to Windows startup.
pub fn enable_autostart(exe_path: &str) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run_key, _) = hkcu
        .create_subkey(RUN_KEY)
        .map_err(|e| format!("Failed to open Run key: {}", e))?;

    // Quote the path in case it contains spaces so Windows launches it correctly.
    let quoted = format!("\"{}\"", exe_path);
    run_key
        .set_value(VALUE_NAME, &quoted)
        .map_err(|e| format!("Failed to enable autostart: {}", e))
}

/// Remove Portkit from Windows startup.
pub fn disable_autostart() -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
        Ok(k) => k,
        Err(_) => return Ok(()), // Key doesn't exist, nothing to remove.
    };

    match run_key.delete_value(VALUE_NAME) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("Failed to disable autostart: {}", e)),
    }
}

/// Check if autostart is enabled.
#[allow(dead_code)]
pub fn is_autostart_enabled() -> Result<bool, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let run_key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_READ) {
        Ok(k) => k,
        Err(_) => return Ok(false),
    };

    match run_key.get_value::<String, _>(VALUE_NAME) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("Failed to check autostart status: {}", e)),
    }
}
