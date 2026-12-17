use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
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
    pub minimize_to_tray: bool,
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
            minimize_to_tray: true,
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

pub fn load_config() -> AppConfig {
    let path = config_path();
    let mut cfg = if path.exists() {
        fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<AppConfig>(&raw).ok())
            .unwrap_or_default()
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
    fs::write(&path, json)?;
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
    let version = cfg.active_versions.get(tool_id)?;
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
