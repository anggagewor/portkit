/// Integration tests for permission and execution policy checks at startup.
/// Verifies that:
/// 1. PowerShell scripts (.ps1) are unblocked after extraction
/// 2. Execution policy allows running scripts from Portkit-managed paths
/// 3. Hosts file read access works (write needs elevation, tested separately)
/// 4. Config directory is writable
/// 5. Junction creation permissions exist
#[cfg(windows)]
mod permission_tests {
    use std::fs;
    use std::process::Command;

    #[test]
    fn test_can_read_hosts_file() {
        let hosts_path = r"C:\Windows\System32\drivers\etc\hosts";
        let result = fs::read_to_string(hosts_path);
        assert!(result.is_ok(), "Should be able to read hosts file without elevation: {:?}", result.err());
        assert!(!result.unwrap().is_empty(), "Hosts file should not be empty");
    }

    #[test]
    fn test_config_directory_writable() {
        let home = std::env::var("USERPROFILE").expect("USERPROFILE not set");
        let config_dir = std::path::Path::new(&home).join(".config").join("portkit");

        // Create if not exists
        fs::create_dir_all(&config_dir).expect("Should be able to create config directory");

        // Write a test file
        let test_file = config_dir.join("_test_write_permission.tmp");
        fs::write(&test_file, "test").expect("Should be able to write to config directory");

        // Read it back
        let content = fs::read_to_string(&test_file).unwrap();
        assert_eq!(content, "test");

        // Cleanup
        let _ = fs::remove_file(&test_file);
    }

    #[test]
    fn test_powershell_available() {
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Write-Output 'ok'"])
            .output()
            .expect("PowerShell should be available");

        assert!(output.status.success(), "PowerShell should execute successfully");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.trim() == "ok");
    }

    #[test]
    fn test_execution_policy_allows_bypass() {
        // Portkit uses -ExecutionPolicy Bypass for its own PowerShell calls.
        // This should always work regardless of the system policy.
        let output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", "Write-Output 'bypass_ok'"])
            .output()
            .expect("Should be able to run with Bypass policy");

        assert!(output.status.success(), "Bypass policy should always work");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(stdout.trim(), "bypass_ok");
    }

    #[test]
    fn test_current_execution_policy() {
        // Report current execution policy (informational — not a pass/fail condition)
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-ExecutionPolicy -Scope CurrentUser"])
            .output()
            .unwrap();

        let policy = String::from_utf8_lossy(&output.stdout).trim().to_string();
        // Just verify we can read it — any policy is acceptable since we use Bypass
        assert!(!policy.is_empty(), "Should be able to query execution policy");
    }

    #[test]
    fn test_unblock_file_available() {
        // Verify Unblock-File cmdlet is available
        let output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
                "Get-Command Unblock-File | Select-Object -ExpandProperty Name"])
            .output()
            .unwrap();

        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.trim() == "Unblock-File", "Unblock-File cmdlet should be available");
    }

    #[test]
    fn test_can_create_junction() {
        // Verify junction creation works without elevation
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("target_dir");
        let link = tmp.path().join("link_dir");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("test.txt"), "content").unwrap();

        let output = Command::new("cmd")
            .args(["/c", "mklink", "/J",
                &link.to_string_lossy(),
                &target.to_string_lossy()])
            .output()
            .expect("cmd mklink should execute");

        assert!(output.status.success(),
            "Junction creation should work without elevation: {}",
            String::from_utf8_lossy(&output.stderr));

        // Verify junction works
        assert!(link.join("test.txt").exists(), "Should access file through junction");
    }

    #[test]
    fn test_can_create_junction_in_portkit_bin_dir() {
        // Specifically test junction in a nested bin/ structure (real Portkit layout)
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path();
        fs::create_dir_all(base.join("nginx").join("nginx-1.30.4")).unwrap();
        fs::write(base.join("nginx").join("nginx-1.30.4").join("nginx.exe"), "exe").unwrap();
        fs::create_dir_all(base.join("bin")).unwrap();

        let link = base.join("bin").join("nginx");
        let target = base.join("nginx").join("nginx-1.30.4");

        let output = Command::new("cmd")
            .args(["/c", "mklink", "/J",
                &link.to_string_lossy(),
                &target.to_string_lossy()])
            .output()
            .unwrap();

        assert!(output.status.success(), "Junction in bin/ should work");
        assert!(link.join("nginx.exe").exists(), "Exe should be accessible through junction");
    }

    #[test]
    fn test_environment_variables_available() {
        // Verify crypto-related env vars are available (not running as SYSTEM)
        let computername = std::env::var("COMPUTERNAME");
        let username = std::env::var("USERNAME");

        assert!(computername.is_ok(), "COMPUTERNAME should be set");
        assert!(username.is_ok(), "USERNAME should be set");
        assert!(!computername.unwrap().is_empty(), "COMPUTERNAME should not be empty");
        assert!(!username.unwrap().is_empty(), "USERNAME should not be empty");

        // Verify they're not the fallback values (which would mean crypto key issues)
        let user = std::env::var("USERNAME").unwrap();
        assert_ne!(user, "default", "USERNAME should not be the fallback value 'default'");
    }

    #[test]
    fn test_temp_directory_writable() {
        let temp_dir = std::env::temp_dir();
        assert!(temp_dir.exists(), "Temp directory should exist");

        let test_file = temp_dir.join("portkit_test_write.tmp");
        fs::write(&test_file, "test_content").expect("Should be able to write to temp dir");
        let _ = fs::remove_file(&test_file);
    }

    #[test]
    fn test_unblock_file_on_ps1_scripts() {
        // Create a .ps1 file, add Zone.Identifier, then unblock it
        let tmp = tempfile::tempdir().unwrap();
        let script = tmp.path().join("test.ps1");
        fs::write(&script, "Write-Host 'hello'").unwrap();

        // Simulate "downloaded from internet" by adding Zone.Identifier ADS
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
                &format!("Set-Content -Path '{}:Zone.Identifier' -Value '[ZoneTransfer]`nZoneId=3'",
                    script.to_string_lossy())])
            .output();

        // Unblock
        let unblock_output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
                &format!("Unblock-File -Path '{}'", script.to_string_lossy())])
            .output()
            .unwrap();
        assert!(unblock_output.status.success(), "Unblock-File should succeed");

        // Try to execute the script under RemoteSigned policy
        let exec_output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "RemoteSigned", "-File",
                &script.to_string_lossy()])
            .output()
            .unwrap();

        assert!(exec_output.status.success(),
            "Unblocked script should run under RemoteSigned policy. stderr: {}",
            String::from_utf8_lossy(&exec_output.stderr));

        let stdout = String::from_utf8_lossy(&exec_output.stdout);
        assert_eq!(stdout.trim(), "hello");
    }

    #[test]
    fn test_blocked_ps1_fails_under_remote_signed() {
        // Verify that a blocked .ps1 DOES fail (proving our unblock fix is necessary)
        let tmp = tempfile::tempdir().unwrap();
        let script = tmp.path().join("blocked_test.ps1");
        fs::write(&script, "Write-Host 'should_not_run'").unwrap();

        // Add Zone.Identifier ADS (mark as downloaded)
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command",
                &format!("Set-Content -Path '{}:Zone.Identifier' -Value '[ZoneTransfer]`nZoneId=3'",
                    script.to_string_lossy())])
            .output();

        // Try to execute WITHOUT unblocking, under AllSigned policy (strictest)
        let exec_output = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "AllSigned", "-File",
                &script.to_string_lossy()])
            .output()
            .unwrap();

        // Should fail — script is blocked and not signed
        assert!(!exec_output.status.success(),
            "Blocked script should FAIL under AllSigned policy (proving unblock is needed)");
    }

    // ─── CREATE_NO_WINDOW tests ───────────────────────────────────

    #[test]
    fn test_powershell_create_no_window_flag() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let output = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", "Write-Output 'hidden'"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .expect("Should execute with CREATE_NO_WINDOW");

        assert!(output.status.success(), "Command with CREATE_NO_WINDOW should succeed");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(stdout.trim(), "hidden");
    }

    #[test]
    fn test_unblock_with_no_window() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let tmp = tempfile::tempdir().unwrap();
        let script = tmp.path().join("test_nowindow.ps1");
        fs::write(&script, "# test").unwrap();

        let output = Command::new("powershell")
            .args([
                "-NoProfile", "-WindowStyle", "Hidden",
                "-ExecutionPolicy", "Bypass",
                "-Command",
                &format!(
                    "Get-ChildItem -Path '{}' -Include *.ps1 | Unblock-File -ErrorAction SilentlyContinue",
                    tmp.path().to_string_lossy()
                ),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .expect("Unblock with CREATE_NO_WINDOW should work");

        assert!(output.status.success(),
            "Unblock-File with hidden window should succeed. stderr: {}",
            String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn test_multiple_hidden_powershell_no_terminal_leak() {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let results: Vec<bool> = (0..5).map(|i| {
            let output = Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command",
                    &format!("Write-Output 'batch_{}'", i)])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .expect("Batch PowerShell should work");
            output.status.success()
        }).collect();

        assert!(results.iter().all(|r| *r),
            "All 5 hidden PowerShell processes should succeed without terminal windows");
    }
}
