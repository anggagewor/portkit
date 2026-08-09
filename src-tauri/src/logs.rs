use serde::Serialize;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::config::PortkitConfig;

#[derive(Debug, Clone, Serialize)]
pub struct LogFile {
    pub name: String,
    pub path: String,
}

/// Read the last N lines from a log file efficiently.
/// Reads from the end of file backwards to avoid loading entire file into memory.
pub fn read_log_tail(file_path: &str, lines: usize) -> Result<Vec<String>, String> {
    let path = Path::new(file_path);
    if !path.exists() {
        return Err(format!("Log file not found: {}", file_path));
    }

    let file = File::open(path).map_err(|e| format!("Failed to open log file: {}", e))?;
    let metadata = file.metadata().map_err(|e| format!("Failed to read file metadata: {}", e))?;
    let file_size = metadata.len();

    if file_size == 0 {
        return Ok(Vec::new());
    }

    // For small files, just read the whole thing
    if file_size < 64 * 1024 {
        let reader = BufReader::new(file);
        let all_lines: Vec<String> = reader
            .lines()
            .filter_map(|l| l.ok())
            .collect();
        let start = if all_lines.len() > lines {
            all_lines.len() - lines
        } else {
            0
        };
        return Ok(all_lines[start..].to_vec());
    }

    // For larger files, read from the end in chunks
    let mut file = file;
    let chunk_size: u64 = 8192;
    #[allow(unused_assignments)]
    let mut result_lines: Vec<String> = Vec::new();
    let mut remaining = file_size;
    let mut buffer = Vec::new();

    loop {
        let read_size = std::cmp::min(chunk_size, remaining);
        remaining -= read_size;

        file.seek(SeekFrom::Start(remaining))
            .map_err(|e| format!("Seek failed: {}", e))?;

        let mut chunk = vec![0u8; read_size as usize];
        file.read_exact(&mut chunk)
            .map_err(|e| format!("Read failed: {}", e))?;

        // Prepend chunk to buffer
        chunk.append(&mut buffer);
        buffer = chunk;

        // Count lines in buffer
        let text = String::from_utf8_lossy(&buffer);
        let current_lines: Vec<&str> = text.lines().collect();

        if current_lines.len() > lines || remaining == 0 {
            let start = if current_lines.len() > lines {
                current_lines.len() - lines
            } else {
                0
            };
            result_lines = current_lines[start..].iter().map(|s| s.to_string()).collect();
            break;
        }
    }

    Ok(result_lines)
}

/// Get log file paths for a given service based on config.
pub fn get_service_log_paths(service_id: &str, config: &PortkitConfig) -> Vec<LogFile> {
    let mut logs = Vec::new();

    let service = match config.services.get(service_id) {
        Some(s) => s,
        None => return logs,
    };

    match service_id {
        "nginx" => {
            let bin_link = service.bin_link.replace('/', "\\");
            let error_log = format!("{}\\logs\\error.log", bin_link);
            let access_log = format!("{}\\logs\\access.log", bin_link);

            if Path::new(&error_log).exists() {
                logs.push(LogFile {
                    name: "Error Log".to_string(),
                    path: error_log,
                });
            }
            if Path::new(&access_log).exists() {
                logs.push(LogFile {
                    name: "Access Log".to_string(),
                    path: access_log,
                });
            }
        }
        "mariadb" => {
            let base_path = &config.base_path;
            let version = &service.active_version;
            let data_dir = format!("{}\\data\\mariadb\\{}", base_path.replace('/', "\\"), version);

            // Look for .err file in data directory
            let err_file = format!("{}\\{}.err", data_dir, version);
            if Path::new(&err_file).exists() {
                logs.push(LogFile {
                    name: "Error Log".to_string(),
                    path: err_file,
                });
            } else {
                // Try to find any .err file in the data dir
                if let Ok(entries) = std::fs::read_dir(&data_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().and_then(|e| e.to_str()) == Some("err") {
                            logs.push(LogFile {
                                name: format!(
                                    "Error Log ({})",
                                    path.file_name().unwrap_or_default().to_string_lossy()
                                ),
                                path: path.to_string_lossy().to_string(),
                            });
                        }
                    }
                }
            }
        }
        "php" => {
            let versions_dir = service.versions_dir.replace('/', "\\");
            let version = &service.active_version;
            let php_error_log = format!("{}\\{}\\php_errors.log", versions_dir, version);

            if Path::new(&php_error_log).exists() {
                logs.push(LogFile {
                    name: "PHP Error Log".to_string(),
                    path: php_error_log,
                });
            }
        }
        _ => {}
    }

    logs
}
