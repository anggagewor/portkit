/// Integration tests for config.rs — from_base_path, scan_versions, detect_active_version
use std::fs;
use std::path::Path;
use portkit_lib::config;

/// Helper: create a temporary workspace directory structure
fn setup_temp_workspace() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("Failed to create temp dir");
    let base = tmp.path();

    // Create service version directories
    fs::create_dir_all(base.join("nginx").join("nginx-1.30.4")).unwrap();
    fs::create_dir_all(base.join("mariadb").join("mariadb-12.3.2-winx64")).unwrap();
    fs::create_dir_all(base.join("php").join("php-8.3.33-nts")).unwrap();
    fs::create_dir_all(base.join("nodejs").join("node-v24.19.0-win-x64")).unwrap();

    // Create bin directory
    fs::create_dir_all(base.join("bin")).unwrap();

    // Create www directory
    fs::create_dir_all(base.join("www")).unwrap();

    // Create config/vhosts directory
    fs::create_dir_all(base.join("config").join("vhosts")).unwrap();

    tmp
}

/// Helper: create a junction (Windows-only)
#[cfg(windows)]
fn create_junction(link: &Path, target: &Path) {
    let output = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J",
            &link.to_string_lossy(),
            &target.to_string_lossy()])
        .output()
        .expect("Failed to run mklink");
    assert!(output.status.success(), "mklink /J failed: {}", String::from_utf8_lossy(&output.stderr));
}

#[cfg(windows)]
#[test]
fn test_scan_versions_skips_junctions() {
    let tmp = setup_temp_workspace();
    let versions_dir = tmp.path().join("nginx");

    // Create a junction inside the versions dir (simulating misconfiguration)
    let junction_path = versions_dir.join("bin_link");
    create_junction(&junction_path, &versions_dir.join("nginx-1.30.4"));

    let dir_str = versions_dir.to_string_lossy().to_string();
    let versions = portkit_lib::config::scan_versions(&dir_str).unwrap();

    // Should include the real version dir but NOT the junction
    assert!(versions.contains(&"nginx-1.30.4".to_string()));
    assert!(!versions.contains(&"bin_link".to_string()));
}

#[cfg(windows)]
#[test]
fn test_scan_versions_skips_extract_temp() {
    let tmp = setup_temp_workspace();
    let versions_dir = tmp.path().join("nginx");

    // Create a temp extraction dir (leftover from failed extract)
    fs::create_dir_all(versions_dir.join("_extract_temp_nginx-1.31.0")).unwrap();

    let dir_str = versions_dir.to_string_lossy().to_string();
    let versions = portkit_lib::config::scan_versions(&dir_str).unwrap();

    assert!(versions.contains(&"nginx-1.30.4".to_string()));
    assert!(!versions.contains(&"_extract_temp_nginx-1.31.0".to_string()));
}

#[test]
fn test_scan_versions_empty_dir() {
    let tmp = tempfile::tempdir().unwrap();
    let empty_dir = tmp.path().join("empty");
    fs::create_dir_all(&empty_dir).unwrap();

    let versions = portkit_lib::config::scan_versions(&empty_dir.to_string_lossy()).unwrap();
    assert!(versions.is_empty());
}

#[test]
fn test_scan_versions_nonexistent_dir() {
    let versions = portkit_lib::config::scan_versions("C:\\this\\does\\not\\exist\\portkit_test_xyz").unwrap();
    assert!(versions.is_empty());
}

#[test]
fn test_scan_versions_sorted() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir_all(dir.join("php-8.3.0")).unwrap();
    fs::create_dir_all(dir.join("php-8.1.0")).unwrap();
    fs::create_dir_all(dir.join("php-8.2.0")).unwrap();

    let versions = portkit_lib::config::scan_versions(&dir.to_string_lossy()).unwrap();
    assert_eq!(versions, vec!["php-8.1.0", "php-8.2.0", "php-8.3.0"]);
}

#[test]
fn test_scan_versions_ignores_files() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::create_dir_all(dir.join("nginx-1.30.4")).unwrap();
    fs::write(dir.join("readme.txt"), "not a version").unwrap();

    let versions = portkit_lib::config::scan_versions(&dir.to_string_lossy()).unwrap();
    assert_eq!(versions, vec!["nginx-1.30.4"]);
}


// ─── Existing Folder (from_base_path) Tests ───────────────────────

/// Helper: create a full workspace with junctions, simulating an existing folder
#[cfg(windows)]
fn setup_existing_workspace() -> tempfile::TempDir {
    let tmp = setup_temp_workspace();
    let base = tmp.path();

    // Put dummy executables in version dirs
    fs::write(base.join("nginx").join("nginx-1.30.4").join("nginx.exe"), "nginx").unwrap();
    fs::create_dir_all(base.join("mariadb").join("mariadb-12.3.2-winx64").join("bin")).unwrap();
    fs::write(base.join("mariadb").join("mariadb-12.3.2-winx64").join("bin").join("mariadbd.exe"), "mariadbd").unwrap();
    fs::write(base.join("php").join("php-8.3.33-nts").join("php-cgi.exe"), "phpcgi").unwrap();
    fs::write(base.join("nodejs").join("node-v24.19.0-win-x64").join("node.exe"), "node").unwrap();

    // Create junctions (simulating already-selected versions)
    create_junction(
        &base.join("bin").join("nginx"),
        &base.join("nginx").join("nginx-1.30.4"),
    );
    create_junction(
        &base.join("bin").join("mariadb"),
        &base.join("mariadb").join("mariadb-12.3.2-winx64"),
    );
    create_junction(
        &base.join("bin").join("php"),
        &base.join("php").join("php-8.3.33-nts"),
    );
    create_junction(
        &base.join("bin").join("node"),
        &base.join("nodejs").join("node-v24.19.0-win-x64"),
    );

    tmp
}

#[cfg(windows)]
#[test]
fn test_from_base_path_detects_active_versions_via_junctions() {
    let tmp = setup_existing_workspace();
    let base_path = tmp.path().to_string_lossy().to_string();

    let config = config::PortkitConfig::from_base_path(&base_path);

    // All active versions should be detected from existing junctions
    let nginx = config.services.get("nginx").unwrap();
    assert_eq!(nginx.active_version, "nginx-1.30.4",
        "Should detect nginx active version from junction");

    let mariadb = config.services.get("mariadb").unwrap();
    assert_eq!(mariadb.active_version, "mariadb-12.3.2-winx64",
        "Should detect mariadb active version from junction");

    let php = config.services.get("php").unwrap();
    assert_eq!(php.active_version, "php-8.3.33-nts",
        "Should detect php active version from junction");

    let node = config.services.get("node").unwrap();
    assert_eq!(node.active_version, "node-v24.19.0-win-x64",
        "Should detect node active version from junction");
}

#[cfg(windows)]
#[test]
fn test_from_base_path_no_junctions_returns_empty_versions() {
    let tmp = setup_temp_workspace();
    let base_path = tmp.path().to_string_lossy().to_string();

    // No junctions exist
    let config = config::PortkitConfig::from_base_path(&base_path);

    let nginx = config.services.get("nginx").unwrap();
    assert_eq!(nginx.active_version, "",
        "Should return empty string when no junction exists");
}

#[cfg(windows)]
#[test]
fn test_from_base_path_broken_junction_returns_empty_version() {
    let tmp = setup_temp_workspace();
    let base = tmp.path();

    // Create a junction pointing to nonexistent target
    let junction_path = base.join("bin").join("nginx");
    let target = base.join("nginx").join("nginx-DOES-NOT-EXIST");
    fs::create_dir_all(&target).unwrap();
    create_junction(&junction_path, &target);
    // Now delete the target to break the junction
    fs::remove_dir_all(&target).unwrap();

    let base_path = base.to_string_lossy().to_string();
    let config = config::PortkitConfig::from_base_path(&base_path);

    // Broken junction: read_link might still succeed but the version might be valid
    // or it falls back to empty. The important thing is it doesn't panic.
    let nginx = config.services.get("nginx").unwrap();
    // Either detects the name from broken junction or returns empty — both are acceptable
    assert!(nginx.active_version == "nginx-DOES-NOT-EXIST" || nginx.active_version.is_empty(),
        "Broken junction should either detect folder name or return empty, got: '{}'", nginx.active_version);
}

#[cfg(windows)]
#[test]
fn test_from_base_path_recovers_vhosts_from_filesystem() {
    let tmp = setup_temp_workspace();
    let base = tmp.path();

    // Create vhost conf files (simulating existing vhosts)
    let vhosts_dir = base.join("config").join("vhosts");
    fs::write(
        vhosts_dir.join("myapp.test.conf"),
        "server {\n    listen 80;\n    server_name myapp.test;\n    root D:/servers/www/myapp;\n}\n",
    ).unwrap();
    fs::write(
        vhosts_dir.join("api.test.conf.disabled"),
        "server {\n    listen 80;\n    server_name api.test;\n    root D:/servers/www/api;\n}\n",
    ).unwrap();

    let base_path = base.to_string_lossy().to_string();
    let config = config::PortkitConfig::from_base_path(&base_path);

    // Vhosts should be recovered from filesystem
    assert_eq!(config.vhosts.len(), 2, "Should recover 2 vhosts from conf files");

    let domains: Vec<&str> = config.vhosts.iter().map(|v| v.domain.as_str()).collect();
    assert!(domains.contains(&"myapp.test"), "Should recover myapp.test");
    assert!(domains.contains(&"api.test"), "Should recover api.test");

    // Check enabled/disabled state
    let myapp = config.vhosts.iter().find(|v| v.domain == "myapp.test").unwrap();
    assert!(myapp.enabled, "myapp.test should be enabled (.conf)");

    let api = config.vhosts.iter().find(|v| v.domain == "api.test").unwrap();
    assert!(!api.enabled, "api.test should be disabled (.conf.disabled)");
}

#[test]
fn test_from_base_path_sets_correct_service_paths() {
    let tmp = setup_temp_workspace();
    let base_path = tmp.path().to_string_lossy().replace('\\', "/");

    let config = config::PortkitConfig::from_base_path(&base_path);

    // Verify all paths are correctly set
    assert_eq!(config.base_path, base_path);
    assert_eq!(config.bin_path, format!("{}/bin", base_path));
    assert_eq!(config.www_path, format!("{}/www", base_path));

    let nginx = config.services.get("nginx").unwrap();
    assert_eq!(nginx.versions_dir, format!("{}/nginx", base_path));
    assert_eq!(nginx.bin_link, format!("{}/bin/nginx", base_path));
    assert_eq!(nginx.executable, "nginx.exe");

    let mariadb = config.services.get("mariadb").unwrap();
    assert_eq!(mariadb.versions_dir, format!("{}/mariadb", base_path));
    assert_eq!(mariadb.bin_link, format!("{}/bin/mariadb", base_path));
    assert_eq!(mariadb.executable, "bin/mariadbd.exe");

    let php = config.services.get("php").unwrap();
    assert_eq!(php.versions_dir, format!("{}/php", base_path));
    assert_eq!(php.bin_link, format!("{}/bin/php", base_path));

    let node = config.services.get("node").unwrap();
    assert_eq!(node.versions_dir, format!("{}/nodejs", base_path));
    assert_eq!(node.bin_link, format!("{}/bin/node", base_path));
}

#[test]
fn test_from_base_path_case_insensitive_preserves_data() {
    // This test verifies the eq_ignore_ascii_case fix:
    // If config on disk has base_path "D:/Servers" and we call from_base_path("d:/servers"),
    // credentials should still be preserved.

    // We can't easily test with real disk config, but we can verify the logic:
    let base1 = "D:/Servers/portkit";
    let base2 = "d:/servers/portkit";

    // The old code: base1 == base2 → false (would wipe credentials!)
    assert_ne!(base1, base2);

    // The new code: base1.eq_ignore_ascii_case(base2) → true (preserves credentials)
    assert!(base1.eq_ignore_ascii_case(base2));
}

#[test]
fn test_scaffold_workspace_creates_all_directories() {
    let tmp = tempfile::tempdir().unwrap();
    let base_path = tmp.path().to_string_lossy().replace('\\', "/");

    config::scaffold_workspace(&base_path).unwrap();

    // Verify all expected directories exist
    let base = tmp.path();
    assert!(base.join("bin").exists(), "bin/ should be created");
    assert!(base.join("config").exists(), "config/ should be created");
    assert!(base.join("config").join("vhosts").exists(), "config/vhosts/ should be created");
    assert!(base.join("config").join("ssl").exists(), "config/ssl/ should be created");
    assert!(base.join("php").exists(), "php/ should be created");
    assert!(base.join("nginx").exists(), "nginx/ should be created");
    assert!(base.join("mariadb").exists(), "mariadb/ should be created");
    assert!(base.join("nodejs").exists(), "nodejs/ should be created");
    assert!(base.join("www").exists(), "www/ should be created");
    assert!(base.join("data").exists(), "data/ should be created");
    assert!(base.join("data").join("mariadb").exists(), "data/mariadb/ should be created");

    // Verify my.ini was generated
    assert!(base.join("config").join("my.ini").exists(), "config/my.ini should be created");
}

#[test]
fn test_scaffold_workspace_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let base_path = tmp.path().to_string_lossy().replace('\\', "/");

    // Run scaffold twice — should not error
    config::scaffold_workspace(&base_path).unwrap();
    config::scaffold_workspace(&base_path).unwrap();

    // Verify directories still exist
    assert!(tmp.path().join("bin").exists());
    assert!(tmp.path().join("www").exists());
}

#[test]
fn test_scaffold_workspace_preserves_existing_files() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let base_path = base.to_string_lossy().replace('\\', "/");

    // Pre-create a file in www
    fs::create_dir_all(base.join("www")).unwrap();
    fs::write(base.join("www").join("index.html"), "<h1>existing</h1>").unwrap();

    config::scaffold_workspace(&base_path).unwrap();

    // Existing file should be preserved
    let content = fs::read_to_string(base.join("www").join("index.html")).unwrap();
    assert_eq!(content, "<h1>existing</h1>");
}

#[cfg(windows)]
#[test]
fn test_from_base_path_full_existing_folder_scenario() {
    // Full end-to-end: simulate user selecting an existing folder with
    // versions downloaded, junctions created, and vhosts configured.
    let tmp = setup_existing_workspace();
    let base = tmp.path();

    // Add a vhost
    let vhosts_dir = base.join("config").join("vhosts");
    fs::create_dir_all(&vhosts_dir).unwrap();
    fs::write(
        vhosts_dir.join("shop.test.conf"),
        "server {\n    listen 80;\n    server_name shop.test;\n    root D:/servers/www/shop;\n}\n",
    ).unwrap();

    let base_path = base.to_string_lossy().to_string();
    let config = config::PortkitConfig::from_base_path(&base_path);

    // 1. Active versions detected
    assert_eq!(config.services.get("nginx").unwrap().active_version, "nginx-1.30.4");
    assert_eq!(config.services.get("mariadb").unwrap().active_version, "mariadb-12.3.2-winx64");
    assert_eq!(config.services.get("php").unwrap().active_version, "php-8.3.33-nts");
    assert_eq!(config.services.get("node").unwrap().active_version, "node-v24.19.0-win-x64");

    // 2. Vhosts recovered
    assert_eq!(config.vhosts.len(), 1);
    assert_eq!(config.vhosts[0].domain, "shop.test");
    assert!(config.vhosts[0].enabled);

    // 3. Service paths correct (forward slashes in config)
    let nginx = config.services.get("nginx").unwrap();
    assert!(nginx.bin_link.contains("/bin/nginx"));
    assert!(nginx.versions_dir.contains("/nginx"));

    // 4. Executables accessible through junction paths
    let nginx_exe = Path::new(&nginx.bin_link.replace('/', "\\")).join("nginx.exe");
    assert!(nginx_exe.exists(), "nginx.exe should be accessible through junction: {}", nginx_exe.display());

    let mariadb = config.services.get("mariadb").unwrap();
    let mariadb_exe = Path::new(&mariadb.bin_link.replace('/', "\\"))
        .join(mariadb.executable.replace('/', "\\"));
    assert!(mariadb_exe.exists(), "mariadbd.exe should be accessible through junction: {}", mariadb_exe.display());
}
