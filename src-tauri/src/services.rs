use std::process::{Child, Command};
use std::sync::Mutex;
use std::collections::HashMap;
use std::path::Path;
use serde::Serialize;

use crate::config::PortkitConfig;
use crate::error::{AppError, ErrorCode};

const PHP_FPM_BASE_PORT: u16 = 9000;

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

    pub fn start_service(&self, service_id: &str, config: &PortkitConfig) -> Result<String, String> {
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

        // Check if already running
        {
            let procs = self.processes.lock().map_err(|e| e.to_string())?;
            if procs.contains_key(service_id) {
                return Err(String::from(AppError::service_already_running(&service.name)));
            }
        }

        let bin_link = service.bin_link.replace('/', "\\");
        let exe_path = Path::new(&bin_link).join(&service.executable);
        if !exe_path.exists() {
            return Err(String::from(AppError::new(ErrorCode::ExecutableNotFound, format!("Executable not found: {}", exe_path.display()))));
        }

        let mut cmd = Command::new(&exe_path);

        match service_id {
            "mariadb" => {
                if let Some(ref cfg) = service.config_file {
                    cmd.arg(format!("--defaults-file={}", cfg.replace('/', "\\")));
                }
                let datadir = format!("--datadir={}\\data\\mariadb\\{}", config.base_path.replace('/', "\\"), service.active_version);
                cmd.arg(datadir);
            }
            "nginx" => {
                cmd.args(["-p", &bin_link]);
            }
            _ => {}
        }

        let child = cmd.spawn()
            .map_err(|e| format!("Failed to start {}: {}", service.name, e))?;

        let pid = child.id();
        let mut procs = self.processes.lock().map_err(|e| e.to_string())?;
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
            let _ = Command::new(&exe_path)
                .args(["-s", "stop"])
                .output();
            procs.remove(service_id);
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
                    // Try graceful stop first
                    if let Ok(config) = crate::config::PortkitConfig::load() {
                        if let Some(svc) = config.services.get("nginx") {
                            let bin_link = svc.bin_link.replace('/', "\\");
                            let exe_path = std::path::Path::new(&bin_link).join(&svc.executable);
                            let _ = Command::new(&exe_path).args(["-s", "stop"]).output();
                        }
                    }
                } else {
                    let _ = child.kill();
                }
            }
            procs.clear();
        }

        // Stop all PHP-CGI instances
        if let Ok(mut instances) = self.php_instances.lock() {
            for (_, (child, _)) in instances.iter_mut() {
                let _ = child.kill();
            }
            instances.clear();
        }
    }

    // ─── PHP FPM Management ───────────────────────────────────────────

    /// Start a PHP-CGI instance for a specific version
    pub fn start_php_fpm(&self, version: &str, php_versions_dir: &str, port_min: u16, port_max: u16) -> Result<PhpInstance, String> {
        // Check if already running
        {
            let instances = self.php_instances.lock().map_err(|e| e.to_string())?;
            if let Some((_, port)) = instances.get(version) {
                return Err(String::from(AppError::new(ErrorCode::PhpAlreadyRunning, format!("PHP {} is already running on port {}", version, port))));
            }
        }

        // Find the php-cgi.exe for this version
        let version_dir = Path::new(php_versions_dir).join(version);
        let exe_path = version_dir.join("php-cgi.exe");
        if !exe_path.exists() {
            return Err(String::from(AppError::new(ErrorCode::PhpCgiNotFound, format!("php-cgi.exe not found in {}", version_dir.display()))));
        }

        // Assign a port from configurable range
        let port = self.next_php_port(port_min, port_max)?;
        let bind = format!("127.0.0.1:{}", port);

        let child = Command::new(&exe_path)
            .args(["-b", &bind])
            .spawn()
            .map_err(|e| format!("Failed to start PHP-CGI {}: {}", version, e))?;

        let mut instances = self.php_instances.lock().map_err(|e| e.to_string())?;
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

    /// Get next available port for PHP-CGI within configured range
    fn next_php_port(&self, port_min: u16, port_max: u16) -> Result<u16, String> {
        let mut next = self.php_next_port.lock().map_err(|e| e.to_string())?;
        let instances = self.php_instances.lock().map_err(|e| e.to_string())?;

        // Reset next to port_min if it's below the configured range
        if *next < port_min {
            *next = port_min;
        }

        // Find a port not in use
        let used_ports: Vec<u16> = instances.values().map(|(_, p)| *p).collect();
        let mut port = *next;

        loop {
            if !used_ports.contains(&port) {
                *next = port + 1;
                return Ok(port);
            }
            port += 1;
            if port > port_max {
                return Err(String::from(AppError::new(
                    ErrorCode::PhpNoPortsAvailable,
                    format!("No available ports for PHP-CGI ({}-{} exhausted)", port_min, port_max),
                )));
            }
        }
    }
}
