use std::fs;
use std::path::Path;
use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgress {
    pub service_id: String,
    pub version: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: u8,
    pub stage: String, // "downloading" | "extracting" | "done" | "error"
    pub message: String,
}

/// Download a file from URL with progress events, then extract
pub async fn download_and_extract(
    app: &AppHandle,
    url: &str,
    target_dir: &str,
    version_name: &str,
    service_id: &str,
) -> Result<String, String> {
    let target = Path::new(target_dir);

    // Create versions dir if it doesn't exist
    if !target.exists() {
        fs::create_dir_all(target)
            .map_err(|e| format!("Failed to create directory '{}': {}", target_dir, e))?;
    }

    let dest_path = target.join(version_name);
    if dest_path.exists() {
        return Err(format!("Version '{}' already exists", version_name));
    }

    // Download to temp file with progress (use unique suffix to prevent collision on concurrent/retry)
    let temp_dir = std::env::temp_dir();
    let unique_id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let temp_file = temp_dir.join(format!("portkit_{}_{}.zip", version_name, unique_id));

    emit_progress(app, service_id, version_name, 0, 0, 0, "downloading", "Starting download...");

    if let Err(e) = download_file_with_progress(app, url, &temp_file, service_id, version_name).await {
        let _ = fs::remove_file(&temp_file); // Cleanup on download failure
        return Err(e);
    }

    // Extract
    emit_progress(app, service_id, version_name, 0, 0, 99, "extracting", "Extracting archive...");

    let temp_file_str = temp_file.to_string_lossy().to_string();
    let target_dir_owned = target_dir.to_string();
    let version_owned = version_name.to_string();

    let extract_result = tokio::task::spawn_blocking(move || {
        extract_zip(&temp_file_str, &target_dir_owned, &version_owned)
    })
    .await
    .map_err(|e| format!("Extract task failed: {}", e))
    .and_then(|r| r);

    // Always cleanup temp file regardless of extraction result
    let _ = fs::remove_file(&temp_file);

    extract_result?;

    emit_progress(app, service_id, version_name, 0, 0, 100, "done", "Complete!");

    Ok(format!("Downloaded and extracted '{}'", version_name))
}

async fn download_file_with_progress(
    app: &AppHandle,
    url: &str,
    dest: &Path,
    service_id: &str,
    version_name: &str,
) -> Result<(), String> {
    let client = reqwest::Client::new();
    let response = client.get(url)
        .send()
        .await
        .map_err(|e| format!("HTTP request failed: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("Download failed with status: {}", response.status()));
    }

    let total_size = response.content_length().unwrap_or(0);
    let mut downloaded: u64 = 0;

    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| format!("Failed to create temp file: {}", e))?;

    let mut stream = response.bytes_stream();
    let mut last_percent: u8 = 0;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Download stream error: {}", e))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write chunk: {}", e))?;

        downloaded += chunk.len() as u64;

        let percent = if total_size > 0 {
            ((downloaded as f64 / total_size as f64) * 95.0) as u8 // cap at 95% (5% for extract)
        } else {
            0
        };

        // Only emit every 2% change to avoid flooding
        if percent != last_percent && (percent - last_percent >= 2 || percent >= 95) {
            last_percent = percent;
            let msg = if total_size > 0 {
                format!("{:.1} MB / {:.1} MB", downloaded as f64 / 1_048_576.0, total_size as f64 / 1_048_576.0)
            } else {
                format!("{:.1} MB downloaded", downloaded as f64 / 1_048_576.0)
            };
            emit_progress(app, service_id, version_name, downloaded, total_size, percent, "downloading", &msg);
        }
    }

    file.flush().await.map_err(|e| format!("Failed to flush file: {}", e))?;

    Ok(())
}

fn emit_progress(
    app: &AppHandle,
    service_id: &str,
    version: &str,
    downloaded: u64,
    total: u64,
    percent: u8,
    stage: &str,
    message: &str,
) {
    let _ = app.emit("download-progress", DownloadProgress {
        service_id: service_id.to_string(),
        version: version.to_string(),
        downloaded,
        total,
        percent,
        stage: stage.to_string(),
        message: message.to_string(),
    });
}

/// Import a local zip file: extract to target_dir/version_name
pub fn import_zip_file(zip_path: &str, target_dir: &str, version_name: &str) -> Result<String, String> {
    let zip_file = Path::new(zip_path);
    if !zip_file.exists() {
        return Err(format!("Zip file not found: {}", zip_path));
    }

    let target = Path::new(target_dir);
    if !target.exists() {
        fs::create_dir_all(target)
            .map_err(|e| format!("Failed to create directory '{}': {}", target_dir, e))?;
    }

    let dest_path = target.join(version_name);
    if dest_path.exists() {
        return Err(format!("Version '{}' already exists", version_name));
    }

    extract_zip(zip_path, target_dir, version_name)?;

    Ok(format!("Imported '{}'", version_name))
}

fn extract_zip(zip_path: &str, target_dir: &str, version_name: &str) -> Result<(), String> {
    let target = Path::new(target_dir);
    let extract_temp = target.join(format!("_extract_temp_{}", version_name));
    let extract_temp_str = extract_temp.to_string_lossy().to_string();

    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy", "Bypass",
            "-Command",
            &format!(
                "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                zip_path, extract_temp_str
            ),
        ])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to extract zip: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let _ = fs::remove_dir_all(&extract_temp);
        return Err(format!("Extraction failed: {}", stderr));
    }

    // Check if zip has a single root folder or multiple files
    let entries: Vec<_> = fs::read_dir(&extract_temp)
        .map_err(|e| format!("Failed to read extracted dir: {}", e))?
        .filter_map(|e| e.ok())
        .collect();

    let final_dest = target.join(version_name);

    if entries.len() == 1 && entries[0].path().is_dir() {
        let inner = entries[0].path();
        fs::rename(&inner, &final_dest)
            .map_err(|e| format!("Failed to rename extracted folder: {}", e))?;
        let _ = fs::remove_dir_all(&extract_temp);
    } else {
        fs::rename(&extract_temp, &final_dest)
            .map_err(|e| format!("Failed to rename extracted folder: {}", e))?;
    }

    // Remove Zone.Identifier ADS (mark-of-the-web) from script files so PowerShell
    // doesn't block them with "not digitally signed" errors under RemoteSigned policy.
    unblock_scripts(&final_dest);

    Ok(())
}

/// Remove Zone.Identifier alternate data streams from .ps1, .cmd, .bat, .exe files
/// in the extracted directory. This prevents PowerShell execution policy blocks on
/// scripts that were downloaded from the internet.
fn unblock_scripts(dir: &Path) {
    #[cfg(windows)]
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let dir_str = dir.to_string_lossy().to_string();

    // Use PowerShell to recursively unblock all script/executable files
    let mut cmd = std::process::Command::new("powershell");
    cmd.args([
        "-NoProfile", "-WindowStyle", "Hidden",
        "-ExecutionPolicy", "Bypass",
        "-Command",
        &format!(
            "Get-ChildItem -Path '{}' -Recurse -Include *.ps1,*.cmd,*.bat,*.exe | Unblock-File -ErrorAction SilentlyContinue",
            dir_str
        ),
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.output();
}
