use serde::Serialize;

/// Structured application error with machine-readable code and human-readable message.
/// Serializes as { "code": "...", "message": "..." } for frontend consumption.
#[derive(Debug, Clone, Serialize)]
pub struct AppError {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    // Service errors
    ServiceNotFound,
    ServiceAlreadyRunning,
    ServiceNotRunning,
    ServiceNotStartable,
    ExecutableNotFound,

    // MariaDB errors
    MariadbNotInitialized,
    MariadbInitFailed,
    MariadbPasswordEmpty,
    MariadbVersionRequired,

    // Config errors
    ConfigLoadFailed,
    ConfigSaveFailed,
    ConfigNotConfigured,

    // Version errors
    VersionNotFound,
    VersionAlreadyExists,
    VersionSwitchWhileRunning,

    // Download errors
    DownloadFailed,
    ExtractionFailed,
    ImportFailed,

    // Database errors
    DbConnectionFailed,
    DbQueryFailed,
    DbInvalidIdentifier,
    DbCliNotFound,

    // PHP errors
    PhpAlreadyRunning,
    PhpNotRunning,
    PhpNoPortsAvailable,
    PhpCgiNotFound,

    // General
    InvalidInput,
    InternalError,
}

impl AppError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn service_not_found(id: &str) -> Self {
        Self::new(ErrorCode::ServiceNotFound, format!("Service '{}' not found", id))
    }

    pub fn service_already_running(name: &str) -> Self {
        Self::new(ErrorCode::ServiceAlreadyRunning, format!("{} is already running", name))
    }

    pub fn service_not_running(name: &str) -> Self {
        Self::new(ErrorCode::ServiceNotRunning, format!("{} is not running", name))
    }

    pub fn version_not_found(version: &str) -> Self {
        Self::new(ErrorCode::VersionNotFound, format!("Version directory not found: {}", version))
    }

    pub fn mariadb_not_initialized() -> Self {
        Self::new(ErrorCode::MariadbNotInitialized, "MariaDB has not been initialized. Please set a root password first.")
    }

    pub fn invalid_identifier(name: &str) -> Self {
        Self::new(ErrorCode::DbInvalidIdentifier, format!("Invalid identifier '{}': only alphanumeric, underscore, hyphen, and dot are allowed", name))
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl From<AppError> for String {
    fn from(err: AppError) -> String {
        // Serialize as JSON so frontend can parse it
        serde_json::to_string(&err).unwrap_or_else(|_| err.message)
    }
}
