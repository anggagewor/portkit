use std::io;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;
use serde::Serialize;

use crate::config::PortkitConfig;
use crate::mariadb as mariadb_init;

/// Validate a SQL identifier (database/table name) to prevent injection.
/// Only allows alphanumeric characters, underscores, hyphens, and dots.
fn validate_identifier(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Identifier cannot be empty".to_string());
    }
    if name.len() > 64 {
        return Err("Identifier too long (max 64 characters)".to_string());
    }
    if !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '.') {
        return Err(format!("Invalid identifier '{}': only alphanumeric, underscore, hyphen, and dot are allowed", name));
    }
    Ok(())
}

/// Escape a SQL identifier by doubling backticks
fn escape_identifier(name: &str) -> String {
    name.replace('`', "``")
}

#[derive(Debug, Clone, Serialize)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub affected_rows: Option<String>,
    pub error: Option<String>,
}

/// Get the mariadb CLI executable path
fn get_mariadb_cli() -> Result<String, String> {
    let config = PortkitConfig::load()?;
    let service = config.services.get("mariadb")
        .ok_or("MariaDB service not configured")?;
    let bin_link = service.bin_link.replace('/', "\\");
    let cli_path = format!("{}\\bin\\mariadb.exe", bin_link);

    if !std::path::Path::new(&cli_path).exists() {
        // Fallback to mysql.exe
        let mysql_path = format!("{}\\bin\\mysql.exe", bin_link);
        if std::path::Path::new(&mysql_path).exists() {
            return Ok(mysql_path);
        }
        return Err(format!("MariaDB CLI not found at {}", cli_path));
    }

    Ok(cli_path)
}

/// Get the root password for the active MariaDB version
fn get_active_password() -> Result<String, String> {
    let config = PortkitConfig::load()?;
    let service = config.services.get("mariadb")
        .ok_or("MariaDB service not configured")?;
    mariadb_init::get_password(&service.active_version)
}

/// Execute a SQL query and return parsed results
pub fn execute_query(sql: &str, database: Option<&str>) -> Result<QueryResult, String> {
    // Validate database name if provided
    if let Some(db) = database {
        validate_identifier(db)?;
    }

    let cli = get_mariadb_cli()?;
    let password = get_active_password()?;

    let mut cmd = Command::new(&cli);
    cmd.args(["-u", "root", &format!("-p{}", password), "--batch", "--raw", "-e", sql]);
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);

    if let Some(db) = database {
        cmd.args(["-D", db]);
    }

    let output = cmd.output()
        .map_err(|e| format!("Failed to execute query: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    // Filter out password warning from stderr
    let filtered_stderr: String = stderr
        .lines()
        .filter(|line| !line.contains("Using a password on the command line"))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();

    if !output.status.success() && !filtered_stderr.is_empty() {
        return Ok(QueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            affected_rows: None,
            error: Some(filtered_stderr),
        });
    }

    // Parse tab-separated output
    parse_batch_output(&stdout)
}

/// List all databases
pub fn list_databases() -> Result<Vec<String>, String> {
    let result = execute_query("SHOW DATABASES", None)?;
    if let Some(err) = result.error {
        return Err(err);
    }
    Ok(result.rows.into_iter().filter_map(|row| row.into_iter().next()).collect())
}

/// List tables in a database
pub fn list_tables(database: &str) -> Result<Vec<String>, String> {
    validate_identifier(database)?;
    let result = execute_query("SHOW TABLES", Some(database))?;
    if let Some(err) = result.error {
        return Err(err);
    }
    Ok(result.rows.into_iter().filter_map(|row| row.into_iter().next()).collect())
}

/// Get table structure
pub fn describe_table(database: &str, table: &str) -> Result<QueryResult, String> {
    validate_identifier(database)?;
    validate_identifier(table)?;
    let sql = format!("DESCRIBE `{}`", escape_identifier(table));
    execute_query(&sql, Some(database))
}

/// Parse MariaDB --batch output (tab-separated, first line = headers)
fn parse_batch_output(output: &str) -> Result<QueryResult, String> {
    let lines: Vec<&str> = output.lines().collect();

    if lines.is_empty() {
        return Ok(QueryResult {
            columns: Vec::new(),
            rows: Vec::new(),
            affected_rows: None,
            error: None,
        });
    }

    // First line is column headers
    let columns: Vec<String> = lines[0].split('\t').map(|s| s.to_string()).collect();

    // Remaining lines are data rows
    let rows: Vec<Vec<String>> = lines[1..]
        .iter()
        .filter(|line| !line.is_empty())
        .map(|line| line.split('\t').map(|s| s.to_string()).collect())
        .collect();

    Ok(QueryResult {
        columns,
        rows,
        affected_rows: None,
        error: None,
    })
}


/// Export a database to SQL dump file
pub fn export_database(database: &str, output_path: &str) -> Result<String, String> {
    validate_identifier(database)?;

    let config = PortkitConfig::load()?;
    let service = config
        .services
        .get("mariadb")
        .ok_or("MariaDB not configured")?;
    let bin_link = service.bin_link.replace('/', "\\");

    // Try mariadb-dump or mysqldump
    let dump_exe = format!("{}\\bin\\mariadb-dump.exe", bin_link);
    let dump_cmd = if std::path::Path::new(&dump_exe).exists() {
        dump_exe
    } else {
        let alt = format!("{}\\bin\\mysqldump.exe", bin_link);
        if std::path::Path::new(&alt).exists() {
            alt
        } else {
            return Err("mariadb-dump/mysqldump not found".to_string());
        }
    };

    let password = mariadb_init::get_password(&service.active_version)?;

    let output = Command::new(&dump_cmd)
        .args([
            "-u",
            "root",
            &format!("-p{}", password),
            "--result-file",
            output_path,
            database,
        ])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| format!("Failed to run dump: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let filtered: String = stderr
            .lines()
            .filter(|l| !l.contains("Using a password"))
            .collect::<Vec<_>>()
            .join("\n");
        if !filtered.trim().is_empty() {
            return Err(format!("Export failed: {}", filtered));
        }
    }

    Ok(format!("Database '{}' exported to {}", database, output_path))
}

/// Import a SQL file into a database
pub fn import_database(database: &str, sql_path: &str) -> Result<String, String> {
    validate_identifier(database)?;

    if !std::path::Path::new(sql_path).exists() {
        return Err(format!("SQL file not found: {}", sql_path));
    }

    let config = PortkitConfig::load()?;
    let service = config
        .services
        .get("mariadb")
        .ok_or("MariaDB not configured")?;
    let password = mariadb_init::get_password(&service.active_version)?;

    let cli = get_mariadb_cli()?;

    // Stream the SQL file directly to mariadb stdin to avoid OOM on large files
    let mut child = Command::new(&cli)
        .args(["-u", "root", &format!("-p{}", password), "-D", database])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .creation_flags(0x08000000)
        .spawn()
        .map_err(|e| format!("Failed to start import: {}", e))?;

    // Stream file to stdin in chunks instead of reading entire file into memory
    if let Some(mut stdin) = child.stdin.take() {
        let mut file = std::fs::File::open(sql_path)
            .map_err(|e| format!("Failed to open SQL file: {}", e))?;
        io::copy(&mut file, &mut stdin)
            .map_err(|e| format!("Failed to stream SQL file to stdin: {}", e))?;
        // stdin is dropped here, closing the pipe
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Import process failed: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let filtered: String = stderr
            .lines()
            .filter(|l| !l.contains("Using a password"))
            .collect::<Vec<_>>()
            .join("\n");
        if !filtered.trim().is_empty() {
            return Err(format!("Import failed: {}", filtered));
        }
    }

    Ok(format!("SQL file imported into '{}'", database))
}
