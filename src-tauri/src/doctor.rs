use crate::config::{AppConfig, active_path_entries, active_tool_root, append_devdock_log};
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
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

pub fn scan_ports(cfg: &AppConfig, managed_pids: &HashSet<u32>) -> Vec<PortEntry> {
    let mut target_ports: HashMap<u16, String> = HashMap::new();
    target_ports.insert(cfg.ports.http, "HTTP (Web Server)".to_string());
    target_ports.insert(cfg.ports.https, "HTTPS (SSL Web Server)".to_string());
    target_ports.insert(cfg.ports.php_cgi, "PHP-CGI".to_string());
    target_ports.insert(cfg.ports.mariadb, "MariaDB / MySQL".to_string());
    target_ports.insert(cfg.ports.redis, "Redis".to_string());
    target_ports.insert(cfg.ports.mailpit_http, "Mailpit Web UI".to_string());
    target_ports.insert(cfg.ports.mailpit_smtp, "Mailpit SMTP".to_string());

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

        let (proc_name, mem_mb) = sys
            .process(Pid::from_u32(pid))
            .map(|p| {
                (
                    p.name().to_string_lossy().to_string(),
                    (p.memory() as f64 / 1_048_576.0 * 10.0).round() / 10.0,
                )
            })
            .unwrap_or_else(|| ("System / Unknown".to_string(), 0.0));

        let is_managed = managed_pids.contains(&pid);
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

pub fn is_windows_path_synced(cfg: &AppConfig) -> bool {
    let entries = active_path_entries(cfg);
    if entries.is_empty() {
        return false;
    }
    let user_path = read_user_path_env().unwrap_or_default().to_lowercase();
    entries
        .iter()
        .all(|p| user_path.contains(&p.to_string_lossy().to_lowercase()))
}

fn read_user_path_env() -> Result<String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "[Environment]::GetEnvironmentVariable('Path', 'User')",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
    }
    #[cfg(not(target_os = "windows"))]
    Ok(String::new())
}

pub fn sync_windows_user_path(cfg: &AppConfig, enable: bool) -> Result<String> {
    let app_bin_prefix = crate::config::bin_dir().to_string_lossy().to_lowercase();
    let current = read_user_path_env().unwrap_or_default();

    // Remove any existing DevDock bin paths first so version switches stay clean
    let mut kept: Vec<String> = current
        .split(';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && !s.to_lowercase().starts_with(&app_bin_prefix))
        .collect();

    if enable {
        let mut new_entries: Vec<String> = active_path_entries(cfg)
            .into_iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect();
        new_entries.extend(kept);
        kept = new_entries;
    }

    let final_path = kept.join(";");
    let escaped = final_path.replace('\'', "''");

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let script = format!(
            "[Environment]::SetEnvironmentVariable('Path', '{}', 'User')",
            escaped
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("Failed to update Windows User PATH")?;
        if !out.status.success() {
            return Err(anyhow!(
                "PowerShell error: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }

    let msg = if enable {
        "Active DevDock runtimes added to Windows User PATH! Open a new terminal to use php/node/composer/mysql anywhere."
    } else {
        "Removed DevDock runtimes from Windows User PATH."
    };
    append_devdock_log("INFO", msg);
    Ok(msg.to_string())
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

pub fn toggle_php_extension(cfg: &AppConfig, ext_name: &str, enable: bool) -> Result<()> {
    let root = active_tool_root(cfg, "php")
        .ok_or_else(|| anyhow!("No active PHP runtime installed."))?;
    let ini_path = root.join("php.ini");
    if !ini_path.exists() {
        return Err(anyhow!("php.ini not found at {}", ini_path.display()));
    }

    let is_zend = ext_name == "opcache" || ext_name == "xdebug";
    let directive = if is_zend { "zend_extension" } else { "extension" };
    let target_key = ext_name.to_lowercase();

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
        ("memory_limit", settings.memory_limit),
        ("upload_max_filesize", settings.upload_max_filesize),
        ("post_max_size", settings.post_max_size),
        ("max_execution_time", settings.max_execution_time),
        ("display_errors", settings.display_errors),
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
