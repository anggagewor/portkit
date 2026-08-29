//! Launches external developer tools (editor, terminal) pointed at a vhost's
//! document root. These intentionally open a *visible* process — unlike the
//! service commands in `services.rs`, there's no `CREATE_NO_WINDOW` here
//! because the whole point is to hand control to a window the user can see
//! and interact with.

use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NEW_CONSOLE: u32 = 0x00000010;

/// Open `path` in Visual Studio Code via its `code` CLI shim. Requires VS
/// Code's "Add to PATH" shell integration to have been installed (this is
/// the default when installing VS Code on Windows).
pub fn open_in_vscode(path: &str) -> Result<String, String> {
    let dir = Path::new(path);
    if !dir.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    // `code` on Windows is a .cmd shim, so it must be run through cmd.exe.
    let result = Command::new("cmd")
        .args(["/C", "code", path])
        .spawn();

    match result {
        Ok(_) => Ok("Opened in VS Code".to_string()),
        Err(e) => Err(format!(
            "Could not launch VS Code ('code' command not found in PATH): {}",
            e
        )),
    }
}

/// Open a terminal window at `path`. Prefers Windows Terminal (`wt`) if
/// installed, falling back to a plain `cmd.exe` window.
pub fn open_in_terminal(path: &str) -> Result<String, String> {
    let dir = Path::new(path);
    if !dir.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    let wt_result = Command::new("wt").args(["-d", path]).spawn();
    if wt_result.is_ok() {
        return Ok("Opened Windows Terminal".to_string());
    }

    // Fallback: plain cmd.exe window in the target directory.
    #[cfg(windows)]
    let cmd_result = Command::new("cmd")
        .args(["/K", "cd", "/d", path])
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn();
    #[cfg(not(windows))]
    let cmd_result = Command::new("cmd").args(["/K", "cd", "/d", path]).spawn();

    match cmd_result {
        Ok(_) => Ok("Opened terminal".to_string()),
        Err(e) => Err(format!("Could not open a terminal: {}", e)),
    }
}
