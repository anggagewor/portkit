/// Tests for the executable path resolution logic in services.rs
/// Verifies that forward slashes in executable paths are handled correctly.
use std::path::Path;

/// Simulates the path resolution logic from start_service
fn resolve_exe_path(bin_link: &str, executable: &str) -> std::path::PathBuf {
    let bin_link_win = bin_link.replace('/', "\\");
    let executable_win = executable.replace('/', "\\");
    Path::new(&bin_link_win).join(&executable_win)
}

#[test]
fn test_exe_path_simple() {
    let path = resolve_exe_path("D:/servers/bin/nginx", "nginx.exe");
    assert_eq!(path, Path::new("D:\\servers\\bin\\nginx\\nginx.exe"));
}

#[test]
fn test_exe_path_with_subdirectory() {
    // MariaDB has executable = "bin/mariadbd.exe"
    let path = resolve_exe_path("D:/servers/bin/mariadb", "bin/mariadbd.exe");
    assert_eq!(path, Path::new("D:\\servers\\bin\\mariadb\\bin\\mariadbd.exe"));
}

#[test]
fn test_exe_path_already_backslash() {
    let path = resolve_exe_path("D:\\servers\\bin\\nginx", "nginx.exe");
    assert_eq!(path, Path::new("D:\\servers\\bin\\nginx\\nginx.exe"));
}

#[test]
fn test_exe_path_mixed_slashes() {
    let path = resolve_exe_path("D:/servers\\bin/nginx", "nginx.exe");
    // After replace('/', "\\"), should be all backslashes
    let expected = Path::new("D:\\servers\\bin\\nginx\\nginx.exe");
    assert_eq!(path, expected);
}

/// Simulates the fallback logic when junction is repaired
fn resolve_target_exe(versions_dir: &str, active_version: &str, executable: &str) -> std::path::PathBuf {
    let executable_win = executable.replace('/', "\\");
    let target_dir = format!("{}\\{}", versions_dir.replace('/', "\\"), active_version);
    Path::new(&target_dir).join(&executable_win)
}

#[test]
fn test_target_exe_nginx() {
    let path = resolve_target_exe("D:/servers/nginx", "nginx-1.30.4", "nginx.exe");
    assert_eq!(path, Path::new("D:\\servers\\nginx\\nginx-1.30.4\\nginx.exe"));
}

#[test]
fn test_target_exe_mariadb() {
    let path = resolve_target_exe("D:/servers/mariadb", "mariadb-12.3.2-winx64", "bin/mariadbd.exe");
    assert_eq!(path, Path::new("D:\\servers\\mariadb\\mariadb-12.3.2-winx64\\bin\\mariadbd.exe"));
}

#[test]
fn test_target_exe_php() {
    let path = resolve_target_exe("D:/servers/php", "php-8.3.33-nts-Win32-vs16-x64", "php-cgi.exe");
    assert_eq!(path, Path::new("D:\\servers\\php\\php-8.3.33-nts-Win32-vs16-x64\\php-cgi.exe"));
}

// ─── base_path comparison tests ────────────────────────────────────

#[test]
fn test_base_path_case_insensitive_match() {
    let stored = "D:/servers";
    let incoming = "d:/servers";
    assert!(stored.eq_ignore_ascii_case(incoming));
}

#[test]
fn test_base_path_case_sensitive_would_fail() {
    let stored = "D:/servers";
    let incoming = "d:/servers";
    // This is what the old code did — would wipe credentials
    assert_ne!(stored, incoming);
    // New code uses eq_ignore_ascii_case
    assert!(stored.eq_ignore_ascii_case(incoming));
}

#[test]
fn test_base_path_different_paths_dont_match() {
    let stored = "D:/servers";
    let incoming = "D:/dev/servers";
    assert!(!stored.eq_ignore_ascii_case(incoming));
}

#[test]
fn test_base_path_trailing_slash_mismatch() {
    // These are technically different — the code normalizes to forward slash without trailing
    let stored = "D:/servers";
    let incoming = "D:/servers/";
    // eq_ignore_ascii_case still compares character-by-character
    assert!(!stored.eq_ignore_ascii_case(incoming));
}

// ─── start_service fallback path resolution tests ──────────────────

/// Simulates the start_service logic:
/// 1. Try exe through junction (bin_link + executable)
/// 2. If not accessible, repair junction then use direct target path
fn resolve_exe_for_start(
    bin_link: &str,
    executable: &str,
    versions_dir: &str,
    active_version: &str,
) -> std::path::PathBuf {
    let bin_link_win = bin_link.replace('/', "\\");
    let executable_win = executable.replace('/', "\\");
    let exe_path = Path::new(&bin_link_win).join(&executable_win);

    if exe_path.exists() {
        // Happy path: junction works, use it
        exe_path
    } else if !active_version.is_empty() {
        // Fallback: use direct target path (bypass junction traversal)
        let target_dir = format!("{}\\{}", versions_dir.replace('/', "\\"), active_version);
        Path::new(&target_dir).join(&executable_win)
    } else {
        exe_path // will fail, but that's the "select a version first" case
    }
}

#[cfg(windows)]
#[test]
fn test_start_service_fallback_to_target_path_nginx() {
    // Scenario: junction was just created but not traversable by this process
    // (the exact bug that produced "Junction created but executable not accessible via junction")
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();

    // Setup: version exists with exe
    let version_dir = base.join("nginx").join("nginx-1.30.4");
    std::fs::create_dir_all(&version_dir).unwrap();
    std::fs::write(version_dir.join("nginx.exe"), "fake_nginx").unwrap();

    // bin/nginx junction does NOT exist yet (simulating freshly-broken state)
    std::fs::create_dir_all(base.join("bin")).unwrap();

    let bin_link = base.join("bin").join("nginx").to_string_lossy().replace('\\', "/");
    let versions_dir = base.join("nginx").to_string_lossy().replace('\\', "/");

    // Before junction creation: exe_path through junction won't exist
    let resolved = resolve_exe_for_start(&bin_link, "nginx.exe", &versions_dir, "nginx-1.30.4");

    // The fallback should resolve directly to the target exe
    assert!(resolved.exists(),
        "Fallback path should point directly to existing exe: {}", resolved.display());
    assert_eq!(
        std::fs::read_to_string(&resolved).unwrap(),
        "fake_nginx"
    );
}

#[cfg(windows)]
#[test]
fn test_start_service_fallback_to_target_path_mariadb() {
    // Same scenario but with mariadb's nested executable (bin/mariadbd.exe)
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();

    let version_dir = base.join("mariadb").join("mariadb-12.3.2-winx64");
    std::fs::create_dir_all(version_dir.join("bin")).unwrap();
    std::fs::write(version_dir.join("bin").join("mariadbd.exe"), "fake_mariadbd").unwrap();

    std::fs::create_dir_all(base.join("bin")).unwrap();

    let bin_link = base.join("bin").join("mariadb").to_string_lossy().replace('\\', "/");
    let versions_dir = base.join("mariadb").to_string_lossy().replace('\\', "/");

    let resolved = resolve_exe_for_start(&bin_link, "bin/mariadbd.exe", &versions_dir, "mariadb-12.3.2-winx64");

    assert!(resolved.exists(),
        "Fallback path for mariadb should resolve: {}", resolved.display());
    assert_eq!(
        std::fs::read_to_string(&resolved).unwrap(),
        "fake_mariadbd"
    );
}

#[cfg(windows)]
#[test]
fn test_start_service_uses_junction_when_accessible() {
    // When junction IS working, should use the junction path (happy path)
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();

    let version_dir = base.join("nginx").join("nginx-1.30.4");
    std::fs::create_dir_all(&version_dir).unwrap();
    std::fs::write(version_dir.join("nginx.exe"), "real_nginx").unwrap();

    std::fs::create_dir_all(base.join("bin")).unwrap();

    // Create the junction
    let junction_path = base.join("bin").join("nginx");
    let output = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J",
            &junction_path.to_string_lossy(),
            &version_dir.to_string_lossy()])
        .output()
        .unwrap();
    assert!(output.status.success(), "mklink failed");

    let bin_link = junction_path.to_string_lossy().replace('\\', "/");
    let versions_dir = base.join("nginx").to_string_lossy().replace('\\', "/");

    let resolved = resolve_exe_for_start(&bin_link, "nginx.exe", &versions_dir, "nginx-1.30.4");

    // Should use the junction path (not the fallback)
    let resolved_str = resolved.to_string_lossy().to_string();
    assert!(resolved_str.contains("bin\\nginx") || resolved_str.contains("bin/nginx"),
        "Should use junction path when accessible: {}", resolved_str);
    assert!(resolved.exists());
}

#[test]
fn test_start_service_no_active_version_returns_junction_path() {
    // When active_version is empty, should return the junction path (which won't exist)
    // This triggers the "Select a version first" error in real code
    let resolved = resolve_exe_for_start(
        "C:/portkit_test_nonexistent_xyz/bin/nginx",
        "nginx.exe",
        "C:/portkit_test_nonexistent_xyz/nginx",
        "", // no active version
    );

    // Should return the junction-based path (which doesn't exist)
    let path_str = resolved.to_string_lossy().to_string();
    assert!(path_str.contains("bin\\nginx\\nginx.exe"));
    assert!(!resolved.exists()); // won't exist, triggering error in real code
}


// ─── Nginx prefix path tests ───────────────────────────────────────

/// Simulates the nginx -p prefix resolution logic from start_service.
/// The prefix MUST be the parent directory of the resolved exe,
/// so nginx can find conf/nginx.conf relative to it.
fn resolve_nginx_prefix(resolved_exe: &Path) -> String {
    resolved_exe.parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[test]
fn test_nginx_prefix_from_junction_path() {
    // Happy path: exe resolved through junction
    let exe = Path::new(r"D:\servers\bin\nginx\nginx.exe");
    let prefix = resolve_nginx_prefix(exe);
    assert_eq!(prefix, r"D:\servers\bin\nginx");
}

#[test]
fn test_nginx_prefix_from_target_path() {
    // Fallback path: exe resolved directly from version folder
    let exe = Path::new(r"D:\servers\nginx\nginx-1.30.4\nginx.exe");
    let prefix = resolve_nginx_prefix(exe);
    assert_eq!(prefix, r"D:\servers\nginx\nginx-1.30.4");
}

#[test]
fn test_nginx_prefix_matches_exe_parent() {
    // The prefix must ALWAYS be the parent of the exe, regardless of which path was used
    let cases = vec![
        (r"D:\servers\bin\nginx\nginx.exe", r"D:\servers\bin\nginx"),
        (r"D:\servers\nginx\nginx-1.30.4\nginx.exe", r"D:\servers\nginx\nginx-1.30.4"),
        (r"C:\custom\path\nginx.exe", r"C:\custom\path"),
    ];

    for (exe_path, expected_prefix) in cases {
        let exe = Path::new(exe_path);
        let prefix = resolve_nginx_prefix(exe);
        assert_eq!(prefix, expected_prefix,
            "Prefix for '{}' should be '{}'", exe_path, expected_prefix);
    }
}

#[cfg(windows)]
#[test]
fn test_nginx_prefix_has_conf_directory() {
    // When using target path directly, the conf/ dir must exist there
    let tmp = tempfile::tempdir().unwrap();
    let version_dir = tmp.path().join("nginx-1.30.4");
    std::fs::create_dir_all(version_dir.join("conf")).unwrap();
    std::fs::write(version_dir.join("conf").join("nginx.conf"), "# empty").unwrap();
    std::fs::write(version_dir.join("nginx.exe"), "fake").unwrap();

    let exe = version_dir.join("nginx.exe");
    let prefix = resolve_nginx_prefix(&exe);

    // Verify conf/nginx.conf exists relative to prefix
    let conf_path = Path::new(&prefix).join("conf").join("nginx.conf");
    assert!(conf_path.exists(),
        "nginx.conf must be accessible at {}", conf_path.display());
}
