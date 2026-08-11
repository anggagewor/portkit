use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Add Portkit to Windows startup (HKCU\Software\Microsoft\Windows\CurrentVersion\Run)
pub fn enable_autostart(exe_path: &str) -> Result<(), String> {
    let ps_command = format!(
        "New-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'Portkit' -Value '\"{}\"' -PropertyType String -Force",
        exe_path
    );

    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_command])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to run PowerShell: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to enable autostart: {}", stderr.trim()));
    }

    Ok(())
}

/// Remove Portkit from Windows startup
pub fn disable_autostart() -> Result<(), String> {
    let ps_command = "Remove-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'Portkit' -ErrorAction SilentlyContinue";

    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps_command])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to run PowerShell: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to disable autostart: {}", stderr.trim()));
    }

    Ok(())
}

/// Check if autostart is enabled
#[allow(dead_code)]
pub fn is_autostart_enabled() -> Result<bool, String> {
    let ps_command = "(Get-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'Portkit' -ErrorAction SilentlyContinue) -ne $null";

    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps_command])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to run PowerShell: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to check autostart status: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.trim().eq_ignore_ascii_case("true"))
}
