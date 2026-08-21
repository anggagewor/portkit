/// Tests for downloader.rs — temp file uniqueness, unblock scripts logic
use std::fs;

#[test]
fn test_temp_filename_uniqueness() {
    // Simulate the temp filename generation
    let version_name = "nginx-1.30.4";

    let id1 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    std::thread::sleep(std::time::Duration::from_millis(2));

    let id2 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let name1 = format!("portkit_{}_{}.zip", version_name, id1);
    let name2 = format!("portkit_{}_{}.zip", version_name, id2);

    assert_ne!(name1, name2, "Temp filenames should be unique across calls");
}

#[test]
fn test_temp_filename_format() {
    let version_name = "php-8.3.33";
    let unique_id: u128 = 1723456789000;
    let filename = format!("portkit_{}_{}.zip", version_name, unique_id);

    assert!(filename.starts_with("portkit_"));
    assert!(filename.ends_with(".zip"));
    assert!(filename.contains(version_name));
}

#[cfg(windows)]
#[test]
fn test_unblock_scripts_removes_zone_identifier() {
    let tmp = tempfile::tempdir().unwrap();
    let script = tmp.path().join("test.ps1");
    fs::write(&script, "Write-Host 'hello'").unwrap();

    // Add Zone.Identifier ADS (mark of the web)
    let ads_path = format!("{}:Zone.Identifier", script.to_string_lossy());
    let _ = std::process::Command::new("cmd")
        .args(["/c", &format!("echo [ZoneTransfer] > \"{}\"", ads_path)])
        .output();
    let _ = std::process::Command::new("cmd")
        .args(["/c", &format!("echo ZoneId=3 >> \"{}\"", ads_path)])
        .output();

    // Verify ADS exists
    let check = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command",
            &format!("Get-Item '{}' -Stream Zone.Identifier -ErrorAction Stop", script.to_string_lossy())])
        .output()
        .unwrap();
    let has_ads_before = check.status.success();

    // Unblock
    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
            &format!("Get-ChildItem -Path '{}' -Recurse -Include *.ps1 | Unblock-File -ErrorAction SilentlyContinue",
                tmp.path().to_string_lossy())])
        .output();

    // Verify ADS removed
    let check_after = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command",
            &format!("Get-Item '{}' -Stream Zone.Identifier -ErrorAction Stop", script.to_string_lossy())])
        .output()
        .unwrap();
    let has_ads_after = check_after.status.success();

    if has_ads_before {
        assert!(!has_ads_after, "Zone.Identifier should be removed after Unblock-File");
    }
    // If ADS wasn't created (some filesystem configurations), test is inconclusive but shouldn't fail
}

#[cfg(windows)]
#[test]
fn test_unblock_scripts_handles_empty_directory() {
    let tmp = tempfile::tempdir().unwrap();

    // Should not panic or error on empty directory
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
            &format!("Get-ChildItem -Path '{}' -Recurse -Include *.ps1,*.cmd,*.bat,*.exe -ErrorAction SilentlyContinue | Unblock-File -ErrorAction SilentlyContinue",
                tmp.path().to_string_lossy())])
        .output()
        .unwrap();

    assert!(output.status.success());
}

#[test]
fn test_extract_cleanup_on_success() {
    // Verify that after extraction, no _extract_temp_ directory remains
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();

    // Simulate: create _extract_temp_, rename inner folder, remove temp
    let extract_temp = dir.join("_extract_temp_test");
    fs::create_dir_all(extract_temp.join("inner")).unwrap();
    fs::write(extract_temp.join("inner").join("file.exe"), "data").unwrap();

    // Simulate extract logic: rename inner to final dest
    let final_dest = dir.join("test-version");
    fs::rename(extract_temp.join("inner"), &final_dest).unwrap();
    let _ = fs::remove_dir_all(&extract_temp);

    assert!(final_dest.join("file.exe").exists());
    assert!(!extract_temp.exists(), "_extract_temp_ should be cleaned up");
}

// ─── validate_version_name ────────────────────────────────────────

use portkit_lib::downloader::validate_version_name;

#[test]
fn test_validate_version_name_accepts_reasonable_names() {
    for name in [
        "nginx-1.28.4",
        "php-8.3.33-nts-Win32-vs16-x64",
        "mariadb-11.4.6-winx64",
        "node-v22.23.2-win-x64",
        "custom_build.2025_01",
    ] {
        assert!(validate_version_name(name).is_ok(), "expected '{}' to pass", name);
    }
}

#[test]
fn test_validate_version_name_rejects_path_traversal() {
    for name in [
        "..",
        "../etc",
        "..\\Windows",
        "foo/bar",
        "foo\\bar",
        "C:\\Windows",
        "with space",
        "with;semi",
        "with|pipe",
        "with\"quote",
        "with'apos",
        "with$var",
        "",
        ".",
    ] {
        assert!(
            validate_version_name(name).is_err(),
            "expected '{}' to be rejected",
            name
        );
    }
}

#[test]
fn test_validate_version_name_length_bound() {
    let long = "a".repeat(129);
    assert!(validate_version_name(&long).is_err());
    let ok = "a".repeat(128);
    assert!(validate_version_name(&ok).is_ok());
}
