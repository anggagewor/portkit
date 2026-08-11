/// Integration tests for junction.rs — create, remove, switch_version
/// These tests require Windows (junctions are a Windows filesystem feature).
#[cfg(windows)]
mod junction_tests {
    use std::fs;
    use std::path::Path;

    /// Helper: create a workspace with version directories
    fn setup_junction_workspace() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().expect("Failed to create temp dir");
        let base = tmp.path();

        // versions dir with two versions
        fs::create_dir_all(base.join("versions").join("nginx-1.30.4")).unwrap();
        fs::create_dir_all(base.join("versions").join("nginx-1.31.0")).unwrap();

        // Put a dummy exe in each version
        fs::write(base.join("versions").join("nginx-1.30.4").join("nginx.exe"), "fake").unwrap();
        fs::write(base.join("versions").join("nginx-1.31.0").join("nginx.exe"), "fake2").unwrap();

        // bin directory for junctions
        fs::create_dir_all(base.join("bin")).unwrap();

        tmp
    }

    #[test]
    fn test_switch_version_creates_junction() {
        let tmp = setup_junction_workspace();
        let base = tmp.path();
        let bin_link = base.join("bin").join("nginx");
        let versions_dir = base.join("versions");

        let bin_link_str = bin_link.to_string_lossy().to_string();
        let versions_dir_str = versions_dir.to_string_lossy().to_string();

        let result = portkit_lib::junction::switch_version(
            &bin_link_str,
            &versions_dir_str,
            "nginx-1.30.4",
        );
        assert!(result.is_ok(), "switch_version failed: {:?}", result.err());

        // Junction should exist and point to correct target
        assert!(bin_link.exists(), "Junction link should exist");
        let exe = bin_link.join("nginx.exe");
        assert!(exe.exists(), "Exe should be accessible through junction");
    }

    #[test]
    fn test_switch_version_replaces_existing_junction() {
        let tmp = setup_junction_workspace();
        let base = tmp.path();
        let bin_link = base.join("bin").join("nginx");
        let versions_dir = base.join("versions");

        let bin_link_str = bin_link.to_string_lossy().to_string();
        let versions_dir_str = versions_dir.to_string_lossy().to_string();

        // First switch to 1.30.4
        portkit_lib::junction::switch_version(&bin_link_str, &versions_dir_str, "nginx-1.30.4").unwrap();
        let content1 = fs::read_to_string(bin_link.join("nginx.exe")).unwrap();
        assert_eq!(content1, "fake");

        // Switch to 1.31.0 — should replace the junction
        portkit_lib::junction::switch_version(&bin_link_str, &versions_dir_str, "nginx-1.31.0").unwrap();
        let content2 = fs::read_to_string(bin_link.join("nginx.exe")).unwrap();
        assert_eq!(content2, "fake2");
    }

    #[test]
    fn test_switch_version_nonexistent_version() {
        let tmp = setup_junction_workspace();
        let base = tmp.path();
        let bin_link = base.join("bin").join("nginx");
        let versions_dir = base.join("versions");

        let result = portkit_lib::junction::switch_version(
            &bin_link.to_string_lossy(),
            &versions_dir.to_string_lossy(),
            "nginx-99.99.99",
        );
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("not found") || err.contains("does not exist"));
    }

    #[test]
    fn test_switch_version_creates_parent_directory() {
        let tmp = setup_junction_workspace();
        let base = tmp.path();
        // bin/deep/nested doesn't exist
        let bin_link = base.join("bin").join("deep").join("nested").join("nginx");
        let versions_dir = base.join("versions");

        let result = portkit_lib::junction::switch_version(
            &bin_link.to_string_lossy(),
            &versions_dir.to_string_lossy(),
            "nginx-1.30.4",
        );
        assert!(result.is_ok(), "Should create parent dirs: {:?}", result.err());
        assert!(bin_link.join("nginx.exe").exists());
    }

    #[test]
    fn test_switch_version_replaces_real_directory() {
        let tmp = setup_junction_workspace();
        let base = tmp.path();
        let bin_link = base.join("bin").join("nginx");
        let versions_dir = base.join("versions");

        // Create a real directory (not a junction) at bin_link path
        fs::create_dir_all(&bin_link).unwrap();
        fs::write(bin_link.join("old_file.txt"), "leftover").unwrap();

        let result = portkit_lib::junction::switch_version(
            &bin_link.to_string_lossy(),
            &versions_dir.to_string_lossy(),
            "nginx-1.30.4",
        );
        assert!(result.is_ok(), "Should replace real dir with junction: {:?}", result.err());
        assert!(bin_link.join("nginx.exe").exists());
        // Old file should be gone (directory was removed)
        assert!(!bin_link.join("old_file.txt").exists());
    }

    #[test]
    fn test_switch_version_exe_accessible_immediately() {
        let tmp = setup_junction_workspace();
        let base = tmp.path();
        let bin_link = base.join("bin").join("nginx");
        let versions_dir = base.join("versions");

        portkit_lib::junction::switch_version(
            &bin_link.to_string_lossy(),
            &versions_dir.to_string_lossy(),
            "nginx-1.30.4",
        ).unwrap();

        // Critical test: can we access the exe immediately in the same process?
        let exe_path = bin_link.join("nginx.exe");
        assert!(exe_path.exists(), "Exe must be accessible immediately after junction creation in same process");
        assert!(fs::metadata(&exe_path).is_ok(), "metadata() must succeed through junction");
    }

    #[test]
    fn test_switch_version_with_forward_slashes() {
        let tmp = setup_junction_workspace();
        let base = tmp.path();
        let bin_link = base.join("bin").join("nginx");
        let versions_dir = base.join("versions");

        // Pass paths with forward slashes (as stored in config)
        let bin_link_fwd = bin_link.to_string_lossy().replace('\\', "/");
        let versions_dir_fwd = versions_dir.to_string_lossy().replace('\\', "/");

        let result = portkit_lib::junction::switch_version(
            &bin_link_fwd,
            &versions_dir_fwd,
            "nginx-1.30.4",
        );
        assert!(result.is_ok(), "Should handle forward slashes: {:?}", result.err());
        assert!(bin_link.join("nginx.exe").exists());
    }
}
