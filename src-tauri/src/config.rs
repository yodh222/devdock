use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServicePorts {
    pub http: u16,
    pub https: u16,
    pub php_cgi: u16,
    pub mariadb: u16,
    #[serde(default = "default_postgres_port")]
    pub postgres: u16,
    pub redis: u16,
    pub mailpit_http: u16,
    pub mailpit_smtp: u16,
    #[serde(default = "default_adminer_port")]
    pub adminer: u16,
    #[serde(default = "default_phpmyadmin_port")]
    pub phpmyadmin: u16,
}

fn default_postgres_port() -> u16 {
    5432
}
fn default_adminer_port() -> u16 {
    8088
}
fn default_phpmyadmin_port() -> u16 {
    8089
}

impl Default for ServicePorts {
    fn default() -> Self {
        Self {
            http: 80,
            https: 443,
            php_cgi: 9000,
            mariadb: 3306,
            postgres: 5432,
            redis: 6379,
            mailpit_http: 8025,
            mailpit_smtp: 1025,
            adminer: 8088,
            phpmyadmin: 8089,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedSite {
    pub name: String,
    pub domain: String,
    pub path: String,
    pub doc_root: Option<String>,
    pub ssl_enabled: bool,
}

fn default_update_mode() -> String {
    "manual".to_string()
}
fn default_auto_check_updates() -> bool {
    true
}
fn default_auto_resolve_conflicts() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub projects_dir: String,
    pub domain_suffix: String,
    pub auto_vhosts: bool,
    pub auto_ssl: bool,
    pub active_web_server: String, // "nginx" | "apache"
    pub theme: String,             // "dark" | "light"
    pub auto_start_services: bool,
    #[serde(default)]
    pub launch_at_startup: bool,
    pub minimize_to_tray: bool,
    #[serde(default = "default_update_mode")]
    pub update_mode: String,       // "auto" | "manual"
    #[serde(default = "default_auto_check_updates")]
    pub auto_check_updates: bool,
    #[serde(default = "default_auto_resolve_conflicts")]
    pub auto_resolve_conflicts: bool,
    pub ports: ServicePorts,
    pub active_versions: HashMap<String, String>,
    pub enabled_services: Vec<String>,
    pub custom_doc_roots: HashMap<String, String>,
    pub ssl_disabled_sites: Vec<String>,
    #[serde(default)]
    pub linked_sites: Vec<LinkedSite>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let projects_dir = default_projects_dir().to_string_lossy().to_string();
        Self {
            projects_dir,
            domain_suffix: "test".to_string(),
            auto_vhosts: true,
            auto_ssl: true,
            active_web_server: "nginx".to_string(),
            theme: "dark".to_string(),
            auto_start_services: false,
            launch_at_startup: false,
            minimize_to_tray: true,
            update_mode: default_update_mode(),
            auto_check_updates: default_auto_check_updates(),
            auto_resolve_conflicts: default_auto_resolve_conflicts(),
            ports: ServicePorts::default(),
            active_versions: HashMap::new(),
            enabled_services: vec![
                "nginx".to_string(),
                "php".to_string(),
                "mariadb".to_string(),
                "redis".to_string(),
                "mailpit".to_string(),
            ],
            custom_doc_roots: HashMap::new(),
            ssl_disabled_sites: Vec::new(),
            linked_sites: Vec::new(),
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("C:\\DevDock"))
        .join("DevDock")
}

pub fn default_projects_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("C:\\DevDock"))
        .join("DevDock")
        .join("www")
}

pub fn bin_dir() -> PathBuf {
    app_data_dir().join("bin")
}

/// Returns true if an executable path resides inside DevDock's managed `bin/` directory.
pub fn is_devdock_binary_path(exe_path: &Path) -> bool {
    let bin_norm = bin_dir()
        .to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_ascii_lowercase();
    let exe_norm = exe_path
        .to_string_lossy()
        .replace('/', "\\")
        .to_ascii_lowercase();
    exe_norm.starts_with(&format!("{}\\", bin_norm))
}

pub fn etc_dir() -> PathBuf {
    app_data_dir().join("etc")
}

pub fn data_dir() -> PathBuf {
    app_data_dir().join("data")
}

pub fn certs_dir() -> PathBuf {
    app_data_dir().join("certs")
}

pub fn logs_dir() -> PathBuf {
    app_data_dir().join("logs")
}

pub fn tmp_dir() -> PathBuf {
    app_data_dir().join("tmp")
}

pub fn backups_dir() -> PathBuf {
    app_data_dir().join("backups")
}

pub fn config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

pub fn ensure_directories(cfg: &AppConfig) -> Result<()> {
    let dirs_to_create = [
        app_data_dir(),
        bin_dir(),
        etc_dir(),
        etc_dir().join("nginx"),
        etc_dir().join("nginx").join("sites-enabled"),
        etc_dir().join("apache"),
        etc_dir().join("apache").join("sites-enabled"),
        etc_dir().join("mysql"),
        etc_dir().join("redis"),
        data_dir(),
        data_dir().join("mariadb"),
        data_dir().join("postgres"),
        data_dir().join("redis"),
        certs_dir(),
        logs_dir(),
        tmp_dir(),
        tmp_dir().join("nginx"),
        backups_dir(),
        app_data_dir().join("shims"),
        PathBuf::from(&cfg.projects_dir),
    ];

    for dir in dirs_to_create {
        if !dir.exists() {
            fs::create_dir_all(&dir)
                .with_context(|| format!("Failed to create directory: {}", dir.display()))?;
        }
    }

    // Create a clean starter welcome page if www is completely empty
    let www = PathBuf::from(&cfg.projects_dir);
    let is_empty = fs::read_dir(&www)
        .map(|mut d| d.next().is_none())
        .unwrap_or(false);
    if is_empty {
        let starter = www.join("welcome");
        let _ = fs::create_dir_all(&starter);
        let index_php = starter.join("index.php");
        let _ = fs::write(
            &index_php,
            r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>Welcome to DevDock</title>
  <style>
    body { margin: 0; font-family: Inter, system-ui, sans-serif; background: #090d16; color: #f8fafc; display: grid; place-items: center; min-height: 100vh; }
    .card { background: #111827; border: 1px solid #1f2937; border-radius: 16px; padding: 36px 44px; max-width: 520px; box-shadow: 0 24px 64px rgba(0,0,0,.45); }
    .badge { display: inline-flex; align-items: center; gap: 8px; background: rgba(34,197,94,.12); color: #4ade80; border: 1px solid rgba(34,197,94,.3); padding: 4px 12px; border-radius: 999px; font-size: 12px; font-weight: 600; }
    h1 { margin: 16px 0 8px; font-size: 28px; letter-spacing: -0.02em; }
    p { color: #94a3b8; line-height: 1.6; margin: 0 0 20px; font-size: 14px; }
    .meta { background: #0b1120; border: 1px solid #1e293b; border-radius: 10px; padding: 14px 16px; font-family: 'JetBrains Mono', monospace; font-size: 13px; color: #cbd5e1; }
    .meta div { display: flex; justify-content: space-between; padding: 4px 0; }
    .val { color: #38bdf8; }
  </style>
</head>
<body>
  <div class="card">
    <span class="badge">● DevDock Active</span>
    <h1>It works!</h1>
    <p>Your local site is served cleanly by DevDock. Drop any project folder into your projects directory and it automatically gets a local domain &amp; SSL.</p>
    <div class="meta">
      <div><span>PHP Version</span><span class="val"><?= PHP_VERSION ?></span></div>
      <div><span>Server</span><span class="val"><?= $_SERVER['SERVER_SOFTWARE'] ?? 'DevDock' ?></span></div>
      <div><span>Host</span><span class="val"><?= htmlspecialchars($_SERVER['HTTP_HOST'] ?? 'localhost') ?></span></div>
    </div>
  </div>
</body>
</html>
"#,
        );
    }

    Ok(())
}

pub fn is_windows_reserved_name(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Validates that a single path segment (tool_id, version, project name, etc.)
/// cannot traverse directories or inject special characters.
pub fn validate_safe_segment(label: &str, value: &str) -> Result<()> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("{} cannot be empty.", label));
    }
    if trimmed.len() > 128 {
        return Err(anyhow!("{} is too long (max 128 characters).", label));
    }
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") {
        return Err(anyhow!("{} contains forbidden path traversal sequence.", label));
    }
    if trimmed.ends_with('.') || trimmed.ends_with(' ') {
        return Err(anyhow!("{} cannot end with a dot or space on Windows.", label));
    }
    if trimmed.chars().any(|c| {
        c == '/'
            || c == '\\'
            || c == ':'
            || c == '\0'
            || c == '"'
            || c == '<'
            || c == '>'
            || c == '|'
            || c == '*'
            || c == '?'
            || c.is_control()
            || matches!(
                c,
                '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            )
    }) {
        return Err(anyhow!("{} contains invalid characters.", label));
    }
    if is_windows_reserved_name(trimmed) {
        return Err(anyhow!("{} uses a reserved Windows device name.", label));
    }
    Ok(())
}

/// Validates an AppConfig before persisting or applying it.
pub fn validate_config(cfg: &AppConfig) -> Result<()> {
    let projects_dir = cfg.projects_dir.trim();
    if projects_dir.is_empty() {
        return Err(anyhow!("Projects root directory cannot be empty."));
    }
    if projects_dir
        .chars()
        .any(|c| c == '\0' || c == '\r' || c == '\n' || c == '"')
    {
        return Err(anyhow!("Projects root directory contains invalid characters."));
    }

    let suffix = cfg.domain_suffix.trim().trim_start_matches('.');
    if suffix.is_empty()
        || suffix.len() > 63
        || !suffix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        || suffix.starts_with('-')
        || suffix.ends_with('-')
    {
        return Err(anyhow!(
            "Invalid domain suffix '{}'. Use letters, numbers, and hyphens only (e.g. 'test').",
            cfg.domain_suffix
        ));
    }

    if !matches!(cfg.active_web_server.as_str(), "nginx" | "apache") {
        return Err(anyhow!(
            "Unsupported web server '{}'. Expected 'nginx' or 'apache'.",
            cfg.active_web_server
        ));
    }

    if !matches!(cfg.update_mode.as_str(), "auto" | "manual") {
        return Err(anyhow!(
            "Unsupported update mode '{}'. Expected 'auto' or 'manual'.",
            cfg.update_mode
        ));
    }

    let port_list = [
        ("HTTP", cfg.ports.http),
        ("HTTPS", cfg.ports.https),
        ("PHP-CGI", cfg.ports.php_cgi),
        ("MariaDB", cfg.ports.mariadb),
        ("PostgreSQL", cfg.ports.postgres),
        ("Redis", cfg.ports.redis),
        ("Mailpit UI", cfg.ports.mailpit_http),
        ("Mailpit SMTP", cfg.ports.mailpit_smtp),
        ("Adminer", cfg.ports.adminer),
        ("phpMyAdmin", cfg.ports.phpmyadmin),
    ];

    let mut used_ports: HashSet<u16> = HashSet::new();
    for (name, port) in port_list {
        if port == 0 {
            return Err(anyhow!("Port for {} cannot be 0.", name));
        }
        if !used_ports.insert(port) {
            return Err(anyhow!(
                "Duplicate port {} configured (conflict on {}). Every service must use a unique port.",
                port,
                name
            ));
        }
    }

    Ok(())
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    let mut cfg = if path.exists() {
        match fs::read_to_string(&path) {
            Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                Ok(parsed) => parsed,
                Err(_) => {
                    let backup = app_data_dir().join("config.json.bak");
                    let _ = fs::copy(&path, &backup);
                    append_devdock_log(
                        "WARN",
                        "Corrupted config.json detected — backed up to config.json.bak and reset to defaults",
                    );
                    AppConfig::default()
                }
            },
            Err(_) => AppConfig::default(),
        }
    } else {
        AppConfig::default()
    };

    let _ = ensure_directories(&cfg);
    // Auto-discover any installed binaries if active_versions has missing entries
    sync_installed_active_versions(&mut cfg);
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(cfg)?;
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, &json)?;
    if fs::rename(&tmp_path, &path).is_err() {
        // Fallback on Windows if destination is locked/exists
        fs::write(&path, &json)?;
        let _ = fs::remove_file(&tmp_path);
    }
    Ok(())
}

/// Scans `bin/<tool>/` and returns all installed version folders sorted newest-first.
pub fn list_installed_versions(tool_id: &str) -> Vec<String> {
    let dir = bin_dir().join(tool_id);
    if !dir.exists() {
        return Vec::new();
    }
    let mut versions: Vec<String> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();

    versions.sort_by(|a, b| compare_versions_desc(a, b));
    versions
}

pub fn compare_versions_desc(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |s: &str| -> Vec<u64> {
        s.trim_start_matches('v')
            .split(|c: char| !c.is_ascii_digit())
            .filter(|p| !p.is_empty())
            .filter_map(|p| p.parse::<u64>().ok())
            .collect()
    };
    let va = parse(a);
    let vb = parse(b);
    vb.cmp(&va)
}

pub fn sync_installed_active_versions(cfg: &mut AppConfig) {
    let tools = [
        "python",
        "php",
        "nginx",
        "apache",
        "caddy",
        "mariadb",
        "postgres",
        "redis",
        "sqlite",
        "node",
        "bun",
        "go",
        "deno",
        "mailpit",
        "composer",
        "uv",
        "adminer",
        "phpmyadmin",
        "heidisql",
    ];
    for tool in tools {
        let installed = list_installed_versions(tool);
        if installed.is_empty() {
            cfg.active_versions.remove(tool);
        } else {
            let needs_set = match cfg.active_versions.get(tool) {
                Some(v) => !installed.contains(v),
                None => true,
            };
            if needs_set {
                cfg.active_versions
                    .insert(tool.to_string(), installed[0].clone());
            }
        }
    }
}

/// Returns the root folder of an active installed runtime (unwrapping single nested folder if present).
pub fn active_tool_root(cfg: &AppConfig, tool_id: &str) -> Option<PathBuf> {
    if validate_safe_segment("tool_id", tool_id).is_err() {
        return None;
    }
    let version = cfg.active_versions.get(tool_id)?;
    if validate_safe_segment("version", version).is_err() {
        return None;
    }
    let base = bin_dir().join(tool_id).join(version);
    if !base.exists() {
        return None;
    }
    Some(unwrap_single_subdir(&base))
}

pub fn unwrap_single_subdir(base: &Path) -> PathBuf {
    let entries: Vec<PathBuf> = fs::read_dir(base)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|x| x.path()))
        .collect();
    if entries.len() == 1 && entries[0].is_dir() {
        entries[0].clone()
    } else {
        base.to_path_buf()
    }
}

/// Finds an executable by filename inside the active tool's root or `bin/` subfolder.
pub fn find_tool_executable(cfg: &AppConfig, tool_id: &str, exe_names: &[&str]) -> Option<PathBuf> {
    let root = active_tool_root(cfg, tool_id)?;
    for name in exe_names {
        let direct = root.join(name);
        if direct.exists() {
            return Some(direct);
        }
        let in_bin = root.join("bin").join(name);
        if in_bin.exists() {
            return Some(in_bin);
        }
        let in_apache_bin = root.join("Apache24").join("bin").join(name);
        if in_apache_bin.exists() {
            return Some(in_apache_bin);
        }
    }
    None
}

/// Returns list of directories to prepend to PATH for all active runtimes.
pub fn active_path_entries(cfg: &AppConfig) -> Vec<PathBuf> {
    let mut entries = Vec::new();
    let tool_order = [
        "python", "uv", "php", "composer", "node", "bun", "go", "deno", "mariadb", "postgres",
        "sqlite", "nginx", "apache", "caddy", "redis", "mailpit", "heidisql",
    ];
    for tool in tool_order {
        if let Some(root) = active_tool_root(cfg, tool) {
            let scripts_sub = root.join("Scripts");
            if scripts_sub.exists() && scripts_sub.is_dir() {
                entries.push(scripts_sub);
            }
            let bin_sub = root.join("bin");
            if bin_sub.exists() && bin_sub.is_dir() {
                entries.push(bin_sub);
            }
            let apache_bin = root.join("Apache24").join("bin");
            if apache_bin.exists() && apache_bin.is_dir() {
                entries.push(apache_bin);
            }
            entries.push(root);
        }
    }
    entries
}

/// Builds an isolated Windows PATH string with DevDock shims & active runtimes prepended.
pub fn build_isolated_path(cfg: &AppConfig) -> String {
    let mut parts: Vec<String> = vec![app_data_dir().join("shims").to_string_lossy().to_string()];
    parts.extend(
        active_path_entries(cfg)
            .into_iter()
            .map(|p| p.to_string_lossy().to_string()),
    );
    if let Ok(existing) = std::env::var("PATH") {
        parts.push(existing);
    }
    parts.join(";")
}

pub fn append_devdock_log(level: &str, message: &str) {
    let log_file = logs_dir().join("devdock.log");
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("[{}] [{}] {}\n", ts, level, message);
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file)
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_safe_segment_rejects_traversal_and_reserved() {
        assert!(validate_safe_segment("tool", "php").is_ok());
        assert!(validate_safe_segment("version", "8.4.5").is_ok());
        assert!(validate_safe_segment("tool", "..").is_err());
        assert!(validate_safe_segment("tool", "../data").is_err());
        assert!(validate_safe_segment("tool", "foo\\bar").is_err());
        assert!(validate_safe_segment("tool", "foo/bar").is_err());
        assert!(validate_safe_segment("tool", "php\0").is_err());
        assert!(validate_safe_segment("tool", "CON").is_err());
        assert!(validate_safe_segment("tool", "nul.txt").is_err());
        assert!(validate_safe_segment("tool", "com1").is_err());
        assert!(validate_safe_segment("tool", "").is_err());
        assert!(validate_safe_segment("tool", "foo.").is_err());
    }

    #[test]
    fn test_validate_config_rejects_bad_ports_and_suffix() {
        let valid = AppConfig::default();
        assert!(validate_config(&valid).is_ok());

        let mut zero_port = AppConfig::default();
        zero_port.ports.http = 0;
        assert!(validate_config(&zero_port).is_err());

        let mut dup_port = AppConfig::default();
        dup_port.ports.https = dup_port.ports.http;
        assert!(validate_config(&dup_port).is_err());

        let mut bad_suffix = AppConfig::default();
        bad_suffix.domain_suffix = "test; evil".to_string();
        assert!(validate_config(&bad_suffix).is_err());

        let mut empty_dir = AppConfig::default();
        empty_dir.projects_dir = "   ".to_string();
        assert!(validate_config(&empty_dir).is_err());

        let mut bad_dir = AppConfig::default();
        bad_dir.projects_dir = "C:\\www\"\nlisten 9999;".to_string();
        assert!(validate_config(&bad_dir).is_err());

        let mut bad_web = AppConfig::default();
        bad_web.active_web_server = "iis".to_string();
        assert!(validate_config(&bad_web).is_err());

        let mut bad_mode = AppConfig::default();
        bad_mode.update_mode = "nightly".to_string();
        assert!(validate_config(&bad_mode).is_err());
    }

    #[test]
    fn test_fuzz_extreme_segments_and_reserved_names() {
        let huge = "a".repeat(10_000);
        assert!(validate_safe_segment("tool", &huge).is_err());
        assert!(validate_safe_segment("tool", "app\u{202E}exe").is_err());
        for reserved in [
            "CON", "PRN", "AUX", "NUL", "COM1", "COM9", "LPT1", "LPT9", "aux.php", "con.test",
        ] {
            assert!(
                validate_safe_segment("project", reserved).is_err(),
                "Reserved name {} must be rejected",
                reserved
            );
        }
        assert!(validate_safe_segment("tool", "foo\r\nbar").is_err());
    }
}
