use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// Normalize path to Windows backslashes for cmd.exe compatibility
fn to_win_path(path: &str) -> String {
    path.replace('/', "\\")
}

/// Remove an existing junction/directory
fn remove_junction(link_path: &str) -> Result<(), String> {
    let win_path = to_win_path(link_path);
    let path = Path::new(&win_path);

    // Use symlink_metadata instead of exists() — exists() returns false for broken junctions,
    // but the directory entry is still there and blocks mklink.
    match std::fs::symlink_metadata(&path) {
        Ok(meta) => {
            if meta.is_dir() || meta.file_type().is_symlink() {
                // It's a junction or directory — use rmdir to remove without deleting target contents
                let output = Command::new("cmd")
                    .args(["/c", "rmdir", &win_path])
                    .creation_flags(0x08000000)
                    .output()
                    .map_err(|e| format!("Failed to remove junction: {}", e))?;

                if !output.status.success() {
                    // rmdir failed (maybe it's a real directory with contents, not a junction)
                    // Try rmdir /S /Q as fallback for non-junction directories (e.g., leftover bin folder)
                    let output2 = Command::new("cmd")
                        .args(["/c", "rmdir", "/S", "/Q", &win_path])
                        .creation_flags(0x08000000)
                        .output()
                        .map_err(|e| format!("Failed to remove directory: {}", e))?;

                    if !output2.status.success() {
                        let stderr = String::from_utf8_lossy(&output2.stderr);
                        return Err(format!("Failed to remove '{}': {}", win_path, stderr));
                    }
                }
            }
            // If it's a file (unlikely), remove it
            else if meta.is_file() {
                std::fs::remove_file(&path)
                    .map_err(|e| format!("Failed to remove file at junction path '{}': {}", win_path, e))?;
            }
        }
        Err(_) => {
            // Path truly doesn't exist, nothing to remove
        }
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

    // Ensure parent directory of link exists
    if let Some(parent) = Path::new(&win_link).parent() {
        if !parent.exists() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create parent directory for junction: {}", e))?;
        }
    }

    let output = Command::new("cmd")
        .args(["/c", "mklink", "/J", &win_link, &win_target])
        .creation_flags(0x08000000)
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
