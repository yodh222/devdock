use crate::config::{
    AppConfig, active_tool_root, append_devdock_log, build_isolated_path, data_dir, etc_dir,
    find_tool_executable, is_devdock_binary_path, logs_dir, tmp_dir,
};
use crate::state::{AppState, RunningProcess};
use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessesToUpdate, System};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub running: bool,
    pub pid: Option<u32>,
    pub port: u16,
    pub extra_port: Option<u16>,
    pub memory_mb: f64,
    pub uptime_secs: u64,
    pub description: String,
}

fn port_for_service(cfg: &AppConfig, service_id: &str) -> u16 {
    match service_id {
        "nginx" | "apache" | "caddy" => cfg.ports.http,
        "php" => cfg.ports.php_cgi,
        "mariadb" => cfg.ports.mariadb,
        "postgres" => cfg.ports.postgres,
        "redis" => cfg.ports.redis,
        "mailpit" => cfg.ports.mailpit_http,
        "adminer" => cfg.ports.adminer,
        "phpmyadmin" => cfg.ports.phpmyadmin,
        _ => 0,
    }
}

pub fn service_id_for_exe_name(exe_name: &str) -> Option<&'static str> {
    match exe_name.to_ascii_lowercase().as_str() {
        "nginx.exe" => Some("nginx"),
        "httpd.exe" => Some("apache"),
        "php-cgi.exe" => Some("php"),
        "mariadbd.exe" | "mysqld.exe" => Some("mariadb"),
        "postgres.exe" => Some("postgres"),
        "redis-server.exe" => Some("redis"),
        "mailpit.exe" => Some("mailpit"),
        _ => None,
    }
}

/// Adopts any running processes whose executable lives inside `%LOCALAPPDATA%\DevDock\bin\`.
/// This seamlessly re-attaches services that survived a DevDock restart or upgrade so they
/// are never misclassified as external port conflicts and can be stopped/restarted cleanly.
pub async fn adopt_orphaned_devdock_processes(state: &AppState) -> Vec<String> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let mut procs = state.processes.write().await;
    let mut adopted = Vec::new();

    for (pid, proc_info) in sys.processes() {
        let Some(exe_path) = proc_info.exe() else {
            continue;
        };
        if !is_devdock_binary_path(exe_path) {
            continue;
        }
        let exe_name = proc_info.name().to_string_lossy();
        let Some(svc_id) = service_id_for_exe_name(&exe_name) else {
            continue;
        };
        if !procs.contains_key(svc_id) {
            procs.insert(
                svc_id.to_string(),
                RunningProcess {
                    pid: pid.as_u32(),
                    started_at: Instant::now(),
                    child: None,
                },
            );
            adopted.push(format!("{} (PID {})", svc_id, pid.as_u32()));
        }
    }

    if !adopted.is_empty() {
        append_devdock_log(
            "INFO",
            &format!("Adopted existing DevDock processes: {}", adopted.join(", ")),
        );
    }
    adopted
}

/// Removes stale PID/lock files left behind after an abrupt shutdown (common XAMPP issue).
pub fn cleanup_stale_pid_files(service_id: &str) {
    match service_id {
        "nginx" => {
            let pid = etc_dir().join("nginx").join("nginx.pid");
            if pid.exists() {
                let _ = fs::remove_file(pid);
            }
        }
        "postgres" => {
            let pid = data_dir().join("postgres").join("postmaster.pid");
            if pid.exists() {
                let _ = fs::remove_file(pid);
            }
        }
        "mariadb" => {
            let db_dir = data_dir().join("mariadb");
            if let Ok(entries) = fs::read_dir(&db_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                    if name.ends_with(".pid") || name == "tc.log" {
                        let _ = fs::remove_file(p);
                    }
                }
            }
        }
        _ => {}
    }
}

pub fn is_port_open(port: u16) -> bool {
    if port == 0 {
        return false;
    }
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    TcpStream::connect_timeout(&addr, Duration::from_millis(120)).is_ok()
}

pub async fn get_services_status(state: &AppState) -> Vec<ServiceStatus> {
    let cfg = state.config.read().await.clone();
    let mut procs = state.processes.write().await;

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    procs.retain(|_, rp| {
        if let Some(ref mut child) = rp.child {
            if let Ok(Some(_)) = child.try_wait() {
                return false;
            }
        }
        sys.process(Pid::from_u32(rp.pid)).is_some()
    });

    // Auto-adopt any running DevDock binaries not yet tracked in memory
    for (pid, proc_info) in sys.processes() {
        let Some(exe_path) = proc_info.exe() else {
            continue;
        };
        if !is_devdock_binary_path(exe_path) {
            continue;
        }
        let exe_name = proc_info.name().to_string_lossy();
        if let Some(svc_id) = service_id_for_exe_name(&exe_name) {
            procs.entry(svc_id.to_string()).or_insert_with(|| RunningProcess {
                pid: pid.as_u32(),
                started_at: Instant::now(),
                child: None,
            });
        }
    }

    let defs = [
        (
            "nginx",
            "Nginx",
            "HTTP & HTTPS web server",
            Some(cfg.ports.https),
        ),
        (
            "apache",
            "Apache HTTP",
            "Classic Apache Win64 web server",
            Some(cfg.ports.https),
        ),
        (
            "php",
            "PHP-CGI",
            "FastCGI application server",
            None,
        ),
        (
            "mariadb",
            "MariaDB",
            "MySQL-compatible relational database",
            None,
        ),
        (
            "postgres",
            "PostgreSQL",
            "Advanced relational & vector database",
            None,
        ),
        (
            "redis",
            "Redis",
            "In-memory cache & queue store",
            None,
        ),
        (
            "mailpit",
            "Mailpit",
            "Local SMTP catcher & web inbox",
            Some(cfg.ports.mailpit_smtp),
        ),
    ];

    defs.iter()
        .map(|(id, name, desc, extra_port)| {
            let version = cfg.active_versions.get(*id).cloned();
            let installed = version.is_some();
            let port = port_for_service(&cfg, id);

            let (running, pid, memory_mb, uptime_secs) = if let Some(rp) = procs.get(*id) {
                let mem = sys
                    .process(Pid::from_u32(rp.pid))
                    .map(|p| p.memory() as f64 / 1_048_576.0)
                    .unwrap_or(0.0);
                (true, Some(rp.pid), mem, rp.started_at.elapsed().as_secs())
            } else if installed && is_port_open(port) {
                (true, None, 0.0, 0)
            } else {
                (false, None, 0.0, 0)
            };

            ServiceStatus {
                id: id.to_string(),
                name: name.to_string(),
                installed,
                version,
                running,
                pid,
                port,
                extra_port: *extra_port,
                memory_mb: (memory_mb * 10.0).round() / 10.0,
                uptime_secs,
                description: desc.to_string(),
            }
        })
        .collect()
}

pub fn generate_nginx_config(cfg: &AppConfig) -> Result<PathBuf> {
    let nginx_etc = etc_dir().join("nginx");
    let sites_dir = nginx_etc.join("sites-enabled");
    fs::create_dir_all(&sites_dir)?;
    let log_dir = logs_dir();
    fs::create_dir_all(&log_dir)?;

    let nginx_tmp = tmp_dir().join("nginx");
    for sub in ["client_body", "proxy", "fastcgi", "uwsgi", "scgi"] {
        fs::create_dir_all(nginx_tmp.join(sub))?;
    }

    let mime_src = active_tool_root(cfg, "nginx")
        .map(|r| r.join("conf").join("mime.types"))
        .filter(|p| p.exists());

    let mime_dest = nginx_etc.join("mime.types");
    if let Some(src) = mime_src {
        let _ = fs::copy(src, &mime_dest);
    } else if !mime_dest.exists() {
        fs::write(
            &mime_dest,
            "types {\n  text/html html htm shtml;\n  text/css css;\n  application/javascript js mjs;\n  application/json json;\n  image/png png;\n  image/jpeg jpeg jpg;\n  image/svg+xml svg;\n  image/webp webp;\n  font/woff2 woff2;\n}\n",
        )?;
    }

    if cfg.projects_dir.chars().any(|c| c == '"' || c == '\0' || c.is_control()) {
        return Err(anyhow!("Projects directory path contains characters forbidden in nginx.conf"));
    }
    let fwd = |p: &PathBuf| p.to_string_lossy().replace('\\', "/");
    let sites_glob = format!("{}/*.conf", fwd(&sites_dir));
    let www_root = cfg.projects_dir.replace('\\', "/");
    let err_log = fwd(&log_dir.join("nginx-error.log"));
    let acc_log = fwd(&log_dir.join("nginx-access.log"));
    let pid_file = fwd(&etc_dir().join("nginx").join("nginx.pid"));
    let mime_path = fwd(&mime_dest);
    let body_tmp = fwd(&nginx_tmp.join("client_body"));
    let proxy_tmp = fwd(&nginx_tmp.join("proxy"));
    let fcgi_tmp = fwd(&nginx_tmp.join("fastcgi"));
    let uwsgi_tmp = fwd(&nginx_tmp.join("uwsgi"));
    let scgi_tmp = fwd(&nginx_tmp.join("scgi"));

    let conf = format!(
        r#"worker_processes  auto;
error_log  "{err_log}" warn;
pid        "{pid_file}";

events {{
    worker_connections  1024;
}}

http {{
    include       "{mime_path}";
    default_type  application/octet-stream;
    access_log    "{acc_log}";

    client_body_temp_path "{body_tmp}";
    proxy_temp_path       "{proxy_tmp}";
    fastcgi_temp_path     "{fcgi_tmp}";
    uwsgi_temp_path       "{uwsgi_tmp}";
    scgi_temp_path        "{scgi_tmp}";

    sendfile      on;
    keepalive_timeout  65;
    client_max_body_size 128M;
    server_names_hash_bucket_size 128;

    # Default localhost catch-all
    server {{
        listen       {http_port} default_server;
        server_name  localhost 127.0.0.1;
        root         "{www_root}";
        index        index.php index.html index.htm;
        autoindex    on;

        location / {{
            try_files $uri $uri/ /index.php?$query_string;
        }}

        location ~ \.php$ {{
            fastcgi_pass   127.0.0.1:{php_port};
            fastcgi_index  index.php;
            fastcgi_param  SCRIPT_FILENAME $document_root$fastcgi_script_name;
            fastcgi_param  QUERY_STRING $query_string;
            fastcgi_param  REQUEST_METHOD $request_method;
            fastcgi_param  CONTENT_TYPE $content_type;
            fastcgi_param  CONTENT_LENGTH $content_length;
            fastcgi_param  SCRIPT_NAME $fastcgi_script_name;
            fastcgi_param  REQUEST_URI $request_uri;
            fastcgi_param  DOCUMENT_URI $document_uri;
            fastcgi_param  DOCUMENT_ROOT $document_root;
            fastcgi_param  SERVER_PROTOCOL $server_protocol;
            fastcgi_param  REMOTE_ADDR $remote_addr;
            fastcgi_param  REMOTE_PORT $remote_port;
            fastcgi_param  SERVER_ADDR $server_addr;
            fastcgi_param  SERVER_PORT $server_port;
            fastcgi_param  SERVER_NAME $server_name;
        }}
    }}

    include "{sites_glob}";
}}
"#,
        err_log = err_log,
        pid_file = pid_file,
        mime_path = mime_path,
        acc_log = acc_log,
        body_tmp = body_tmp,
        proxy_tmp = proxy_tmp,
        fcgi_tmp = fcgi_tmp,
        uwsgi_tmp = uwsgi_tmp,
        scgi_tmp = scgi_tmp,
        http_port = cfg.ports.http,
        www_root = www_root,
        php_port = cfg.ports.php_cgi,
        sites_glob = sites_glob
    );

    let conf_path = nginx_etc.join("nginx.conf");
    fs::write(&conf_path, conf)?;
    Ok(conf_path)
}

pub fn generate_mariadb_config(cfg: &AppConfig) -> Result<PathBuf> {
    let mysql_etc = etc_dir().join("mysql");
    fs::create_dir_all(&mysql_etc)?;
    let db_data = data_dir().join("mariadb");
    fs::create_dir_all(&db_data)?;
    let log_file = logs_dir().join("mariadb.log");

    let fwd = |p: &PathBuf| p.to_string_lossy().replace('\\', "/");
    let conf = format!(
        r#"[mysqld]
port={port}
bind-address=127.0.0.1
datadir="{datadir}"
log-error="{log_file}"
character-set-server=utf8mb4
collation-server=utf8mb4_unicode_ci
max_allowed_packet=64M
innodb_buffer_pool_size=256M
skip-name-resolve
"#,
        port = cfg.ports.mariadb,
        datadir = fwd(&db_data),
        log_file = fwd(&log_file)
    );

    let ini_path = mysql_etc.join("my.ini");
    fs::write(&ini_path, conf)?;
    Ok(ini_path)
}

pub fn generate_redis_config(cfg: &AppConfig) -> Result<PathBuf> {
    let redis_etc = etc_dir().join("redis");
    fs::create_dir_all(&redis_etc)?;
    let redis_data = data_dir().join("redis");
    fs::create_dir_all(&redis_data)?;
    let log_file = logs_dir().join("redis.log");

    let fwd = |p: &PathBuf| p.to_string_lossy().replace('\\', "/");
    let conf = format!(
        r#"bind 127.0.0.1
port {port}
dir "{dir}"
logfile "{logfile}"
maxmemory 256mb
maxmemory-policy allkeys-lru
"#,
        port = cfg.ports.redis,
        dir = fwd(&redis_data),
        logfile = fwd(&log_file)
    );

    let conf_path = redis_etc.join("redis.conf");
    fs::write(&conf_path, conf)?;
    Ok(conf_path)
}

fn open_log_file(name: &str) -> Result<Stdio> {
    fs::create_dir_all(logs_dir())?;
    let path = logs_dir().join(name);
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    Ok(Stdio::from(file))
}

pub async fn start_service(state: &AppState, service_id: &str) -> Result<()> {
    // First adopt any orphaned DevDock processes so we don't spawn duplicates
    let _ = adopt_orphaned_devdock_processes(state).await;

    {
        let procs = state.processes.read().await;
        if procs.contains_key(service_id) {
            return Ok(());
        }
    }

    // Auto-resolve external port conflicts if enabled in Settings
    {
        let auto_resolve = state.config.read().await.auto_resolve_conflicts;
        if auto_resolve {
            let port_now = {
                let guard = state.config.read().await;
                port_for_service(&guard, service_id)
            };
            if port_now != 0 && is_port_open(port_now) {
                let _ = crate::doctor::auto_resolve_port_conflicts(state, "smart").await;
                // Re-check if adoption attached this service
                if state.processes.read().await.contains_key(service_id) {
                    return Ok(());
                }
            }
        }
    }

    cleanup_stale_pid_files(service_id);
    let cfg = state.config.read().await.clone();

    let port = port_for_service(&cfg, service_id);
    if port == 0 {
        return Err(anyhow!(
            "Cannot start '{}' because its configured port is invalid (0) or unknown.",
            service_id
        ));
    }
    let isolated_path = build_isolated_path(&cfg);

    let child = match service_id {
        "nginx" => {
            let exe = find_tool_executable(&cfg, "nginx", &["nginx.exe"])
                .ok_or_else(|| anyhow!("Nginx is not installed. Install it in Runtimes first."))?;
            let root = active_tool_root(&cfg, "nginx")
                .ok_or_else(|| anyhow!("Nginx installation directory is missing."))?;
            let _ = crate::vhosts::regenerate_vhosts(&cfg);
            let conf = generate_nginx_config(&cfg)?;
            // Trailing slash on -p is critical for Nginx on Windows!
            let mut prefix = root.to_string_lossy().replace('\\', "/");
            if !prefix.ends_with('/') {
                prefix.push('/');
            }
            let conf_fwd = conf.to_string_lossy().replace('\\', "/");
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root)
                .args(["-p", &prefix, "-c", &conf_fwd])
                .env("PATH", &isolated_path)
                .stdout(open_log_file("nginx-access.log")?)
                .stderr(open_log_file("nginx-error.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start Nginx")?
        }
        "apache" => {
            let exe = find_tool_executable(&cfg, "apache", &["httpd.exe"])
                .ok_or_else(|| anyhow!("Apache is not installed. Install it in Runtimes first."))?;
            let root = active_tool_root(&cfg, "apache")
                .ok_or_else(|| anyhow!("Apache installation directory is missing."))?;
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root)
                .env("PATH", &isolated_path)
                .stdout(open_log_file("apache-access.log")?)
                .stderr(open_log_file("apache-error.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start Apache")?
        }
        "php" => {
            let exe = find_tool_executable(&cfg, "php", &["php-cgi.exe"])
                .ok_or_else(|| anyhow!("PHP is not installed. Install it in Runtimes first."))?;
            let root = active_tool_root(&cfg, "php")
                .ok_or_else(|| anyhow!("PHP installation directory is missing."))?;
            let ini = root.join("php.ini");
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root)
                .args(["-b", &format!("127.0.0.1:{}", cfg.ports.php_cgi)]);
            if ini.exists() {
                cmd.args(["-c", &ini.to_string_lossy()]);
            }
            cmd.env("PHP_FCGI_MAX_REQUESTS", "0")
                .env("PHP_FCGI_CHILDREN", "4")
                .env("PATH", &isolated_path)
                .stdout(open_log_file("php-cgi.log")?)
                .stderr(open_log_file("php-cgi.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start PHP-CGI")?
        }
        "mariadb" => {
            let exe = find_tool_executable(&cfg, "mariadb", &["mariadbd.exe", "mysqld.exe"])
                .ok_or_else(|| anyhow!("MariaDB is not installed. Install it in Runtimes first."))?;
            let root = active_tool_root(&cfg, "mariadb")
                .ok_or_else(|| anyhow!("MariaDB installation directory is missing."))?;
            let ini = generate_mariadb_config(&cfg)?;
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root)
                .arg(format!("--defaults-file={}", ini.to_string_lossy()))
                .arg("--console")
                .env("PATH", &isolated_path)
                .stdout(open_log_file("mariadb.log")?)
                .stderr(open_log_file("mariadb.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start MariaDB")?
        }
        "postgres" => {
            let exe = find_tool_executable(&cfg, "postgres", &["postgres.exe"])
                .ok_or_else(|| anyhow!("PostgreSQL is not installed. Install it in Runtimes first."))?;
            let root = active_tool_root(&cfg, "postgres")
                .ok_or_else(|| anyhow!("PostgreSQL installation directory is missing."))?;
            let pg_data = data_dir().join("postgres");
            fs::create_dir_all(&pg_data)?;
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root)
                .args([
                    "-D",
                    &pg_data.to_string_lossy(),
                    "-p",
                    &cfg.ports.postgres.to_string(),
                ])
                .env("PATH", &isolated_path)
                .stdout(open_log_file("postgres.log")?)
                .stderr(open_log_file("postgres.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start PostgreSQL")?
        }
        "redis" => {
            let exe = find_tool_executable(&cfg, "redis", &["redis-server.exe"])
                .ok_or_else(|| anyhow!("Redis is not installed. Install it in Runtimes first."))?;
            let root = active_tool_root(&cfg, "redis")
                .ok_or_else(|| anyhow!("Redis installation directory is missing."))?;
            let conf = generate_redis_config(&cfg)?;
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root)
                .arg(&conf)
                .env("PATH", &isolated_path)
                .stdout(open_log_file("redis.log")?)
                .stderr(open_log_file("redis.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start Redis")?
        }
        "mailpit" => {
            let exe = find_tool_executable(&cfg, "mailpit", &["mailpit.exe"])
                .ok_or_else(|| anyhow!("Mailpit is not installed. Install it in Runtimes first."))?;
            let root = active_tool_root(&cfg, "mailpit")
                .ok_or_else(|| anyhow!("Mailpit installation directory is missing."))?;
            let mut cmd = Command::new(&exe);
            cmd.current_dir(&root)
                .args([
                    "--listen",
                    &format!("127.0.0.1:{}", cfg.ports.mailpit_http),
                    "--smtp",
                    &format!("127.0.0.1:{}", cfg.ports.mailpit_smtp),
                ])
                .env("PATH", &isolated_path)
                .stdout(open_log_file("mailpit.log")?)
                .stderr(open_log_file("mailpit.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start Mailpit")?
        }
        "adminer" => {
            let php_exe = find_tool_executable(&cfg, "php", &["php.exe"])
                .ok_or_else(|| anyhow!("Adminer requires PHP. Install PHP in Runtimes first!"))?;
            let adminer_root = active_tool_root(&cfg, "adminer")
                .ok_or_else(|| anyhow!("Adminer is not installed. Install it in Runtimes first!"))?;
            let php_root = active_tool_root(&cfg, "php")
                .ok_or_else(|| anyhow!("PHP installation directory is missing."))?;
            let ini = php_root.join("php.ini");
            let mut cmd = Command::new(&php_exe);
            cmd.current_dir(&adminer_root)
                .args([
                    "-S",
                    &format!("127.0.0.1:{}", cfg.ports.adminer),
                    "-t",
                    &adminer_root.to_string_lossy(),
                ]);
            if ini.exists() {
                cmd.args(["-c", &ini.to_string_lossy()]);
            }
            cmd.env("PATH", &isolated_path)
                .stdout(open_log_file("devdock.log")?)
                .stderr(open_log_file("devdock.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start Adminer server")?
        }
        "phpmyadmin" => {
            let php_exe = find_tool_executable(&cfg, "php", &["php.exe"])
                .ok_or_else(|| anyhow!("phpMyAdmin requires PHP. Install PHP in Runtimes first!"))?;
            let pma_root = active_tool_root(&cfg, "phpmyadmin")
                .ok_or_else(|| anyhow!("phpMyAdmin is not installed. Install it in Runtimes first!"))?;
            let php_root = active_tool_root(&cfg, "php")
                .ok_or_else(|| anyhow!("PHP installation directory is missing."))?;
            let ini = php_root.join("php.ini");
            let mut cmd = Command::new(&php_exe);
            cmd.current_dir(&pma_root)
                .args([
                    "-S",
                    &format!("127.0.0.1:{}", cfg.ports.phpmyadmin),
                    "-t",
                    &pma_root.to_string_lossy(),
                ]);
            if ini.exists() {
                cmd.args(["-c", &ini.to_string_lossy()]);
            }
            cmd.env("PATH", &isolated_path)
                .stdout(open_log_file("devdock.log")?)
                .stderr(open_log_file("devdock.log")?);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            cmd.spawn().context("Failed to start phpMyAdmin server")?
        }
        _ => return Err(anyhow!("Unknown service: {}", service_id)),
    };

    let pid = child.id();
    {
        let mut procs = state.processes.write().await;
        procs.insert(
            service_id.to_string(),
            RunningProcess {
                pid,
                started_at: Instant::now(),
                child: Some(child),
            },
        );
    }

    append_devdock_log(
        "INFO",
        &format!("Started {} (PID {}, port {})", service_id, pid, port),
    );
    Ok(())
}

pub async fn stop_service(state: &AppState, service_id: &str) -> Result<()> {
    let cfg = state.config.read().await.clone();

    if service_id == "nginx" {
        if let (Some(exe), Some(root)) = (
            find_tool_executable(&cfg, "nginx", &["nginx.exe"]),
            active_tool_root(&cfg, "nginx"),
        ) {
            let conf = etc_dir().join("nginx").join("nginx.conf");
            let mut prefix = root.to_string_lossy().replace('\\', "/");
            if !prefix.ends_with('/') {
                prefix.push('/');
            }
            let conf_fwd = conf.to_string_lossy().replace('\\', "/");
            let mut cmd = Command::new(exe);
            cmd.current_dir(&root)
                .args(["-p", &prefix, "-c", &conf_fwd, "-s", "quit"]);
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            let _ = cmd.output();
        }
    }

    let removed = {
        let mut procs = state.processes.write().await;
        procs.remove(service_id)
    };

    if let Some(mut rp) = removed {
        if let Some(ref mut child) = rp.child {
            let _ = child.kill();
            let _ = child.wait();
        }
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let mut tk = Command::new("taskkill");
            tk.args(["/F", "/T", "/PID", &rp.pid.to_string()])
                .creation_flags(CREATE_NO_WINDOW);
            let _ = tk.output();
        }
    }

    if service_id == "nginx" {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let mut tk = Command::new("taskkill");
            tk.args(["/F", "/IM", "nginx.exe"])
                .creation_flags(CREATE_NO_WINDOW);
            let _ = tk.output();
        }
    }

    append_devdock_log("INFO", &format!("Stopped {}", service_id));
    Ok(())
}

pub async fn restart_service(state: &AppState, service_id: &str) -> Result<()> {
    let _ = stop_service(state, service_id).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    start_service(state, service_id).await
}

pub async fn start_all(state: &AppState) -> Result<Vec<String>> {
    let cfg = state.config.read().await.clone();
    let mut started = Vec::new();
    let mut order = vec![cfg.active_web_server.clone()];
    for s in ["php", "mariadb", "postgres", "redis", "mailpit"] {
        if cfg.enabled_services.contains(&s.to_string()) || cfg.active_versions.contains_key(s) {
            order.push(s.to_string());
        }
    }
    for svc in order {
        if cfg.active_versions.contains_key(&svc) {
            if let Err(e) = start_service(state, &svc).await {
                append_devdock_log("WARN", &format!("Start all skipped {}: {}", svc, e));
            } else {
                started.push(svc);
            }
        }
    }
    Ok(started)
}

pub async fn stop_all(state: &AppState) -> Result<()> {
    let ids: Vec<String> = {
        let procs = state.processes.read().await;
        procs.keys().cloned().collect()
    };
    for id in ids {
        let _ = stop_service(state, &id).await;
    }
    Ok(())
}

/// Ensures Nginx + PHP are running before opening a local site URL so browser never hangs.
pub async fn ensure_web_stack_running(state: &AppState) -> Result<()> {
    let cfg = state.config.read().await.clone();
    let web = cfg.active_web_server.clone();
    let mut started_any = false;

    if cfg.active_versions.contains_key(&web) && !is_port_open(cfg.ports.http) {
        start_service(state, &web).await?;
        started_any = true;
    }
    if cfg.active_versions.contains_key("php") && !is_port_open(cfg.ports.php_cgi) {
        start_service(state, "php").await?;
        started_any = true;
    }
    if started_any {
        tokio::time::sleep(Duration::from_millis(350)).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_nginx_config_rejects_injection_in_projects_dir() {
        let mut cfg = AppConfig::default();
        cfg.projects_dir = "C:\\www\";\nlisten 9999;".to_string();
        assert!(generate_nginx_config(&cfg).is_err());
    }

    #[test]
    fn test_is_port_open_zero_returns_false() {
        assert!(!is_port_open(0));
    }
}
