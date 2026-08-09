use std::path::Path;
use std::process::Command;

/// Normalize path to Windows backslashes for cmd.exe compatibility
fn to_win_path(path: &str) -> String {
    path.replace('/', "\\")
}

/// Remove an existing junction/directory
fn remove_junction(link_path: &str) -> Result<(), String> {
    let win_path = to_win_path(link_path);
    let path = Path::new(&win_path);
    if !path.exists() {
        return Ok(());
    }

    // Use cmd /c rmdir to remove junction without deleting target contents
    let output = Command::new("cmd")
        .args(["/c", "rmdir", &win_path])
        .output()
        .map_err(|e| format!("Failed to remove junction: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to remove junction '{}': {}", win_path, stderr));
    }

    Ok(())
}

/// Create a directory junction (link_path -> target_path)
fn create_junction(link_path: &str, target_path: &str) -> Result<(), String> {
    let win_link = to_win_path(link_path);
    let win_target = to_win_path(target_path);

    // Verify target exists
    if !Path::new(&win_target).exists() {
        return Err(format!("Target directory does not exist: {}", win_target));
    }

    let output = Command::new("cmd")
        .args(["/c", "mklink", "/J", &win_link, &win_target])
        .output()
        .map_err(|e| format!("Failed to create junction: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Failed to create junction: {}", stderr));
    }

    Ok(())
}

/// Switch a service to a different version by updating its junction
pub fn switch_version(
    bin_link: &str,
    versions_dir: &str,
    new_version: &str,
) -> Result<String, String> {
    let target_path = format!("{}/{}", versions_dir, new_version);

    let win_target = to_win_path(&target_path);
    if !Path::new(&win_target).exists() {
        return Err(format!("Version directory not found: {}", win_target));
    }

    // Remove existing junction
    remove_junction(bin_link)?;

    // Create new junction
    create_junction(bin_link, &target_path)?;

    Ok(format!("Switched to {} -> {}", bin_link, target_path))
}
