use std::process::{Child, Command};
use std::sync::Mutex;
use std::collections::HashMap;
use std::path::Path;
use serde::Serialize;
use std::os::windows::process::CommandExt;

use crate::config::PortkitConfig;
use crate::error::{AppError, ErrorCode};
use crate::job::JobObject;

const PHP_FPM_BASE_PORT: u16 = 9000;
/// Windows flag to prevent spawned processes from opening a console window
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Read the nginx PID file and return the master PID.
/// Nginx writes its master PID to {prefix}/logs/nginx.pid
fn read_nginx_pid(bin_link: &str) -> Option<u32> {
    let pid_path = Path::new(bin_link).join("logs").join("nginx.pid");
    if let Ok(content) = std::fs::read_to_string(&pid_path) {
        content.trim().parse::<u32>().ok()
    } else {
        None
    }
}

/// Kill a process tree by PID using taskkill /F /T /PID
fn kill_process_tree(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

/// Kill nginx by known PIDs (master from PID file + tracked child PID).
/// This avoids killing unrelated nginx processes on the system.
fn kill_nginx_by_pid(bin_link: &str, child: &mut Child) {
    // Try killing via PID file first (this is the authoritative master PID)
    if let Some(master_pid) = read_nginx_pid(bin_link) {
        kill_process_tree(master_pid);
    }

    // Also kill the tracked child handle (may be same PID, that's fine)
    let _ = child.kill();
}

/// Info about a running PHP-CGI instance
#[derive(Debug, Clone, Serialize)]
pub struct PhpInstance {
    pub version: String,
    pub port: u16,
    pub running: bool,
}

/// Holds running service processes
pub struct ServiceManager {
    /// Regular services (nginx, mariadb)
    pub processes: Mutex<HashMap<String, Child>>,
    /// PHP-CGI instances keyed by version name
    pub php_instances: Mutex<HashMap<String, (Child, u16)>>,
    /// Next port to assign for PHP
    pub php_next_port: Mutex<u16>,
}

impl ServiceManager {
    pub fn new() -> Self {
        Self {
            processes: Mutex::new(HashMap::new()),
            php_instances: Mutex::new(HashMap::new()),
            php_next_port: Mutex::new(PHP_FPM_BASE_PORT),
        }
    }

    pub fn start_service(&self, service_id: &str, config: &PortkitConfig, job: &JobObject) -> Result<String, String> {
        let service = config.services.get(service_id)
            .ok_or_else(|| String::from(AppError::service_not_found(service_id)))?;

        // Block non-startable services
        match service_id {
            "node" => return Err(String::from(AppError::new(ErrorCode::ServiceNotStartable, "Node.js is a runtime, not a service."))),
            "php" => return Err(String::from(AppError::new(ErrorCode::ServiceNotStartable, "Use 'Start FPM' on individual PHP versions instead."))),
            "mariadb" => {
                let active_version = &service.active_version;
                if !config.credentials.mariadb_initialized.get(active_version).copied().unwrap_or(false) {
                    return Err(String::from(AppError::mariadb_not_initialized()));
                }
            }
            _ => {}
        }

        let bin_link = service.bin_link.replace('/', "\\");
        let executable = service.executable.replace('/', "\\");

        // Resolve the executable path. Try junction first, fall back to direct version path.
        let exe_path = Path::new(&bin_link).join(&executable);
        let resolved_exe = if exe_path.exists() {
            exe_path.clone()
        } else if !service.active_version.is_empty() {
            // Junction missing or broken — repair it
            let versions_dir = &service.versions_dir;
            crate::junction::switch_version(&service.bin_link, versions_dir, &service.active_version)
                .map_err(|e| String::from(AppError::new(ErrorCode::ExecutableNotFound,
                    format!("Junction repair failed: {}", e))))?;

            // Use the direct target path (junction may not be traversable immediately by this process)
            let target_dir = format!("{}\\{}", service.versions_dir.replace('/', "\\"), service.active_version);
            let target_exe = Path::new(&target_dir).join(&executable);
            if !target_exe.exists() {
                return Err(String::from(AppError::new(ErrorCode::ExecutableNotFound,
                    format!("Executable '{}' not found in version '{}'. Expected at: {}",
                        executable, service.active_version, target_exe.display()))));
            }
            target_exe
        } else {
            return Err(String::from(AppError::new(ErrorCode::ExecutableNotFound,
                format!("Executable not found: {}. Select a version first.", exe_path.display()))));
        };

        // Single lock scope: check + spawn + insert to prevent race conditions
        let mut procs = self.processes.lock().map_err(|e| e.to_string())?;

        if procs.contains_key(service_id) {
            return Err(String::from(AppError::service_already_running(&service.name)));
        }

        let mut cmd = Command::new(&resolved_exe);
        cmd.creation_flags(CREATE_NO_WINDOW);

        match service_id {
            "mariadb" => {
                if let Some(ref cfg) = service.config_file {
                    cmd.arg(format!("--defaults-file={}", cfg.replace('/', "\\")));
                }
                let datadir = format!("--datadir={}\\data\\mariadb\\{}", config.base_path.replace('/', "\\"), service.active_version);
                cmd.arg(datadir);
            }
            "nginx" => {
                // Use resolved exe's parent as prefix so nginx finds conf/nginx.conf
                let prefix = resolved_exe.parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| bin_link.clone());
                cmd.args(["-p", &prefix]);
            }
            _ => {}
        }

        let child = cmd.spawn()
            .map_err(|e| format!("Failed to start {}: {}", service.name, e))?;

        // Assign to Job Object — ensures auto-kill on Portkit crash
        let _ = job.assign_process(&child);

        let pid = child.id();
        procs.insert(service_id.to_string(), child);

        Ok(format!("{} started (PID: {})", service.name, pid))
    }

    pub fn stop_service(&self, service_id: &str, config: &PortkitConfig) -> Result<String, String> {
        let service = config.services.get(service_id)
            .ok_or_else(|| String::from(AppError::service_not_found(service_id)))?;

        let mut procs = self.processes.lock().map_err(|e| e.to_string())?;

        if service_id == "nginx" {
            let bin_link = service.bin_link.replace('/', "\\");
            let exe_path = Path::new(&bin_link).join(&service.executable);

            // Graceful stop with -p so nginx can find its PID file
            let stop_result = Command::new(&exe_path)
                .args(["-p", &bin_link, "-s", "stop"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();

            let graceful_ok = match stop_result {
                Ok(output) => output.status.success(),
                Err(_) => false,
            };

            // If graceful stop failed, force kill by PID
            if !graceful_ok {
                if let Some(mut child) = procs.remove(service_id) {
                    kill_nginx_by_pid(&bin_link, &mut child);
                } else {
                    // No tracked child, try PID file
                    if let Some(pid) = read_nginx_pid(&bin_link) {
                        kill_process_tree(pid);
                    }
                }
            } else {
                procs.remove(service_id);
            }

            // Verify the master process is gone, kill by PID file as last resort
            std::thread::sleep(std::time::Duration::from_millis(200));
            if let Some(pid) = read_nginx_pid(&bin_link) {
                // Check if PID is still alive
                let check = Command::new("tasklist")
                    .args(["/FI", &format!("PID eq {}", pid), "/NH"])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output();
                if let Ok(output) = check {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if stdout.contains("nginx.exe") {
                        kill_process_tree(pid);
                    }
                }
            }

            return Ok(format!("{} stopped", service.name));
        }

        let child = procs.get_mut(service_id)
            .ok_or_else(|| String::from(AppError::service_not_running(&service.name)))?;

        child.kill().map_err(|e| format!("Failed to stop {}: {}", service.name, e))?;
        procs.remove(service_id);

        Ok(format!("{} stopped", service.name))
    }

    pub fn is_running(&self, service_id: &str) -> bool {
        let mut procs = match self.processes.lock() {
            Ok(p) => p,
            Err(_) => return false,
        };

        if let Some(child) = procs.get_mut(service_id) {
            match child.try_wait() {
                Ok(Some(_)) => {
                    procs.remove(service_id);
                    false
                }
                Ok(None) => true,
                Err(_) => false,
            }
        } else {
            false
        }
    }

    // ─── Shutdown ──────────────────────────────────────────────────────

    /// Kill all running services and PHP instances (called on app exit)
    pub fn shutdown_all(&self) {
        // Stop regular services
        if let Ok(mut procs) = self.processes.lock() {
            for (id, child) in procs.iter_mut() {
                // Special handling for nginx
                if id == "nginx" {
                    // Try graceful stop with -p prefix
                    let mut graceful_ok = false;
                    let mut bin_link_for_pid = String::new();
                    if let Ok(config) = crate::config::PortkitConfig::load() {
                        if let Some(svc) = config.services.get("nginx") {
                            let bin_link = svc.bin_link.replace('/', "\\");
                            bin_link_for_pid = bin_link.clone();
                            let exe_path = std::path::Path::new(&bin_link).join(&svc.executable);
                            if let Ok(output) = Command::new(&exe_path)
                                .args(["-p", &bin_link, "-s", "stop"])
                                .creation_flags(CREATE_NO_WINDOW)
                                .output()
                            {
                                graceful_ok = output.status.success();
                            }
                        }
                    }
                    // Fallback: kill by PID
                    if !graceful_ok {
                        kill_nginx_by_pid(&bin_link_for_pid, child);
                    }
                } else {
                    let _ = child.kill();
                }
            }
            procs.clear();
        }

        // Final safety net: kill nginx master if PID file still exists
        std::thread::sleep(std::time::Duration::from_millis(200));
        if let Ok(config) = crate::config::PortkitConfig::load() {
            if let Some(svc) = config.services.get("nginx") {
                let bin_link = svc.bin_link.replace('/', "\\");
                if let Some(pid) = read_nginx_pid(&bin_link) {
                    let check = Command::new("tasklist")
                        .args(["/FI", &format!("PID eq {}", pid), "/NH"])
                        .creation_flags(CREATE_NO_WINDOW)
                        .output();
                    if let Ok(output) = check {
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        if stdout.contains("nginx.exe") {
                            kill_process_tree(pid);
                        }
                    }
                }
            }
        }

        // Stop all PHP-CGI instances
        if let Ok(mut instances) = self.php_instances.lock() {
            for (_, (child, _)) in instances.iter_mut() {
                let _ = child.kill();
            }
            instances.clear();
        }
    }

    // ─── Orphan Cleanup ────────────────────────────────────────────────

    /// Kill stale nginx/php-cgi processes left over from a previous session
    /// (e.g., after a crash, force-close, or system restart without proper shutdown).
    /// Called during app startup before any services are started.
    pub fn cleanup_orphans(&self) {
        if let Ok(config) = crate::config::PortkitConfig::load() {
            // Cleanup stale nginx via PID file
            if let Some(svc) = config.services.get("nginx") {
                let bin_link = svc.bin_link.replace('/', "\\");
                if let Some(pid) = read_nginx_pid(&bin_link) {
                    // Verify the PID is actually nginx
                    let check = Command::new("tasklist")
                        .args(["/FI", &format!("PID eq {}", pid), "/NH"])
                        .creation_flags(CREATE_NO_WINDOW)
                        .output();
                    if let Ok(output) = check {
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        if stdout.contains("nginx.exe") {
                            log::info!("Cleaning up orphaned nginx process (PID: {})", pid);
                            kill_process_tree(pid);
                            // Give it a moment to terminate
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                    }
                    // Remove stale PID file
                    let pid_path = Path::new(&bin_link).join("logs").join("nginx.pid");
                    let _ = std::fs::remove_file(&pid_path);
                }
            }

            // Cleanup stale php-cgi processes by checking ports
            if let Some(php_svc) = config.services.get("php") {
                let versions_dir = php_svc.versions_dir.replace('/', "\\");
                let versions_path = Path::new(&versions_dir);
                if versions_path.exists() {
                    // Check if any php-cgi.exe is running that we don't track
                    if let Ok(output) = Command::new("tasklist")
                        .args(["/FI", "IMAGENAME eq php-cgi.exe", "/NH"])
                        .creation_flags(CREATE_NO_WINDOW)
                        .output()
                    {
                        let stdout = String::from_utf8_lossy(&output.stdout);
                        if stdout.contains("php-cgi.exe") {
                            // Get PIDs of all php-cgi processes
                            if let Ok(output) = Command::new("tasklist")
                                .args(["/FI", "IMAGENAME eq php-cgi.exe", "/FO", "CSV", "/NH"])
                                .creation_flags(CREATE_NO_WINDOW)
                                .output()
                            {
                                let stdout = String::from_utf8_lossy(&output.stdout);
                                for line in stdout.lines() {
                                    // CSV format: "php-cgi.exe","1234","Console","1","12,345 K"
                                    let parts: Vec<&str> = line.split(',').collect();
                                    if parts.len() >= 2 {
                                        let pid_str = parts[1].trim_matches('"');
                                        if let Ok(pid) = pid_str.parse::<u32>() {
                                            log::info!("Cleaning up orphaned php-cgi process (PID: {})", pid);
                                            kill_process_tree(pid);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ─── PHP FPM Management ───────────────────────────────────────────

    /// Start a PHP-CGI instance for a specific version
    pub fn start_php_fpm(&self, version: &str, php_versions_dir: &str, port_min: u16, port_max: u16, job: &JobObject) -> Result<PhpInstance, String> {
        // Find the php-cgi.exe for this version (no lock needed for filesystem check)
        let version_dir = Path::new(php_versions_dir).join(version);
        let exe_path = version_dir.join("php-cgi.exe");
        if !exe_path.exists() {
            return Err(String::from(AppError::new(ErrorCode::PhpCgiNotFound, format!("php-cgi.exe not found in {}", version_dir.display()))));
        }

        // Hold both locks for the entire check-allocate-spawn-insert sequence to prevent TOCTOU races.
        // Lock ordering: php_next_port first, then php_instances (consistent with next_php_port).
        let mut next_port = self.php_next_port.lock().map_err(|e| e.to_string())?;
        let mut instances = self.php_instances.lock().map_err(|e| e.to_string())?;

        // Check if already running (under lock)
        if let Some((_, port)) = instances.get(version) {
            return Err(String::from(AppError::new(ErrorCode::PhpAlreadyRunning, format!("PHP {} is already running on port {}", version, port))));
        }

        // Allocate port (inline next_php_port logic to avoid re-locking)
        if *next_port < port_min {
            *next_port = port_min;
        }
        let used_ports: Vec<u16> = instances.values().map(|(_, p)| *p).collect();
        let mut port = *next_port;
        loop {
            if port > port_max {
                return Err(String::from(AppError::new(
                    ErrorCode::PhpNoPortsAvailable,
                    format!("No available ports for PHP-CGI ({}-{} exhausted)", port_min, port_max),
                )));
            }
            if !used_ports.contains(&port) {
                *next_port = port + 1;
                break;
            }
            port += 1;
        }

        let bind = format!("127.0.0.1:{}", port);

        let child = Command::new(&exe_path)
            .args(["-b", &bind])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to start PHP-CGI {}: {}", version, e))?;

        // Assign to Job Object — ensures auto-kill on Portkit crash
        let _ = job.assign_process(&child);

        instances.insert(version.to_string(), (child, port));

        Ok(PhpInstance {
            version: version.to_string(),
            port,
            running: true,
        })
    }

    /// Stop a PHP-CGI instance for a specific version
    pub fn stop_php_fpm(&self, version: &str) -> Result<String, String> {
        let mut instances = self.php_instances.lock().map_err(|e| e.to_string())?;

        let (child, port) = instances.get_mut(version)
            .ok_or_else(|| String::from(AppError::new(ErrorCode::PhpNotRunning, format!("PHP {} is not running", version))))?;

        let p = *port;
        child.kill().map_err(|e| format!("Failed to stop PHP {}: {}", version, e))?;
        instances.remove(version);

        Ok(format!("PHP {} stopped (was on port {})", version, p))
    }

    /// Get status of all PHP instances (installed versions + running state)
    pub fn get_php_instances(&self, installed_versions: &[String], php_versions_dir: &str) -> Vec<PhpInstance> {
        let mut instances_lock = match self.php_instances.lock() {
            Ok(i) => i,
            Err(_) => return Vec::new(),
        };

        // Clean up dead processes
        let dead: Vec<String> = instances_lock.iter_mut()
            .filter_map(|(version, (child, _))| {
                match child.try_wait() {
                    Ok(Some(_)) => Some(version.clone()),
                    _ => None,
                }
            })
            .collect();
        for d in dead {
            instances_lock.remove(&d);
        }

        installed_versions.iter().map(|version| {
            // Check if php-cgi.exe exists for this version
            let _has_cgi = Path::new(php_versions_dir).join(version).join("php-cgi.exe").exists();

            if let Some((_, port)) = instances_lock.get(version) {
                PhpInstance {
                    version: version.clone(),
                    port: *port,
                    running: true,
                }
            } else {
                PhpInstance {
                    version: version.clone(),
                    port: 0, // not assigned yet
                    running: false,
                }
            }
        }).collect()
    }
}
