/// Integration tests for path.rs — User PATH management
/// These tests interact with the real Windows User PATH registry key.
/// They add and remove entries to verify the logic works correctly.
///
/// IMPORTANT: Tests run serially (one at a time) because they share the real PATH.
#[cfg(windows)]
mod path_env_tests {
    use portkit_lib::path;
    use std::sync::Mutex;

    // Force serial execution by locking a shared mutex
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn unique_path(suffix: &str) -> String {
        format!(r"C:\__portkit_test_{}_xyz__", suffix)
    }

    /// Cleanup helper
    fn cleanup(entry: &str) {
        let _ = path::remove_from_user_path(entry);
    }

    #[test]
    fn test_get_path_entry_for_services() {
        // Nginx: bin_link directly
        let entry = path::get_path_entry("D:/servers/bin/nginx", "nginx");
        assert_eq!(entry, r"D:\servers\bin\nginx");

        // MariaDB: bin_link + \bin
        let entry = path::get_path_entry("D:/servers/bin/mariadb", "mariadb");
        assert_eq!(entry, r"D:\servers\bin\mariadb\bin");

        // PHP: bin_link directly
        let entry = path::get_path_entry("D:/servers/bin/php", "php");
        assert_eq!(entry, r"D:\servers\bin\php");

        // Node: bin_link directly
        let entry = path::get_path_entry("D:/servers/bin/node", "node");
        assert_eq!(entry, r"D:\servers\bin\node");
    }

    #[test]
    fn test_is_in_user_path_not_present() {
        let _lock = TEST_LOCK.lock().unwrap();
        let entry = unique_path("not_present");
        cleanup(&entry);
        let result = path::is_in_user_path(&entry).unwrap();
        assert!(!result, "Test path should not be in PATH before adding");
    }

    #[test]
    fn test_add_to_user_path_and_verify() {
        let _lock = TEST_LOCK.lock().unwrap();
        let entry = unique_path("add_verify");
        cleanup(&entry);

        // Add entry
        let result = path::add_to_user_path(&entry);
        assert!(result.is_ok(), "add_to_user_path failed: {:?}", result.err());
        assert!(result.unwrap().contains("Added"));

        // Verify it's there
        let in_path = path::is_in_user_path(&entry).unwrap();
        assert!(in_path, "Entry should be in PATH after adding");

        cleanup(&entry);
    }

    #[test]
    fn test_add_to_user_path_idempotent() {
        let _lock = TEST_LOCK.lock().unwrap();
        let entry = unique_path("idempotent");
        cleanup(&entry);

        // Add once
        path::add_to_user_path(&entry).unwrap();

        // Add again — should say "already in PATH"
        let result = path::add_to_user_path(&entry).unwrap();
        assert!(result.contains("already"), "Second add should report already present: {}", result);

        cleanup(&entry);
    }

    #[test]
    fn test_add_to_user_path_case_insensitive() {
        let _lock = TEST_LOCK.lock().unwrap();
        let entry = unique_path("case_check");
        cleanup(&entry);

        // Add with specific case
        path::add_to_user_path(&entry).unwrap();

        // Check with different case
        let in_path = path::is_in_user_path(&entry.to_lowercase()).unwrap();
        assert!(in_path, "PATH check should be case-insensitive on Windows");

        cleanup(&entry);
    }

    #[test]
    fn test_remove_from_user_path() {
        let _lock = TEST_LOCK.lock().unwrap();
        let entry = unique_path("remove");
        cleanup(&entry);

        // Add then remove
        path::add_to_user_path(&entry).unwrap();
        let result = path::remove_from_user_path(&entry);
        assert!(result.is_ok(), "remove failed: {:?}", result.err());
        assert!(result.unwrap().contains("Removed"));

        // Verify gone
        let in_path = path::is_in_user_path(&entry).unwrap();
        assert!(!in_path, "Entry should be gone after removal");
    }

    #[test]
    fn test_remove_from_user_path_not_present() {
        let _lock = TEST_LOCK.lock().unwrap();
        let entry = unique_path("remove_absent");
        cleanup(&entry);

        // Remove something that's not there
        let result = path::remove_from_user_path(&entry).unwrap();
        assert!(result.contains("not in PATH"), "Should report not in PATH: {}", result);
    }

    #[test]
    fn test_add_multiple_entries() {
        let _lock = TEST_LOCK.lock().unwrap();
        let entry1 = unique_path("multi1");
        let entry2 = unique_path("multi2");
        cleanup(&entry1);
        cleanup(&entry2);

        path::add_to_user_path(&entry1).unwrap();
        path::add_to_user_path(&entry2).unwrap();

        assert!(path::is_in_user_path(&entry1).unwrap());
        assert!(path::is_in_user_path(&entry2).unwrap());

        // Remove one — other should remain
        path::remove_from_user_path(&entry1).unwrap();
        assert!(!path::is_in_user_path(&entry1).unwrap());
        assert!(path::is_in_user_path(&entry2).unwrap());

        cleanup(&entry1);
        cleanup(&entry2);
    }
}
