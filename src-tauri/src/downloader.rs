use std::fs;
use std::path::Path;
use futures_util::StreamExt;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

/// Validate a version name to prevent path traversal and shell injection.
/// Version names come from the frontend and end up joined into filesystem paths
/// (versions_dir/<name>) and interpolated into PowerShell commands, so any
/// path separator or shell metacharacter is a hard reject.
pub fn validate_version_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Version name cannot be empty".to_string());
    }
    if name.len() > 128 {
        return Err("Version name too long (max 128 characters)".to_string());
    }
    // Reject anything that could escape the target directory or break out of quoting.
    // Whitelist: alphanumeric, dot, hyphen, underscore.
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_') {
        return Err(format!(
            "Invalid version name '{}': only letters, digits, '.', '-', '_' are allowed",
            name
        ));
    }
    // Extra guard against directory traversal even within the allowed charset.
    if name == "." || name == ".." || name.starts_with('.') && name.len() <= 2 {
        return Err(format!("Invalid version name '{}'", name));
    }
    Ok(())
}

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

/// Extract a zip archive using the `zip` crate. Runs entirely in-process:
/// no PowerShell, no Expand-Archive, no console flash. Handles the common
/// pattern where the archive contains a single top-level folder by flattening
/// it into `target_dir/version_name`.
fn extract_zip(zip_path: &str, target_dir: &str, version_name: &str) -> Result<(), String> {
    let target = Path::new(target_dir);
    let extract_temp = target.join(format!("_extract_temp_{}", version_name));

    // Clean up any leftover temp dir from a previous failed extraction.
    if extract_temp.exists() {
        let _ = fs::remove_dir_all(&extract_temp);
    }
    fs::create_dir_all(&extract_temp)
        .map_err(|e| format!("Failed to create extract temp dir: {}", e))?;

    // Extract with cleanup on failure so we never leave orphan temp folders.
    if let Err(e) = extract_zip_impl(zip_path, &extract_temp) {
        let _ = fs::remove_dir_all(&extract_temp);
        return Err(e);
    }

    let final_dest = target.join(version_name);

    // If the archive had a single top-level directory, flatten it.
    let entries: Vec<_> = fs::read_dir(&extract_temp)
        .map_err(|e| format!("Failed to read extracted dir: {}", e))?
        .filter_map(|e| e.ok())
        .collect();

    let move_result = if entries.len() == 1 && entries[0].path().is_dir() {
        let inner = entries[0].path();
        let rename = fs::rename(&inner, &final_dest);
        let _ = fs::remove_dir_all(&extract_temp);
        rename
    } else {
        fs::rename(&extract_temp, &final_dest)
    };

    move_result.map_err(|e| format!("Failed to move extracted folder: {}", e))?;

    // Strip Zone.Identifier ADS from downloaded script/exe files.
    unblock_scripts(&final_dest);

    Ok(())
}

/// Actual extraction against an open zip file. Rejects any entry whose
/// canonicalized path would escape the target directory (zip-slip).
fn extract_zip_impl(zip_path: &str, dest: &Path) -> Result<(), String> {
    let file = fs::File::open(zip_path)
        .map_err(|e| format!("Failed to open zip file: {}", e))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| format!("Failed to read zip archive: {}", e))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry {}: {}", i, e))?;

        // Use enclosed_name() which rejects absolute paths and `..` traversal.
        let rel_path = match entry.enclosed_name() {
            Some(p) => p,
            None => {
                return Err(format!(
                    "Refused unsafe zip entry: {}",
                    entry.name()
                ));
            }
        };

        let out_path = dest.join(&rel_path);

        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed to create dir '{}': {}", out_path.display(), e))?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed to create parent '{}': {}", parent.display(), e))?;
            }
        }

        let mut outfile = fs::File::create(&out_path)
            .map_err(|e| format!("Failed to create '{}': {}", out_path.display(), e))?;
        std::io::copy(&mut entry, &mut outfile)
            .map_err(|e| format!("Failed to write '{}': {}", out_path.display(), e))?;
    }

    Ok(())
}

/// Remove Zone.Identifier alternate data streams from .ps1, .cmd, .bat, .exe files.
/// On NTFS these are exposed as `<path>:Zone.Identifier`, so we can delete them by
/// calling `fs::remove_file` on that stream name directly. No PowerShell needed.
pub fn unblock_scripts(dir: &Path) {
    let extensions = ["ps1", "cmd", "bat", "exe"];

    for entry in walkdir::WalkDir::new(dir)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        let is_script = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|ext| extensions.iter().any(|target| target.eq_ignore_ascii_case(ext)))
            .unwrap_or(false);

        if !is_script {
            continue;
        }

        // Build the ADS path: `<file>:Zone.Identifier`. If the stream does not
        // exist the delete will fail with NotFound, which we ignore.
        let mut ads = path.as_os_str().to_owned();
        ads.push(":Zone.Identifier");
        let _ = fs::remove_file(&ads);
    }
}
