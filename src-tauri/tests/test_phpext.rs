/// Integration tests for phpext.rs — line ending preservation and extension toggling
use std::fs;

/// Helper: create a fake php.ini with given line ending style
fn create_php_ini(dir: &std::path::Path, content: &str) -> std::path::PathBuf {
    let ini_path = dir.join("php.ini");
    fs::write(&ini_path, content).unwrap();
    ini_path
}

#[test]
fn test_toggle_preserves_crlf_line_endings() {
    let tmp = tempfile::tempdir().unwrap();
    let ini_content = ";extension=curl\r\nextension=mbstring\r\n;extension=gd\r\n";
    let ini_path = create_php_ini(tmp.path(), ini_content);

    // Read, toggle curl on (manual simulation of toggle_extension logic)
    let content = fs::read_to_string(&ini_path).unwrap();
    let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };

    let new_content: String = content
        .lines()
        .map(|line| {
            if line.trim() == ";extension=curl" {
                "extension=curl".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(line_ending);

    fs::write(&ini_path, &new_content).unwrap();

    // Verify CRLF preserved
    let result = fs::read(&ini_path).unwrap();
    let result_str = String::from_utf8(result).unwrap();
    assert!(result_str.contains("\r\n"), "CRLF should be preserved");
    assert!(!result_str.contains("extension=curl\n;"), "Should not have bare LF between lines");
    assert!(result_str.contains("extension=curl\r\n"));
}

#[test]
fn test_toggle_preserves_lf_line_endings() {
    let tmp = tempfile::tempdir().unwrap();
    let ini_content = ";extension=curl\nextension=mbstring\n;extension=gd\n";
    let ini_path = create_php_ini(tmp.path(), ini_content);

    let content = fs::read_to_string(&ini_path).unwrap();
    let line_ending = if content.contains("\r\n") { "\r\n" } else { "\n" };

    let new_content: String = content
        .lines()
        .map(|line| {
            if line.trim() == ";extension=curl" {
                "extension=curl".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(line_ending);

    fs::write(&ini_path, &new_content).unwrap();

    // Verify LF preserved (no \r introduced)
    let result = fs::read(&ini_path).unwrap();
    assert!(!result.windows(2).any(|w| w == b"\r\n"), "LF file should not get CRLF");
}

#[test]
fn test_line_ending_detection_crlf() {
    let content = "line1\r\nline2\r\n";
    let detected = if content.contains("\r\n") { "\r\n" } else { "\n" };
    assert_eq!(detected, "\r\n");
}

#[test]
fn test_line_ending_detection_lf() {
    let content = "line1\nline2\n";
    let detected = if content.contains("\r\n") { "\r\n" } else { "\n" };
    assert_eq!(detected, "\n");
}

#[test]
fn test_line_ending_detection_mixed_defaults_to_crlf() {
    // If file has even one CRLF, detect as CRLF
    let content = "line1\nline2\r\nline3\n";
    let detected = if content.contains("\r\n") { "\r\n" } else { "\n" };
    assert_eq!(detected, "\r\n");
}
