//! User PATH management via direct registry access.
//!
//! Writes to `HKEY_CURRENT_USER\Environment` and broadcasts `WM_SETTINGCHANGE`
//! so Explorer and newly spawned shells pick up the change immediately. No
//! PowerShell subprocess is spawned, so PATH updates are fast and can't fail
//! because of execution policy or a missing shell.

use std::ffi::c_void;

use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::{RegKey, RegValue};

use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
};

/// Registry types for environment string values.
/// `winreg::enums::REG_SZ` = 1, `REG_EXPAND_SZ` = 2.
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;

/// Get the bin path that should be added to PATH for a given service.
/// Some services need a subdirectory (e.g. mariadb needs bin\mariadb\bin for CLI tools).
pub fn get_path_entry(bin_link: &str, service_id: &str) -> String {
    let link = bin_link.replace('/', "\\");
    match service_id {
        "mariadb" => format!("{}\\bin", link),
        _ => link,
    }
}

/// Check if a path entry exists in the User PATH environment variable.
pub fn is_in_user_path(path_entry: &str) -> Result<bool, String> {
    let current = get_user_path()?;
    let entry_lower = path_entry.to_lowercase();

    Ok(current.split(';').any(|p| p.trim().to_lowercase() == entry_lower))
}

/// Add a path entry to the User PATH environment variable (persistent).
/// Writes directly to `HKCU\Environment\Path` — no admin required.
pub fn add_to_user_path(path_entry: &str) -> Result<String, String> {
    if is_in_user_path(path_entry)? {
        return Ok(format!("{} is already in PATH", path_entry));
    }

    let current = get_user_path()?;
    let new_path = if current.is_empty() {
        path_entry.to_string()
    } else {
        format!("{};{}", current, path_entry)
    };

    set_user_path(&new_path)?;
    broadcast_env_change();

    Ok(format!("Added {} to PATH", path_entry))
}

/// Remove a path entry from the User PATH environment variable (persistent).
pub fn remove_from_user_path(path_entry: &str) -> Result<String, String> {
    if !is_in_user_path(path_entry)? {
        return Ok(format!("{} is not in PATH", path_entry));
    }

    let current = get_user_path()?;
    let entry_lower = path_entry.to_lowercase();

    let new_path: String = current
        .split(';')
        .filter(|p| !p.trim().is_empty() && p.trim().to_lowercase() != entry_lower)
        .collect::<Vec<_>>()
        .join(";");

    set_user_path(&new_path)?;
    broadcast_env_change();

    Ok(format!("Removed {} from PATH", path_entry))
}

/// Read the current User PATH from HKCU\Environment. Returns an empty string
/// if the key or value doesn't exist yet (fresh user profile).
fn get_user_path() -> Result<String, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = match hkcu.open_subkey_with_flags("Environment", KEY_READ) {
        Ok(k) => k,
        Err(_) => return Ok(String::new()),
    };

    // Path may be stored as REG_SZ or REG_EXPAND_SZ. We want the raw string
    // without variable expansion, so we read the underlying value bytes.
    match env.get_raw_value("Path") {
        Ok(raw) => Ok(reg_value_to_string(&raw)),
        Err(_) => Ok(String::new()),
    }
}

/// Write a new value to HKCU\Environment\Path. Preserves the existing REG type
/// (REG_EXPAND_SZ vs REG_SZ) so `%SystemRoot%` and friends stay expandable.
fn set_user_path(new_path: &str) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu
        .open_subkey_with_flags("Environment", KEY_SET_VALUE | KEY_READ)
        .map_err(|e| format!("Failed to open HKCU\\Environment: {}", e))?;

    let existing_type = env
        .get_raw_value("Path")
        .map(|v| v.vtype as u32)
        .unwrap_or(REG_EXPAND_SZ);

    let vtype = if existing_type == REG_SZ {
        winreg::enums::RegType::REG_SZ
    } else {
        winreg::enums::RegType::REG_EXPAND_SZ
    };

    // Build a wide (UTF-16 LE) string with a null terminator, matching the
    // format Windows uses natively for REG_SZ / REG_EXPAND_SZ values.
    let mut wide: Vec<u16> = new_path.encode_utf16().collect();
    wide.push(0);
    let bytes: Vec<u8> = wide
        .iter()
        .flat_map(|c| c.to_le_bytes())
        .collect();

    let raw = RegValue { bytes, vtype };

    env.set_raw_value("Path", &raw)
        .map_err(|e| format!("Failed to write HKCU\\Environment\\Path: {}", e))
}

/// Decode a `RegValue` holding UTF-16 LE bytes (REG_SZ / REG_EXPAND_SZ) back
/// into a Rust `String`, stripping any trailing null terminator.
fn reg_value_to_string(raw: &RegValue) -> String {
    if raw.bytes.is_empty() {
        return String::new();
    }
    let wide: Vec<u16> = raw
        .bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

/// Broadcast WM_SETTINGCHANGE to notify running applications that the
/// environment has changed. Explorer and new terminal windows will re-read
/// HKCU\Environment on receipt.
fn broadcast_env_change() {
    // The lparam for env-change broadcasts is the literal string "Environment"
    // encoded as UTF-16 with a null terminator.
    let param: Vec<u16> = "Environment\0".encode_utf16().collect();
    let mut result: usize = 0;

    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            param.as_ptr() as *const c_void as isize,
            SMTO_ABORTIFHUNG,
            5000,
            &mut result,
        );
    }
}
