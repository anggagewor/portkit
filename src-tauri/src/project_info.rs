//! Reads composer.json / package.json at a vhost's document root and
//! summarizes what's useful for the UI: project identity, framework guess,
//! declared dependencies, and available scripts. Also surfaces a couple of
//! cheap filesystem signals (.env, .git) that help explain "what is this
//! project" at a glance.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};

/// Cap on how many dependencies we ship to the frontend per manifest. Some
/// monorepo package.json files list 100+ packages; we show the interesting
/// ones and let the UI report a "+N more" count instead of dumping everything.
const MAX_DEPS_SHOWN: usize = 24;
/// Guard against reading pathological manifest files (e.g. a mis-pointed
/// vhost root containing a huge generated JSON file).
const MAX_MANIFEST_SIZE: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct DependencyEntry {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ComposerInfo {
    pub name: Option<String>,
    pub description: Option<String>,
    pub project_type: Option<String>,
    pub license: Option<String>,
    pub php_constraint: Option<String>,
    pub framework: Option<String>,
    pub require: Vec<DependencyEntry>,
    pub require_total: usize,
    pub require_dev_total: usize,
    pub scripts: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NodeInfo {
    pub name: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub license: Option<String>,
    pub node_engine: Option<String>,
    pub package_manager: Option<String>,
    pub module_type: Option<String>,
    pub framework: Option<String>,
    pub dependencies: Vec<DependencyEntry>,
    pub dependencies_total: usize,
    pub dev_dependencies_total: usize,
    pub scripts: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EnvVar {
    pub key: String,
    /// Value with sensitive-looking entries masked (see `mask_env_value`).
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct GitInfo {
    pub branch: Option<String>,
    pub has_remote: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ProjectInfo {
    /// Whether the vhost's document root actually exists on disk.
    pub root_exists: bool,
    pub composer: Option<ComposerInfo>,
    pub node: Option<NodeInfo>,
    pub has_env_file: bool,
    pub env_vars: Vec<EnvVar>,
    pub has_git: bool,
    pub git: Option<GitInfo>,
    /// Set when manifests/.env/.git were resolved from a parent directory
    /// rather than the vhost's own document root (e.g. docroot is `public/`
    /// or `dist/` while composer.json/package.json lives one level up).
    /// `None` means everything was read straight from the document root.
    pub manifest_root: Option<String>,
}

/// Document root folder names that commonly point *into* a project rather
/// than *at* its root — the actual manifest usually lives one level up.
const DOCROOT_MARKERS: &[&str] = &[
    "public", "public_html", "dist", "build", "www", "web", "htdocs", "out",
];

/// If `docroot` itself has no composer.json/package.json but its folder name
/// looks like a conventional public/build output directory (public, dist,
/// build, ...) and the parent directory does have a manifest, resolve to the
/// parent. Otherwise returns `docroot` unchanged.
fn resolve_manifest_root(docroot: &Path) -> PathBuf {
    if has_manifest(docroot) {
        return docroot.to_path_buf();
    }

    let is_docroot_marker = docroot
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| DOCROOT_MARKERS.iter().any(|m| m.eq_ignore_ascii_case(n)))
        .unwrap_or(false);

    if is_docroot_marker {
        if let Some(parent) = docroot.parent() {
            if has_manifest(parent) {
                return parent.to_path_buf();
            }
        }
    }

    docroot.to_path_buf()
}

fn has_manifest(dir: &Path) -> bool {
    dir.join("composer.json").is_file() || dir.join("package.json").is_file()
}

/// Inspect a project root for composer.json / package.json plus a couple of
/// cheap signals. Never fails — a missing or unreadable manifest just means
/// that section is `None`, since this is purely informational for the UI.
///
/// `docroot` is the vhost's actual document root (what nginx serves). If it
/// doesn't itself contain a manifest but looks like a conventional public/
/// build directory whose parent does, manifests/.env/.git are read from that
/// parent instead — this is the common Laravel/Symfony/Next.js/Vite layout
/// where the webserver points at `public/` or `dist/` but the project files
/// live one level up.
pub fn inspect_project(docroot: &str) -> ProjectInfo {
    let docroot_norm = docroot.replace('/', "\\");
    let docroot_path = Path::new(&docroot_norm);

    if !docroot_path.is_dir() {
        return ProjectInfo { root_exists: false, ..Default::default() };
    }

    let manifest_root_path = resolve_manifest_root(docroot_path);
    let used_parent = manifest_root_path != docroot_path;

    let has_git = manifest_root_path.join(".git").exists();

    ProjectInfo {
        root_exists: true,
        composer: read_composer(&manifest_root_path),
        node: read_node(&manifest_root_path),
        has_env_file: manifest_root_path.join(".env").is_file(),
        env_vars: read_env_file(&manifest_root_path),
        has_git,
        git: if has_git { Some(read_git_info(&manifest_root_path)) } else { None },
        manifest_root: if used_parent {
            Some(manifest_root_path.to_string_lossy().replace('\\', "/"))
        } else {
            None
        },
    }
}

/// Cap on how many .env entries we surface — same rationale as MAX_DEPS_SHOWN.
const MAX_ENV_VARS_SHOWN: usize = 40;

/// Substrings that mark a key as sensitive; its value is masked rather than
/// shown verbatim (this is a local dev tool, but .env files often carry real
/// credentials copied from staging/production).
const SENSITIVE_KEY_MARKERS: &[&str] = &[
    "password", "secret", "key", "token", "pass", "pwd", "credential", "auth", "private",
];

fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_lowercase();
    SENSITIVE_KEY_MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Mask a value for display: sensitive keys are fully redacted, empty values
/// stay empty (so the UI can show "not set"), everything else is shown as-is.
fn mask_env_value(key: &str, value: &str) -> String {
    if value.is_empty() {
        String::new()
    } else if is_sensitive_key(key) {
        "•".repeat(value.len().min(12).max(6))
    } else {
        value.to_string()
    }
}

/// Parse a `.env` file's `KEY=value` lines. Deliberately simple: no variable
/// expansion, no multi-line values — this is a summary for the UI, not a
/// config loader. Comments (`#`) and blank lines are skipped.
fn read_env_file(root: &Path) -> Vec<EnvVar> {
    let path = root.join(".env");
    let content = match fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    let mut vars: Vec<EnvVar> = content
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let (key, raw_value) = trimmed.split_once('=')?;
            let key = key.trim();
            if key.is_empty() {
                return None;
            }
            let value = raw_value.trim().trim_matches('"').trim_matches('\'');
            Some(EnvVar { key: key.to_string(), value: mask_env_value(key, value) })
        })
        .collect();

    vars.truncate(MAX_ENV_VARS_SHOWN);
    vars
}

/// Read the current branch name from `.git/HEAD` and check whether any remote
/// is configured, without shelling out to `git` (keeps this dependency-free
/// and fast for a UI-only summary).
fn read_git_info(root: &Path) -> GitInfo {
    let git_dir = root.join(".git");

    let branch = fs::read_to_string(git_dir.join("HEAD")).ok().and_then(|head| {
        let head = head.trim();
        head.strip_prefix("ref: refs/heads/").map(|s| s.to_string())
            .or_else(|| Some(format!("{}…", &head[..head.len().min(7)]))) // detached HEAD: short SHA
    });

    let has_remote = fs::read_to_string(git_dir.join("config"))
        .map(|c| c.contains("[remote "))
        .unwrap_or(false);

    GitInfo { branch, has_remote }
}

fn read_json_capped(path: &Path) -> Option<Value> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_MANIFEST_SIZE {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

/// composer.json / package.json "license" can be a string, an array of
/// strings (dual-licensed), or (in old package.json specs) a `{type, url}`
/// object. Normalize all three to a display string.
fn license_to_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Array(arr) => {
            let items: Vec<String> = arr.iter().filter_map(license_to_string).collect();
            if items.is_empty() { None } else { Some(items.join(", ")) }
        }
        Value::Object(obj) => obj.get("type").and_then(Value::as_str).map(String::from),
        _ => None,
    }
}

fn object_keys(v: &Value) -> Vec<String> {
    v.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

fn deps_from_map(map: &Map<String, Value>, exclude: &[&str]) -> (Vec<DependencyEntry>, usize) {
    let mut deps: Vec<DependencyEntry> = map
        .iter()
        .filter(|(k, _)| !exclude.contains(&k.as_str()) && !k.starts_with("ext-"))
        .map(|(k, v)| DependencyEntry {
            name: k.clone(),
            version: v.as_str().unwrap_or("*").to_string(),
        })
        .collect();
    deps.sort_by(|a, b| a.name.cmp(&b.name));
    let total = deps.len();
    deps.truncate(MAX_DEPS_SHOWN);
    (deps, total)
}

fn read_composer(root: &Path) -> Option<ComposerInfo> {
    let value = read_json_capped(&root.join("composer.json"))?;

    let require = value.get("require").and_then(Value::as_object).cloned().unwrap_or_default();
    let php_constraint = require.get("php").and_then(Value::as_str).map(String::from);
    let (deps, require_total) = deps_from_map(&require, &["php"]);

    let require_dev_total = value
        .get("require-dev")
        .and_then(Value::as_object)
        .map(|m| m.len())
        .unwrap_or(0);

    Some(ComposerInfo {
        name: value.get("name").and_then(Value::as_str).map(String::from),
        description: value.get("description").and_then(Value::as_str).map(String::from),
        project_type: value.get("type").and_then(Value::as_str).map(String::from),
        license: value.get("license").and_then(license_to_string),
        php_constraint,
        framework: detect_php_framework(&require),
        require: deps,
        require_total,
        require_dev_total,
        scripts: object_keys(value.get("scripts").unwrap_or(&Value::Null)),
    })
}

fn read_node(root: &Path) -> Option<NodeInfo> {
    let value = read_json_capped(&root.join("package.json"))?;

    let dependencies = value.get("dependencies").and_then(Value::as_object).cloned().unwrap_or_default();
    let (deps, dependencies_total) = deps_from_map(&dependencies, &[]);

    let dev_dependencies_total = value
        .get("devDependencies")
        .and_then(Value::as_object)
        .map(|m| m.len())
        .unwrap_or(0);

    let node_engine = value
        .get("engines")
        .and_then(Value::as_object)
        .and_then(|e| e.get("node"))
        .and_then(Value::as_str)
        .map(String::from);

    Some(NodeInfo {
        name: value.get("name").and_then(Value::as_str).map(String::from),
        version: value.get("version").and_then(Value::as_str).map(String::from),
        description: value.get("description").and_then(Value::as_str).map(String::from),
        license: value.get("license").and_then(license_to_string),
        node_engine,
        package_manager: detect_package_manager(root),
        module_type: value.get("type").and_then(Value::as_str).map(String::from),
        framework: detect_node_framework(&dependencies),
        dependencies: deps,
        dependencies_total,
        dev_dependencies_total,
        scripts: object_keys(value.get("scripts").unwrap_or(&Value::Null)),
    })
}

/// Detect the package manager from lockfiles present at the project root.
fn detect_package_manager(root: &Path) -> Option<String> {
    if root.join("bun.lockb").is_file() {
        Some("bun".to_string())
    } else if root.join("pnpm-lock.yaml").is_file() {
        Some("pnpm".to_string())
    } else if root.join("yarn.lock").is_file() {
        Some("yarn".to_string())
    } else if root.join("package-lock.json").is_file() {
        Some("npm".to_string())
    } else {
        None
    }
}

fn detect_node_framework(deps: &Map<String, Value>) -> Option<String> {
    const CANDIDATES: &[(&str, &str)] = &[
        ("next", "Next.js"),
        ("nuxt", "Nuxt"),
        ("@remix-run/react", "Remix"),
        ("astro", "Astro"),
        ("@sveltejs/kit", "SvelteKit"),
        ("svelte", "Svelte"),
        ("vue", "Vue"),
        ("react", "React"),
        ("@nestjs/core", "NestJS"),
        ("express", "Express"),
        ("fastify", "Fastify"),
        ("koa", "Koa"),
    ];
    CANDIDATES
        .iter()
        .find(|(key, _)| deps.contains_key(*key))
        .map(|(_, label)| label.to_string())
}

fn detect_php_framework(deps: &Map<String, Value>) -> Option<String> {
    const CANDIDATES: &[(&str, &str)] = &[
        ("laravel/framework", "Laravel"),
        ("symfony/framework-bundle", "Symfony"),
        ("codeigniter4/framework", "CodeIgniter 4"),
        ("yiisoft/yii2", "Yii 2"),
        ("cakephp/cakephp", "CakePHP"),
        ("slim/slim", "Slim"),
        ("laminas/laminas-mvc", "Laminas"),
    ];
    CANDIDATES
        .iter()
        .find(|(key, _)| deps.contains_key(*key))
        .map(|(_, label)| label.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_license_string() {
        assert_eq!(license_to_string(&Value::String("MIT".into())), Some("MIT".to_string()));
    }

    #[test]
    fn test_license_array() {
        let v: Value = serde_json::json!(["MIT", "Apache-2.0"]);
        assert_eq!(license_to_string(&v), Some("MIT, Apache-2.0".to_string()));
    }

    #[test]
    fn test_license_object() {
        let v: Value = serde_json::json!({ "type": "ISC", "url": "https://example.com" });
        assert_eq!(license_to_string(&v), Some("ISC".to_string()));
    }

    #[test]
    fn test_detect_laravel() {
        let v: Value = serde_json::json!({ "laravel/framework": "^11.0", "guzzlehttp/guzzle": "^7.0" });
        let map = v.as_object().unwrap();
        assert_eq!(detect_php_framework(map), Some("Laravel".to_string()));
    }

    #[test]
    fn test_detect_vue() {
        let v: Value = serde_json::json!({ "vue": "^3.5.0", "vue-router": "^4.0.0" });
        let map = v.as_object().unwrap();
        assert_eq!(detect_node_framework(map), Some("Vue".to_string()));
    }

    #[test]
    fn test_deps_from_map_excludes_php_and_extensions() {
        let v: Value = serde_json::json!({
            "php": "^8.2",
            "ext-mbstring": "*",
            "laravel/framework": "^11.0"
        });
        let map = v.as_object().unwrap();
        let (deps, total) = deps_from_map(map, &["php"]);
        assert_eq!(total, 1);
        assert_eq!(deps[0].name, "laravel/framework");
    }

    #[test]
    fn test_inspect_project_missing_root() {
        let info = inspect_project("D:\\this\\path\\does\\not\\exist_ever");
        assert!(!info.root_exists);
        assert!(info.composer.is_none());
        assert!(info.node.is_none());
    }

    #[test]
    fn test_is_sensitive_key() {
        assert!(is_sensitive_key("DB_PASSWORD"));
        assert!(is_sensitive_key("API_SECRET"));
        assert!(is_sensitive_key("APP_KEY"));
        assert!(!is_sensitive_key("DB_HOST"));
        assert!(!is_sensitive_key("APP_URL"));
    }

    #[test]
    fn test_mask_env_value_redacts_sensitive() {
        let masked = mask_env_value("DB_PASSWORD", "supersecret123");
        assert_eq!(masked, "•".repeat(12));
        assert!(!masked.contains("supersecret123"));
    }

    #[test]
    fn test_mask_env_value_keeps_non_sensitive() {
        assert_eq!(mask_env_value("DB_HOST", "localhost"), "localhost");
    }

    #[test]
    fn test_mask_env_value_empty_stays_empty() {
        assert_eq!(mask_env_value("APP_ENV", ""), "");
    }

    #[test]
    fn test_read_env_file_parses_and_masks() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join(".env"),
            "# comment\nAPP_NAME=MyApp\nDB_PASSWORD=hunter2\n\nDB_HOST=\"127.0.0.1\"\n",
        ).unwrap();

        let vars = read_env_file(dir.path());
        assert_eq!(vars.len(), 3);
        assert_eq!(vars[0].key, "APP_NAME");
        assert_eq!(vars[0].value, "MyApp");
        assert_eq!(vars[1].key, "DB_PASSWORD");
        assert_ne!(vars[1].value, "hunter2");
        assert_eq!(vars[2].key, "DB_HOST");
        assert_eq!(vars[2].value, "127.0.0.1");
    }

    #[test]
    fn test_read_git_info_branch_from_head() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        fs::create_dir_all(&git_dir).unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();

        let info = read_git_info(dir.path());
        assert_eq!(info.branch, Some("main".to_string()));
        assert!(!info.has_remote);
    }

    #[test]
    fn test_resolve_manifest_root_climbs_from_public() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("composer.json"), "{}").unwrap();
        let public_dir = dir.path().join("public");
        fs::create_dir_all(&public_dir).unwrap();

        let resolved = resolve_manifest_root(&public_dir);
        assert_eq!(resolved, dir.path());
    }

    #[test]
    fn test_resolve_manifest_root_climbs_from_dist() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("package.json"), "{}").unwrap();
        let dist_dir = dir.path().join("dist");
        fs::create_dir_all(&dist_dir).unwrap();

        let resolved = resolve_manifest_root(&dist_dir);
        assert_eq!(resolved, dir.path());
    }

    #[test]
    fn test_resolve_manifest_root_prefers_docroot_manifest() {
        // If the docroot itself has a manifest, don't climb even if its name
        // matches a marker (e.g. a standalone project literally named "public").
        let dir = tempfile::tempdir().unwrap();
        let public_dir = dir.path().join("public");
        fs::create_dir_all(&public_dir).unwrap();
        fs::write(public_dir.join("package.json"), "{}").unwrap();

        let resolved = resolve_manifest_root(&public_dir);
        assert_eq!(resolved, public_dir);
    }

    #[test]
    fn test_resolve_manifest_root_no_climb_without_parent_manifest() {
        // "public" name matches the marker, but parent has no manifest —
        // stay at the docroot rather than guessing further up the tree.
        let dir = tempfile::tempdir().unwrap();
        let public_dir = dir.path().join("public");
        fs::create_dir_all(&public_dir).unwrap();

        let resolved = resolve_manifest_root(&public_dir);
        assert_eq!(resolved, public_dir);
    }

    #[test]
    fn test_resolve_manifest_root_no_climb_for_unrelated_folder_name() {
        // A docroot named e.g. "app" with no manifest of its own should not
        // climb, since "app" isn't a recognized public/build directory name.
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("composer.json"), "{}").unwrap();
        let app_dir = dir.path().join("app");
        fs::create_dir_all(&app_dir).unwrap();

        let resolved = resolve_manifest_root(&app_dir);
        assert_eq!(resolved, app_dir);
    }

    #[test]
    fn test_inspect_project_climbs_to_parent_manifest() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("composer.json"),
            serde_json::json!({ "name": "acme/app", "require": { "laravel/framework": "^11.0" } }).to_string(),
        ).unwrap();
        let public_dir = dir.path().join("public");
        fs::create_dir_all(&public_dir).unwrap();

        let info = inspect_project(&public_dir.to_string_lossy());
        assert!(info.root_exists);
        assert!(info.composer.is_some());
        assert_eq!(info.composer.unwrap().name, Some("acme/app".to_string()));
        assert!(info.manifest_root.is_some());
    }

    #[test]
    fn test_inspect_project_no_climb_reports_no_manifest_root() {
        let dir = tempfile::tempdir().unwrap();
        // No composer.json/package.json anywhere — should not report a
        // manifest_root even though nothing was found.
        let info = inspect_project(&dir.path().to_string_lossy());
        assert!(info.root_exists);
        assert!(info.manifest_root.is_none());
    }

    #[test]
    fn test_read_git_info_detects_remote() {
        let dir = tempfile::tempdir().unwrap();
        let git_dir = dir.path().join(".git");
        fs::create_dir_all(&git_dir).unwrap();
        fs::write(git_dir.join("HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(git_dir.join("config"), "[remote \"origin\"]\n\turl = https://example.com/repo.git\n").unwrap();

        let info = read_git_info(dir.path());
        assert!(info.has_remote);
    }
}
