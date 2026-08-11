/// Tests for vhost.rs logic — hosts file matching, regex escaping, include detection

/// Simulates the add_hosts_entry duplicate detection logic
fn hosts_entry_exists(content: &str, domain: &str) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            return false;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        parts.len() >= 2 && parts[0] == "127.0.0.1" && parts[1..].contains(&domain)
    })
}

/// Simulates the remove_hosts_entry existence check
fn domain_in_hosts(content: &str, domain: &str) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            return false;
        }
        trimmed.split_whitespace().any(|part| part == domain)
    })
}

// ─── add_hosts_entry detection tests ──────────────────────────────

#[test]
fn test_detect_entry_with_spaces() {
    let content = "127.0.0.1    myapp.test\n";
    assert!(hosts_entry_exists(content, "myapp.test"));
}

#[test]
fn test_detect_entry_with_tab() {
    let content = "127.0.0.1\tmyapp.test\n";
    assert!(hosts_entry_exists(content, "myapp.test"));
}

#[test]
fn test_detect_entry_with_single_space() {
    let content = "127.0.0.1 myapp.test\n";
    assert!(hosts_entry_exists(content, "myapp.test"));
}

#[test]
fn test_detect_entry_with_trailing_comment() {
    let content = "127.0.0.1    myapp.test    # portkit-managed\n";
    assert!(hosts_entry_exists(content, "myapp.test"));
}

#[test]
fn test_detect_entry_ignores_commented_line() {
    let content = "# 127.0.0.1    myapp.test\n";
    assert!(!hosts_entry_exists(content, "myapp.test"));
}

#[test]
fn test_detect_entry_not_found() {
    let content = "127.0.0.1    other.test\n";
    assert!(!hosts_entry_exists(content, "myapp.test"));
}

#[test]
fn test_detect_entry_no_partial_match() {
    // "app.test" should NOT match "myapp.test"
    let content = "127.0.0.1    myapp.test\n";
    assert!(!hosts_entry_exists(content, "app.test"));
}

#[test]
fn test_detect_entry_multiple_hosts_on_line() {
    let content = "127.0.0.1    myapp.test api.test admin.test\n";
    assert!(hosts_entry_exists(content, "api.test"));
    assert!(hosts_entry_exists(content, "admin.test"));
    assert!(hosts_entry_exists(content, "myapp.test"));
}

// ─── remove_hosts_entry matching tests ────────────────────────────

#[test]
fn test_domain_in_hosts_exact_match() {
    let content = "127.0.0.1    app.test\n";
    assert!(domain_in_hosts(content, "app.test"));
}

#[test]
fn test_domain_in_hosts_no_substring_match() {
    // "app.test" should NOT match when only "myapp.test" is in the file
    let content = "127.0.0.1    myapp.test\n";
    assert!(!domain_in_hosts(content, "app.test"));
}

#[test]
fn test_domain_in_hosts_ignores_comments() {
    let content = "# removed: 127.0.0.1 app.test\n";
    assert!(!domain_in_hosts(content, "app.test"));
}

// ─── Regex escaping tests ─────────────────────────────────────────

/// Simulates the domain regex escaping for PowerShell -notmatch
fn escape_domain_for_regex(domain: &str) -> String {
    let escaped = domain.replace('.', "\\.");
    format!("^[^#]*\\b{}\\b", escaped)
}

#[test]
fn test_regex_escape_dots() {
    let pattern = escape_domain_for_regex("myapp.test");
    assert!(pattern.contains("myapp\\.test"));
    assert!(!pattern.contains("myapp.test") || pattern.contains("\\."));
}

#[test]
fn test_regex_escape_multiple_dots() {
    let pattern = escape_domain_for_regex("sub.domain.myapp.test");
    assert!(pattern.contains("sub\\.domain\\.myapp\\.test"));
}

#[test]
fn test_regex_has_word_boundaries() {
    let pattern = escape_domain_for_regex("app.test");
    assert!(pattern.contains("\\b"));
}

#[test]
fn test_regex_skips_comment_lines() {
    let pattern = escape_domain_for_regex("app.test");
    // Pattern starts with ^[^#]* which means "from start, skip lines beginning with #"
    assert!(pattern.starts_with("^[^#]*"));
}

// ─── ensure_nginx_include tests ───────────────────────────────────

/// Simulates the include detection logic
fn needs_include_update(content: &str, expected_directive: &str) -> &'static str {
    if content.contains(expected_directive) {
        return "none"; // exact match, no change needed
    }
    // Check for old/wrong include
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.contains("include") && trimmed.contains("/config/vhosts/") {
            return "replace"; // wrong path, needs replacement
        }
    }
    "insert" // no include at all, needs insertion
}

#[test]
fn test_include_exact_match_no_change() {
    let content = "http {\n    include D:/servers/config/vhosts/*.conf;\n}\n";
    let directive = "    include D:/servers/config/vhosts/*.conf;";
    assert_eq!(needs_include_update(content, directive), "none");
}

#[test]
fn test_include_wrong_path_needs_replace() {
    let content = "http {\n    include D:/old_path/config/vhosts/*.conf;\n}\n";
    let directive = "    include D:/servers/config/vhosts/*.conf;";
    assert_eq!(needs_include_update(content, directive), "replace");
}

#[test]
fn test_include_missing_needs_insert() {
    let content = "http {\n    server { }\n}\n";
    let directive = "    include D:/servers/config/vhosts/*.conf;";
    assert_eq!(needs_include_update(content, directive), "insert");
}

#[test]
fn test_include_does_not_false_positive_on_other_includes() {
    // An include for mime.types should NOT trigger the vhosts detection
    let content = "http {\n    include mime.types;\n}\n";
    let directive = "    include D:/servers/config/vhosts/*.conf;";
    assert_eq!(needs_include_update(content, directive), "insert");
}
