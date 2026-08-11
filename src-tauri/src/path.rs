use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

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
/// Uses PowerShell to modify the registry directly (User-level, no admin needed).
pub fn add_to_user_path(path_entry: &str) -> Result<String, String> {
    // Check if already present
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

    // Broadcast WM_SETTINGCHANGE so running shells pick up the change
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

/// Read the current User PATH from the registry.
fn get_user_path() -> Result<String, String> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "[Environment]::GetEnvironmentVariable('Path', 'User')",
        ])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to read PATH: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to read PATH: {}", stderr));
    }

    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(path)
}

/// Write a new value to the User PATH registry key.
fn set_user_path(new_path: &str) -> Result<(), String> {
    let ps_command = format!(
        "[Environment]::SetEnvironmentVariable('Path', '{}', 'User')",
        new_path.replace('\'', "''")
    );

    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps_command])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to set PATH: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to update PATH: {}", stderr));
    }

    Ok(())
}

/// Broadcast WM_SETTINGCHANGE to notify running applications that environment has changed.
/// This makes Explorer and new terminal windows pick up the PATH change immediately.
fn broadcast_env_change() {
    let _ = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class Env { [DllImport(\"user32.dll\", SetLastError=true, CharSet=CharSet.Auto)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult); }'; $HWND_BROADCAST = [IntPtr]0xffff; $WM_SETTINGCHANGE = 0x1a; $result = [UIntPtr]::Zero; [Env]::SendMessageTimeout($HWND_BROADCAST, $WM_SETTINGCHANGE, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$result) | Out-Null",
        ])
        .creation_flags(0x08000000)
        .output();
}
