use crate::config::{
    AppConfig, active_tool_root, append_devdock_log, data_dir, etc_dir, is_devdock_binary_path,
    save_config,
};
use crate::state::AppState;
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::net::TcpListener;
use std::process::Command;
use sysinfo::{Pid, ProcessesToUpdate, System};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortEntry {
    pub port: u16,
    pub local_address: String,
    pub pid: u32,
    pub process_name: String,
    pub memory_mb: f64,
    pub conflicts_with: Option<String>,
    pub is_devdock_managed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemTelemetry {
    pub cpu_percent: f32,
    pub memory_used_gb: f64,
    pub memory_total_gb: f64,
    pub path_synced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpExtension {
    pub name: String,
    pub dll_name: String,
    pub enabled: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpIniSettings {
    pub memory_limit: String,
    pub upload_max_filesize: String,
    pub post_max_size: String,
    pub max_execution_time: String,
    pub display_errors: String,
    pub ini_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoResolveReport {
    pub adopted: Vec<String>,
    pub killed: Vec<String>,
    pub shifted: Vec<String>,
    pub unresolved: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub id: String,
    pub title: String,
    pub category: String, // "ports" | "database" | "web" | "php" | "ssl" | "env"
    pub severity: String, // "ok" | "warning" | "error"
    pub summary: String,
    pub fix_label: Option<String>,
    pub auto_fixable: bool,
}

pub fn scan_ports(cfg: &AppConfig, managed_pids: &HashSet<u32>) -> Vec<PortEntry> {
    let mut target_ports: HashMap<u16, String> = HashMap::new();
    target_ports.insert(cfg.ports.http, "HTTP (Web Server)".to_string());
    target_ports.insert(cfg.ports.https, "HTTPS (SSL Web Server)".to_string());
    target_ports.insert(cfg.ports.php_cgi, "PHP-CGI".to_string());
    target_ports.insert(cfg.ports.mariadb, "MariaDB / MySQL".to_string());
    target_ports.insert(cfg.ports.postgres, "PostgreSQL".to_string());
    target_ports.insert(cfg.ports.redis, "Redis".to_string());
    target_ports.insert(cfg.ports.mailpit_http, "Mailpit Web UI".to_string());
    target_ports.insert(cfg.ports.mailpit_smtp, "Mailpit SMTP".to_string());
    target_ports.insert(cfg.ports.adminer, "Adminer Web UI".to_string());
    target_ports.insert(cfg.ports.phpmyadmin, "phpMyAdmin Web UI".to_string());

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let mut cmd = Command::new("netstat");
    cmd.args(["-ano", "-p", "TCP"]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let Ok(output) = cmd.output() else {
        return Vec::new();
    };
    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut seen: HashSet<(u16, u32)> = HashSet::new();
    let mut results = Vec::new();

    for line in stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 5 || cols[0] != "TCP" || cols[3] != "LISTENING" {
            continue;
        }
        let local = cols[1];
        let Some(port_str) = local.rsplit(':').next() else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        let Ok(pid) = cols[4].parse::<u32>() else {
            continue;
        };
        if !seen.insert((port, pid)) {
            continue;
        }

        let (proc_name, mem_mb, exe_is_devdock) = sys
            .process(Pid::from_u32(pid))
            .map(|p| {
                let is_dd = p.exe().map(is_devdock_binary_path).unwrap_or(false);
                (
                    p.name().to_string_lossy().to_string(),
                    (p.memory() as f64 / 1_048_576.0 * 10.0).round() / 10.0,
                    is_dd,
                )
            })
            .unwrap_or_else(|| ("System / Unknown".to_string(), 0.0, false));

        let is_managed = managed_pids.contains(&pid) || exe_is_devdock;
        let conflicts_with = target_ports.get(&port).cloned();

        results.push(PortEntry {
            port,
            local_address: local.to_string(),
            pid,
            process_name: proc_name,
            memory_mb: mem_mb,
            conflicts_with,
            is_devdock_managed: is_managed,
        });
    }

    // Sort: conflicts first (unmanaged on DevDock ports), then DevDock ports, then ascending port
    results.sort_by(|a, b| {
        let score = |e: &PortEntry| -> u8 {
            if e.conflicts_with.is_some() && !e.is_devdock_managed {
                0
            } else if e.conflicts_with.is_some() {
                1
            } else {
                2
            }
        };
        score(a).cmp(&score(b)).then(a.port.cmp(&b.port))
    });

    results
}

pub fn kill_process_by_pid(pid: u32) -> Result<String> {
    if pid <= 4 {
        return Err(anyhow!("Refusing to terminate critical Windows system PID {}", pid));
    }
    if pid == std::process::id() {
        return Err(anyhow!("Refusing to terminate DevDock's own process (PID {})", pid));
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("Failed to execute taskkill")?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(anyhow!(
                "Could not kill PID {} (try running as Admin if it is a system service): {}",
                pid,
                err.trim()
            ));
        }
    }
    append_devdock_log("WARN", &format!("Killed process PID {} via Port Doctor", pid));
    Ok(format!("Process PID {} terminated.", pid))
}

pub fn get_system_telemetry(cfg: &AppConfig) -> SystemTelemetry {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_usage();
    std::thread::sleep(std::time::Duration::from_millis(80));
    sys.refresh_cpu_usage();

    let cpu = sys.global_cpu_usage();
    let used_gb = sys.used_memory() as f64 / 1_073_741_824.0;
    let total_gb = sys.total_memory() as f64 / 1_073_741_824.0;

    SystemTelemetry {
        cpu_percent: (cpu * 10.0).round() / 10.0,
        memory_used_gb: (used_gb * 100.0).round() / 100.0,
        memory_total_gb: (total_gb * 100.0).round() / 100.0,
        path_synced: is_windows_path_synced(cfg),
    }
}

pub fn is_windows_path_synced(_cfg: &AppConfig) -> bool {
    crate::env_manager::is_shims_in_user_path()
}

fn extension_description(name: &str) -> &'static str {
    match name {
        "curl" => "HTTP client library for API & Composer requests",
        "fileinfo" => "MIME type & file content detection",
        "gd" => "Image processing (resize, thumbnails, WebP/PNG/JPEG)",
        "intl" => "Internationalization, locales & currency formatting",
        "mbstring" => "Multibyte UTF-8 string functions (required by Laravel)",
        "mysqli" => "Improved MySQL/MariaDB driver",
        "openssl" => "TLS/SSL encryption & HTTPS support",
        "pdo_mysql" => "PDO driver for MySQL & MariaDB",
        "pdo_pgsql" => "PDO driver for PostgreSQL",
        "pdo_sqlite" => "PDO driver for SQLite",
        "pgsql" => "Native PostgreSQL client extension",
        "sqlite3" => "SQLite3 embedded database driver",
        "zip" => "ZIP archive read/write (used by Composer & Excel exports)",
        "soap" => "SOAP web services client & server",
        "sockets" => "Low-level network socket communication",
        "exif" => "Read camera & image EXIF metadata",
        "ftp" => "FTP file transfer protocol client",
        "ldap" => "Lightweight Directory Access Protocol",
        "opcache" => "Bytecode caching for faster PHP execution",
        "xsl" => "XSLT XML transformations",
        "bz2" => "Bzip2 compression streams",
        "gmp" => "Arbitrary-precision mathematics",
        "sodium" => "Modern cryptography (libsodium)",
        _ => "PHP runtime extension module",
    }
}

pub fn list_php_extensions(cfg: &AppConfig) -> Result<Vec<PhpExtension>> {
    let root = active_tool_root(cfg, "php")
        .ok_or_else(|| anyhow!("No active PHP runtime installed."))?;
    let ini_path = root.join("php.ini");
    let ext_dir = root.join("ext");

    let ini_content = fs::read_to_string(&ini_path).unwrap_or_default();
    let mut enabled_set: HashSet<String> = HashSet::new();
    for line in ini_content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with(';') || trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed
            .strip_prefix("extension=")
            .or_else(|| trimmed.strip_prefix("zend_extension="))
        {
            let clean = rest
                .trim()
                .trim_matches('"')
                .trim_start_matches("php_")
                .trim_end_matches(".dll")
                .to_lowercase();
            enabled_set.insert(clean);
        }
    }

    let mut exts = Vec::new();
    if ext_dir.exists() {
        if let Ok(entries) = fs::read_dir(&ext_dir) {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if fname.starts_with("php_") && fname.ends_with(".dll") {
                    let name = fname
                        .trim_start_matches("php_")
                        .trim_end_matches(".dll")
                        .to_lowercase();
                    let enabled = enabled_set.contains(&name);
                    exts.push(PhpExtension {
                        description: extension_description(&name).to_string(),
                        name,
                        dll_name: fname,
                        enabled,
                    });
                }
            }
        }
    }

    exts.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(exts)
}

fn validate_php_ext_name(ext_name: &str) -> Result<String> {
    let trimmed = ext_name.trim().to_lowercase();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(anyhow!("Invalid PHP extension name: '{}'", ext_name));
    }
    Ok(trimmed)
}

fn validate_php_ini_value(key: &str, val: &str) -> Result<String> {
    let trimmed = val.trim();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return Err(anyhow!("Invalid value length for {}", key));
    }
    if trimmed.chars().any(|c| c.is_control() || c == ';' || c == '=' || c == '"' || c == '\'') {
        return Err(anyhow!("Value for {} contains forbidden characters", key));
    }
    match key {
        "memory_limit" | "upload_max_filesize" | "post_max_size" => {
            if trimmed == "-1" {
                return Ok(trimmed.to_string());
            }
            let (num_part, suffix) = match trimmed.chars().last() {
                Some(c) if matches!(c, 'K' | 'k' | 'M' | 'm' | 'G' | 'g') => {
                    (&trimmed[..trimmed.len() - 1], true)
                }
                _ => (trimmed, false),
            };
            if num_part.is_empty() || !num_part.chars().all(|c| c.is_ascii_digit()) {
                return Err(anyhow!(
                    "Invalid size '{}' for {} (expected e.g. 512M, 128M, or -1)",
                    trimmed,
                    key
                ));
            }
            let _ = suffix;
        }
        "max_execution_time" => {
            if trimmed.parse::<u32>().is_err() {
                return Err(anyhow!(
                    "Invalid max_execution_time '{}' (expected non-negative integer seconds)",
                    trimmed
                ));
            }
        }
        "display_errors" => {
            let lower = trimmed.to_lowercase();
            if !matches!(lower.as_str(), "on" | "off" | "1" | "0" | "stderr" | "stdout") {
                return Err(anyhow!(
                    "Invalid display_errors '{}' (expected On, Off, 1, 0, stderr, or stdout)",
                    trimmed
                ));
            }
        }
        _ => {}
    }
    Ok(trimmed.to_string())
}

pub fn toggle_php_extension(cfg: &AppConfig, ext_name: &str, enable: bool) -> Result<()> {
    let target_key = validate_php_ext_name(ext_name)?;
    let root = active_tool_root(cfg, "php")
        .ok_or_else(|| anyhow!("No active PHP runtime installed."))?;
    let ini_path = root.join("php.ini");
    if !ini_path.exists() {
        return Err(anyhow!("php.ini not found at {}", ini_path.display()));
    }

    let is_zend = target_key == "opcache" || target_key == "xdebug";
    let directive = if is_zend { "zend_extension" } else { "extension" };

    let content = fs::read_to_string(&ini_path)?;
    let mut found = false;
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            let uncommented = trimmed.trim_start_matches(';').trim();
            if let Some(val) = uncommented
                .strip_prefix("extension=")
                .or_else(|| uncommented.strip_prefix("zend_extension="))
            {
                let norm = val
                    .trim()
                    .trim_matches('"')
                    .trim_start_matches("php_")
                    .trim_end_matches(".dll")
                    .to_lowercase();
                if norm == target_key {
                    found = true;
                    return if enable {
                        format!("{}={}", directive, target_key)
                    } else {
                        format!(";{}={}", directive, target_key)
                    };
                }
            }
            line.to_string()
        })
        .collect();

    if !found && enable {
        lines.push(format!("{}={}", directive, target_key));
    }

    fs::write(&ini_path, lines.join("\r\n"))?;
    append_devdock_log(
        "INFO",
        &format!(
            "{} PHP extension '{}'",
            if enable { "Enabled" } else { "Disabled" },
            target_key
        ),
    );
    Ok(())
}

pub fn read_php_ini_settings(cfg: &AppConfig) -> Result<PhpIniSettings> {
    let root = active_tool_root(cfg, "php")
        .ok_or_else(|| anyhow!("No active PHP runtime installed."))?;
    let ini_path = root.join("php.ini");
    let content = fs::read_to_string(&ini_path).unwrap_or_default();

    let get_val = |key: &str, default: &str| -> String {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with(';') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                if k.trim() == key {
                    return v.trim().to_string();
                }
            }
        }
        default.to_string()
    };

    Ok(PhpIniSettings {
        memory_limit: get_val("memory_limit", "512M"),
        upload_max_filesize: get_val("upload_max_filesize", "128M"),
        post_max_size: get_val("post_max_size", "128M"),
        max_execution_time: get_val("max_execution_time", "120"),
        display_errors: get_val("display_errors", "On"),
        ini_path: ini_path.to_string_lossy().to_string(),
    })
}

pub fn update_php_ini_settings(cfg: &AppConfig, settings: PhpIniSettings) -> Result<()> {
    let root = active_tool_root(cfg, "php")
        .ok_or_else(|| anyhow!("No active PHP runtime installed."))?;
    let ini_path = root.join("php.ini");
    let content = fs::read_to_string(&ini_path)?;

    let updates = [
        ("memory_limit", validate_php_ini_value("memory_limit", &settings.memory_limit)?),
        ("upload_max_filesize", validate_php_ini_value("upload_max_filesize", &settings.upload_max_filesize)?),
        ("post_max_size", validate_php_ini_value("post_max_size", &settings.post_max_size)?),
        ("max_execution_time", validate_php_ini_value("max_execution_time", &settings.max_execution_time)?),
        ("display_errors", validate_php_ini_value("display_errors", &settings.display_errors)?),
    ];

    let mut seen: HashSet<&str> = HashSet::new();
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if !trimmed.starts_with(';') {
                if let Some((k, _)) = trimmed.split_once('=') {
                    let key = k.trim();
                    for (uk, uv) in &updates {
                        if key == *uk {
                            seen.insert(*uk);
                            return format!("{} = {}", uk, uv);
                        }
                    }
                }
            }
            line.to_string()
        })
        .collect();

    for (uk, uv) in &updates {
        if !seen.contains(*uk) {
            lines.push(format!("{} = {}", uk, uv));
        }
    }

    fs::write(&ini_path, lines.join("\r\n"))?;
    append_devdock_log("INFO", "Updated php.ini tuning settings");
    Ok(())
}

fn preferred_fallback_start(port: u16) -> u16 {
    match port {
        80 => 8080,
        443 => 8443,
        3306 => 3307,
        5432 => 5433,
        6379 => 6380,
        9000 => 9001,
        8025 => 8026,
        1025 => 1026,
        8088 => 8090,
        8089 => 8091,
        other => other.saturating_add(1),
    }
}

pub fn find_next_free_port(preferred: u16, used_ports: &HashSet<u16>) -> Option<u16> {
    let start = preferred_fallback_start(preferred);
    for offset in 0u16..200 {
        let candidate = start.saturating_add(offset);
        if candidate < 1024 || used_ports.contains(&candidate) {
            continue;
        }
        if !crate::services::is_port_open(candidate)
            && TcpListener::bind(("127.0.0.1", candidate)).is_ok()
            && TcpListener::bind(("0.0.0.0", candidate)).is_ok()
        {
            return Some(candidate);
        }
    }
    None
}

fn collect_configured_ports(cfg: &AppConfig) -> HashSet<u16> {
    [
        cfg.ports.http,
        cfg.ports.https,
        cfg.ports.php_cgi,
        cfg.ports.mariadb,
        cfg.ports.postgres,
        cfg.ports.redis,
        cfg.ports.mailpit_http,
        cfg.ports.mailpit_smtp,
        cfg.ports.adminer,
        cfg.ports.phpmyadmin,
    ]
    .into_iter()
    .collect()
}

fn reassign_port_in_config(cfg: &mut AppConfig, old_port: u16, new_port: u16) -> Option<&'static str> {
    if cfg.ports.http == old_port {
        cfg.ports.http = new_port;
        return Some("HTTP");
    }
    if cfg.ports.https == old_port {
        cfg.ports.https = new_port;
        return Some("HTTPS");
    }
    if cfg.ports.php_cgi == old_port {
        cfg.ports.php_cgi = new_port;
        return Some("PHP-CGI");
    }
    if cfg.ports.mariadb == old_port {
        cfg.ports.mariadb = new_port;
        return Some("MariaDB");
    }
    if cfg.ports.postgres == old_port {
        cfg.ports.postgres = new_port;
        return Some("PostgreSQL");
    }
    if cfg.ports.redis == old_port {
        cfg.ports.redis = new_port;
        return Some("Redis");
    }
    if cfg.ports.mailpit_http == old_port {
        cfg.ports.mailpit_http = new_port;
        return Some("Mailpit UI");
    }
    if cfg.ports.mailpit_smtp == old_port {
        cfg.ports.mailpit_smtp = new_port;
        return Some("Mailpit SMTP");
    }
    if cfg.ports.adminer == old_port {
        cfg.ports.adminer = new_port;
        return Some("Adminer");
    }
    if cfg.ports.phpmyadmin == old_port {
        cfg.ports.phpmyadmin = new_port;
        return Some("phpMyAdmin");
    }
    None
}

/// Automatically resolves all DevDock port conflicts:
/// - Re-adopts orphaned DevDock processes (zero downtime).
/// - In `"smart"` mode: kills killable external blockers, or auto-shifts DevDock's port
///   when blocked by protected Windows System / IIS (PID <= 4) or elevated services.
/// - In `"shift_only"` mode: non-destructively shifts conflicting DevDock ports to free ports.
pub async fn auto_resolve_port_conflicts(
    state: &AppState,
    strategy: &str,
) -> Result<AutoResolveReport> {
    if !matches!(strategy, "smart" | "shift_only") {
        return Err(anyhow!(
            "Invalid auto-resolve strategy '{}'. Expected 'smart' or 'shift_only'.",
            strategy
        ));
    }

    let adopted = crate::services::adopt_orphaned_devdock_processes(state).await;

    let cfg_snapshot = state.config.read().await.clone();
    let pids: HashSet<u32> = state
        .processes
        .read()
        .await
        .values()
        .map(|p| p.pid)
        .collect();

    let entries = tokio::task::spawn_blocking(move || scan_ports(&cfg_snapshot, &pids))
        .await
        .map_err(|e| anyhow!(e.to_string()))?;

    let conflicts: Vec<PortEntry> = entries
        .into_iter()
        .filter(|e| e.conflicts_with.is_some() && !e.is_devdock_managed)
        .collect();

    let mut killed = Vec::new();
    let mut shifted = Vec::new();
    let mut unresolved = Vec::new();
    let mut shifted_ports: HashSet<u16> = HashSet::new();
    let mut ports_changed = false;

    let shift_only = strategy == "shift_only";

    for conflict in conflicts {
        let should_try_kill = !shift_only && conflict.pid > 4 && conflict.pid != std::process::id();
        let killed_ok = if should_try_kill {
            kill_process_by_pid(conflict.pid).is_ok()
        } else {
            false
        };

        if killed_ok {
            killed.push(format!(
                "{} (PID {} on :{})",
                conflict.process_name, conflict.pid, conflict.port
            ));
            continue;
        }

        if !shifted_ports.insert(conflict.port) {
            continue;
        }

        // Fallback (or shift_only mode): shift DevDock's port to a guaranteed free port
        let mut cfg = state.config.write().await;
        let used = collect_configured_ports(&cfg);
        if let Some(new_port) = find_next_free_port(conflict.port, &used) {
            if let Some(label) = reassign_port_in_config(&mut cfg, conflict.port, new_port) {
                ports_changed = true;
                shifted.push(format!(
                    "{}: {} → {} (blocked by {} PID {})",
                    label, conflict.port, new_port, conflict.process_name, conflict.pid
                ));
            }
        } else {
            unresolved.push(format!(
                "Could not find free fallback port for :{} (blocked by {} PID {})",
                conflict.port, conflict.process_name, conflict.pid
            ));
        }
    }

    if ports_changed {
        let cfg = state.config.read().await.clone();
        save_config(&cfg)?;
        let _ = crate::vhosts::regenerate_vhosts(&cfg);
        let _ = crate::services::generate_nginx_config(&cfg);
        let _ = crate::services::generate_mariadb_config(&cfg);
        let _ = crate::services::generate_redis_config(&cfg);
    }

    let total_fixed = adopted.len() + killed.len() + shifted.len();
    let summary = if total_fixed == 0 && unresolved.is_empty() {
        "All ports are already clean — no conflicts to resolve.".to_string()
    } else {
        format!(
            "Resolved {} conflict(s): {} adopted, {} stopped, {} port(s) auto-shifted.",
            total_fixed,
            adopted.len(),
            killed.len(),
            shifted.len()
        )
    };

    append_devdock_log("INFO", &format!("Auto-Resolve Ports ({}): {}", strategy, summary));

    Ok(AutoResolveReport {
        adopted,
        killed,
        shifted,
        unresolved,
        summary,
    })
}

/// Repairs the classic XAMPP "MySQL / MariaDB shutdown unexpectedly" failure:
/// backs up & removes stale lock/crash files (`*.pid`, `tc.log`, `aria_log_control`),
/// initializes an empty data dir if needed, and regenerates `my.ini`.
pub fn repair_mariadb_crash_state(cfg: &AppConfig) -> Result<String> {
    let db_dir = data_dir().join("mariadb");
    fs::create_dir_all(&db_dir)?;

    let mut cleaned = Vec::new();
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let backup_dir = db_dir.join(format!("_recovery_backup_{}", ts));

    if let Ok(entries) = fs::read_dir(&db_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".pid") || name == "tc.log" || name == "aria_log_control" {
                fs::create_dir_all(&backup_dir)?;
                let _ = fs::copy(&p, backup_dir.join(entry.file_name()));
                let _ = fs::remove_file(&p);
                cleaned.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }

    // Re-initialize if MariaDB data directory has no mysql/ system database
    if !db_dir.join("mysql").exists() {
        if let Some(root) = active_tool_root(cfg, "mariadb") {
            let installer = [
                root.join("bin").join("mariadb-install-db.exe"),
                root.join("bin").join("mysql_install_db.exe"),
            ]
            .into_iter()
            .find(|p| p.exists());

            if let Some(exe) = installer {
                let mut cmd = Command::new(exe);
                cmd.arg(format!("--datadir={}", db_dir.to_string_lossy()));
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let _ = cmd.output();
                cleaned.push("initialized data/mariadb".to_string());
            }
        }
    }

    let _ = crate::services::generate_mariadb_config(cfg);

    let msg = if cleaned.is_empty() {
        "MariaDB data directory & my.ini verified healthy.".to_string()
    } else {
        format!("MariaDB repaired: cleaned/reset [{}].", cleaned.join(", "))
    };
    append_devdock_log("INFO", &msg);
    Ok(msg)
}

/// Repairs missing `php.ini` or disabled essential PHP extensions (Laravel/WordPress/Composer).
pub fn repair_php_health(cfg: &AppConfig) -> Result<String> {
    let root = active_tool_root(cfg, "php")
        .ok_or_else(|| anyhow!("No active PHP runtime installed."))?;
    let ini_path = root.join("php.ini");
    let mut actions = Vec::new();

    if !ini_path.exists() {
        let dev_ini = root.join("php.ini-development");
        let prod_ini = root.join("php.ini-production");
        let src = if dev_ini.exists() {
            Some(dev_ini)
        } else if prod_ini.exists() {
            Some(prod_ini)
        } else {
            None
        };
        if let Some(template) = src {
            let mut content = fs::read_to_string(template)?;
            content = content
                .replace(";extension_dir = \"ext\"", "extension_dir = \"ext\"")
                .replace("memory_limit = 128M", "memory_limit = 512M")
                .replace("upload_max_filesize = 2M", "upload_max_filesize = 128M")
                .replace("post_max_size = 8M", "post_max_size = 128M");
            fs::write(&ini_path, content)?;
            actions.push("created php.ini".to_string());
        } else {
            fs::write(
                &ini_path,
                "extension_dir = \"ext\"\r\nmemory_limit = 512M\r\nupload_max_filesize = 128M\r\npost_max_size = 128M\r\n",
            )?;
            actions.push("generated minimal php.ini".to_string());
        }
    }

    let essential = ["curl", "fileinfo", "mbstring", "openssl", "pdo_mysql", "zip"];
    let exts = list_php_extensions(cfg).unwrap_or_default();
    for req in essential {
        if let Some(ext) = exts.iter().find(|e| e.name == req && !e.enabled) {
            let _ = toggle_php_extension(cfg, &ext.name, true);
            actions.push(format!("enabled {}", req));
        }
    }

    let msg = if actions.is_empty() {
        "PHP configuration and essential extensions are healthy.".to_string()
    } else {
        format!("PHP repaired: {}.", actions.join(", "))
    };
    append_devdock_log("INFO", &msg);
    Ok(msg)
}

/// Runs a comprehensive XAMPP-killer health check across ports, MariaDB, PostgreSQL,
/// Nginx, PHP, Local SSL Root CA, and Windows Auto-Shim PATH.
pub fn run_stack_diagnostics(
    cfg: &AppConfig,
    managed_pids: &HashSet<u32>,
) -> Vec<DiagnosticIssue> {
    let mut issues = Vec::new();

    // 1. Port Conflicts
    let ports = scan_ports(cfg, managed_pids);
    let conflicts: Vec<&PortEntry> = ports
        .iter()
        .filter(|p| p.conflicts_with.is_some() && !p.is_devdock_managed)
        .collect();
    if conflicts.is_empty() {
        issues.push(DiagnosticIssue {
            id: "port-conflicts".to_string(),
            title: "TCP Port Availability".to_string(),
            category: "ports".to_string(),
            severity: "ok".to_string(),
            summary: "All DevDock ports (HTTP, HTTPS, PHP, DB, Redis, Mailpit) are free or managed by DevDock.".to_string(),
            fix_label: None,
            auto_fixable: false,
        });
    } else {
        let details: Vec<String> = conflicts
            .iter()
            .map(|c| format!(":{} ({} PID {})", c.port, c.process_name, c.pid))
            .collect();
        issues.push(DiagnosticIssue {
            id: "port-conflicts".to_string(),
            title: format!("{} Port Conflict(s) Blocking Stack", conflicts.len()),
            category: "ports".to_string(),
            severity: "error".to_string(),
            summary: format!("Blocked ports: {}. Auto-Resolve can stop blockers or shift protected System/IIS ports.", details.join(", ")),
            fix_label: Some("Auto-Resolve Ports".to_string()),
            auto_fixable: true,
        });
    }

    // 2. MariaDB Crash / Lock Health (Classic XAMPP "MySQL shutdown unexpectedly")
    if cfg.active_versions.contains_key("mariadb") {
        let db_dir = data_dir().join("mariadb");
        let db_running = crate::services::is_port_open(cfg.ports.mariadb);
        let uninitialized = !db_dir.join("mysql").exists();
        let has_stale_locks = !db_running
            && fs::read_dir(&db_dir)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .any(|e| {
                    let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                    n.ends_with(".pid") || n == "tc.log"
                });

        if uninitialized {
            issues.push(DiagnosticIssue {
                id: "mariadb-recovery".to_string(),
                title: "MariaDB Data Directory Uninitialized".to_string(),
                category: "database".to_string(),
                severity: "warning".to_string(),
                summary: "System tables in data/mariadb are missing — MariaDB may fail to start until initialized.".to_string(),
                fix_label: Some("Initialize MariaDB".to_string()),
                auto_fixable: true,
            });
        } else if has_stale_locks {
            issues.push(DiagnosticIssue {
                id: "mariadb-recovery".to_string(),
                title: "MariaDB Stale Crash Lock Detected".to_string(),
                category: "database".to_string(),
                severity: "warning".to_string(),
                summary: "Stale .pid / tc.log files found while MariaDB is stopped (common cause of 'MySQL shutdown unexpectedly').".to_string(),
                fix_label: Some("Repair MariaDB".to_string()),
                auto_fixable: true,
            });
        } else {
            issues.push(DiagnosticIssue {
                id: "mariadb-recovery".to_string(),
                title: "MariaDB / MySQL Health".to_string(),
                category: "database".to_string(),
                severity: "ok".to_string(),
                summary: "Persistent data volume and lock state are clean.".to_string(),
                fix_label: None,
                auto_fixable: false,
            });
        }
    }

    // 3. PostgreSQL Stale Lock
    if cfg.active_versions.contains_key("postgres") {
        let pg_pid = data_dir().join("postgres").join("postmaster.pid");
        let pg_running = crate::services::is_port_open(cfg.ports.postgres);
        if pg_pid.exists() && !pg_running {
            issues.push(DiagnosticIssue {
                id: "postgres-lock".to_string(),
                title: "PostgreSQL Stale postmaster.pid Lock".to_string(),
                category: "database".to_string(),
                severity: "warning".to_string(),
                summary: "A leftover postmaster.pid file is preventing PostgreSQL from starting cleanly.".to_string(),
                fix_label: Some("Clear Stale Lock".to_string()),
                auto_fixable: true,
            });
        } else {
            issues.push(DiagnosticIssue {
                id: "postgres-lock".to_string(),
                title: "PostgreSQL Health".to_string(),
                category: "database".to_string(),
                severity: "ok".to_string(),
                summary: "PostgreSQL lock state is clean.".to_string(),
                fix_label: None,
                auto_fixable: false,
            });
        }
    }

    // 4. Nginx Stale PID / Config
    if cfg.active_versions.contains_key("nginx") {
        let nginx_pid = etc_dir().join("nginx").join("nginx.pid");
        let nginx_running = crate::services::is_port_open(cfg.ports.http);
        if nginx_pid.exists() && !nginx_running {
            issues.push(DiagnosticIssue {
                id: "nginx-lock".to_string(),
                title: "Nginx Stale PID File".to_string(),
                category: "web".to_string(),
                severity: "warning".to_string(),
                summary: "Stale nginx.pid found while Nginx is stopped. Clean it to avoid startup errors.".to_string(),
                fix_label: Some("Clean & Rebuild Config".to_string()),
                auto_fixable: true,
            });
        } else {
            issues.push(DiagnosticIssue {
                id: "nginx-lock".to_string(),
                title: "Nginx Configuration".to_string(),
                category: "web".to_string(),
                severity: "ok".to_string(),
                summary: "Nginx PID and virtual host configs are healthy.".to_string(),
                fix_label: None,
                auto_fixable: false,
            });
        }
    }

    // 5. PHP php.ini & Essential Extensions
    if let Some(php_root) = active_tool_root(cfg, "php") {
        let ini_exists = php_root.join("php.ini").exists();
        let exts = list_php_extensions(cfg).unwrap_or_default();
        let missing_essential: Vec<&str> = ["curl", "fileinfo", "mbstring", "openssl", "pdo_mysql"]
            .into_iter()
            .filter(|req| exts.iter().any(|e| e.name == *req && !e.enabled))
            .collect();

        if !ini_exists || !missing_essential.is_empty() {
            issues.push(DiagnosticIssue {
                id: "php-ini".to_string(),
                title: if !ini_exists {
                    "Missing php.ini Configuration".to_string()
                } else {
                    format!("{} Essential PHP Extension(s) Disabled", missing_essential.len())
                },
                category: "php".to_string(),
                severity: "warning".to_string(),
                summary: if !ini_exists {
                    "php.ini is missing in your active PHP runtime.".to_string()
                } else {
                    format!(
                        "Laravel, WordPress & Composer need: {}.",
                        missing_essential.join(", ")
                    )
                },
                fix_label: Some("Repair PHP Config".to_string()),
                auto_fixable: true,
            });
        } else {
            issues.push(DiagnosticIssue {
                id: "php-ini".to_string(),
                title: "PHP & Essential Extensions".to_string(),
                category: "php".to_string(),
                severity: "ok".to_string(),
                summary: "php.ini exists and all essential web extensions are enabled.".to_string(),
                fix_label: None,
                auto_fixable: false,
            });
        }
    }

    // 6. Local HTTPS Root CA Trust
    let ssl = crate::vhosts::get_ssl_status();
    if !ssl.ca_trusted {
        issues.push(DiagnosticIssue {
            id: "ssl-ca".to_string(),
            title: "Local HTTPS Root CA Not Trusted".to_string(),
            category: "ssl".to_string(),
            severity: "warning".to_string(),
            summary: "Browsers will show HTTPS warnings on https://*.test until DevDock Root CA is trusted.".to_string(),
            fix_label: Some("Trust Root CA".to_string()),
            auto_fixable: true,
        });
    } else {
        issues.push(DiagnosticIssue {
            id: "ssl-ca".to_string(),
            title: "Local HTTPS Root CA".to_string(),
            category: "ssl".to_string(),
            severity: "ok".to_string(),
            summary: "DevDock Root CA is trusted by Windows & browsers.".to_string(),
            fix_label: None,
            auto_fixable: false,
        });
    }

    // 7. Auto-Shim Windows User PATH
    if !crate::env_manager::is_shims_in_user_path() {
        issues.push(DiagnosticIssue {
            id: "auto-shim-path".to_string(),
            title: "Global CLI Auto-Shim PATH Disabled".to_string(),
            category: "env".to_string(),
            severity: "warning".to_string(),
            summary: "Commands like php, composer, node, and python won't resolve globally in terminals until enabled.".to_string(),
            fix_label: Some("Enable Auto-Shim PATH".to_string()),
            auto_fixable: true,
        });
    } else {
        issues.push(DiagnosticIssue {
            id: "auto-shim-path".to_string(),
            title: "Global CLI Auto-Shim PATH".to_string(),
            category: "env".to_string(),
            severity: "ok".to_string(),
            summary: "DevDock shims are active in Windows User PATH.".to_string(),
            fix_label: None,
            auto_fixable: false,
        });
    }

    issues
}

pub async fn fix_diagnostic_issue(state: &AppState, issue_id: &str) -> Result<String> {
    match issue_id {
        "port-conflicts" => {
            let report = auto_resolve_port_conflicts(state, "smart").await?;
            Ok(report.summary)
        }
        "mariadb-recovery" => {
            let _ = crate::services::stop_service(state, "mariadb").await;
            let cfg = state.config.read().await.clone();
            tokio::task::spawn_blocking(move || repair_mariadb_crash_state(&cfg))
                .await
                .map_err(|e| anyhow!(e.to_string()))?
        }
        "postgres-lock" => {
            crate::services::cleanup_stale_pid_files("postgres");
            Ok("Cleared stale PostgreSQL postmaster.pid lock file.".to_string())
        }
        "nginx-lock" => {
            crate::services::cleanup_stale_pid_files("nginx");
            let cfg = state.config.read().await.clone();
            let _ = crate::vhosts::regenerate_vhosts(&cfg);
            let _ = crate::services::generate_nginx_config(&cfg);
            Ok("Cleaned stale Nginx PID and regenerated Nginx configs.".to_string())
        }
        "php-ini" => {
            let cfg = state.config.read().await.clone();
            let msg = repair_php_health(&cfg)?;
            if state.processes.read().await.contains_key("php") {
                let _ = crate::services::restart_service(state, "php").await;
            }
            Ok(msg)
        }
        "ssl-ca" => crate::vhosts::trust_root_ca(),
        "auto-shim-path" => {
            let cfg = state.config.read().await.clone();
            tokio::task::spawn_blocking(move || crate::env_manager::set_shims_in_user_path(&cfg, true))
                .await
                .map_err(|e| anyhow!(e.to_string()))?
        }
        _ => Err(anyhow!("Unknown diagnostic issue id: '{}'", issue_id)),
    }
}

pub async fn auto_fix_all_issues(state: &AppState) -> Result<Vec<String>> {
    let _ = crate::services::adopt_orphaned_devdock_processes(state).await;
    let cfg = state.config.read().await.clone();
    let pids: HashSet<u32> = state
        .processes
        .read()
        .await
        .values()
        .map(|p| p.pid)
        .collect();
    let issues = tokio::task::spawn_blocking(move || run_stack_diagnostics(&cfg, &pids))
        .await
        .map_err(|e| anyhow!(e.to_string()))?;

    let mut results = Vec::new();
    for issue in issues.into_iter().filter(|i| i.auto_fixable && i.severity != "ok") {
        match fix_diagnostic_issue(state, &issue.id).await {
            Ok(msg) => results.push(msg),
            Err(e) => results.push(format!("{} failed: {}", issue.title, e)),
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kill_process_blocks_system_and_self_pid() {
        assert!(kill_process_by_pid(0).is_err());
        assert!(kill_process_by_pid(4).is_err());
        assert!(kill_process_by_pid(std::process::id()).is_err());
    }

    #[test]
    fn test_php_extension_and_ini_validation_blocks_injection() {
        assert!(validate_php_ext_name("pdo_mysql").is_ok());
        assert!(validate_php_ext_name("curl\r\nauto_prepend_file=evil.php").is_err());
        assert!(validate_php_ext_name("../evil").is_err());

        assert!(validate_php_ini_value("memory_limit", "512M").is_ok());
        assert!(validate_php_ini_value("memory_limit", "-1").is_ok());
        assert!(validate_php_ini_value("memory_limit", "512M\nauto_prepend_file=x").is_err());
        assert!(validate_php_ini_value("max_execution_time", "120").is_ok());
        assert!(validate_php_ini_value("max_execution_time", "-5").is_err());
        assert!(validate_php_ini_value("display_errors", "On").is_ok());
        assert!(validate_php_ini_value("display_errors", "On; evil").is_err());
    }

    #[test]
    fn test_find_next_free_port_skips_used_ports() {
        let mut used = HashSet::new();
        used.insert(8080);
        used.insert(8081);
        let found = find_next_free_port(80, &used).expect("should find a free port");
        assert!(found >= 8082);
        assert!(!used.contains(&found));
    }

    #[test]
    fn test_preferred_fallback_ports() {
        assert_eq!(preferred_fallback_start(80), 8080);
        assert_eq!(preferred_fallback_start(443), 8443);
        assert_eq!(preferred_fallback_start(3306), 3307);
        assert_eq!(preferred_fallback_start(9000), 9001);
    }

    #[test]
    fn test_find_next_free_port_stress_50_blocked() {
        let mut used = HashSet::new();
        for p in 8080u16..8130u16 {
            used.insert(p);
        }
        let found = find_next_free_port(80, &used).expect("should find free port past 50 blocked");
        assert!(found >= 8130);
        assert!(!used.contains(&found));
    }

    #[test]
    fn test_reassign_port_updates_matching_service() {
        let mut cfg = AppConfig::default();
        assert_eq!(reassign_port_in_config(&mut cfg, 80, 8080), Some("HTTP"));
        assert_eq!(cfg.ports.http, 8080);
        assert_eq!(reassign_port_in_config(&mut cfg, 3306, 3307), Some("MariaDB"));
        assert_eq!(cfg.ports.mariadb, 3307);
        assert_eq!(reassign_port_in_config(&mut cfg, 12345, 12346), None);
    }
}
