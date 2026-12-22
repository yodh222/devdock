mod catalog;
mod config;
mod databases;
mod doctor;
mod downloader;
mod env_manager;
mod logs;
mod services;
mod shims;
mod state;
mod tools;
mod tray;
mod updater;
mod vhosts;

use catalog::{RuntimeToolView, build_runtime_views, refresh_catalog_from_upstream};
use config::{AppConfig, app_data_dir, append_devdock_log, ensure_directories, save_config};
use databases::{BackupFileInfo, DatabaseInfo};
use doctor::{
    AutoResolveReport, DiagnosticIssue, PhpExtension, PhpIniSettings, PortEntry, SystemTelemetry,
};
use env_manager::EnvOverview;
use logs::LogFileInfo;
use services::ServiceStatus;
use shims::ShimInfo;
use state::AppState;
use std::collections::HashSet;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use updater::AppUpdateInfo;
use vhosts::{SiteInfo, SslStatus};

#[tauri::command]
async fn get_config(state: State<'_, AppState>) -> Result<AppConfig, String> {
    let mut cfg = state.config.read().await.clone();
    cfg.launch_at_startup = env_manager::get_windows_startup_enabled();
    Ok(cfg)
}

#[tauri::command]
async fn get_app_data_path() -> Result<String, String> {
    Ok(app_data_dir().to_string_lossy().to_string())
}

#[tauri::command]
async fn get_app_version() -> Result<String, String> {
    Ok(updater::CURRENT_VERSION.to_string())
}

#[tauri::command]
async fn check_app_update() -> Result<AppUpdateInfo, String> {
    let info = updater::check_for_app_update()
        .await
        .map_err(|e| e.to_string())?;
    append_devdock_log(
        "INFO",
        &format!(
            "Checked DevDock updates: current={}, latest={}, available={}",
            info.current_version, info.latest_version, info.update_available
        ),
    );
    Ok(info)
}

#[tauri::command]
async fn install_app_update(
    app: AppHandle,
    state: State<'_, AppState>,
    silent: Option<bool>,
) -> Result<String, String> {
    const UPDATE_LOCK_KEY: &str = "__devdock_app_update__";
    {
        let mut active = state.active_downloads.write().await;
        if active.contains_key(UPDATE_LOCK_KEY) {
            return Err("A DevDock update download is already in progress.".to_string());
        }
        active.insert(UPDATE_LOCK_KEY.to_string(), true);
    }

    let result = async {
        let info = updater::check_for_app_update()
            .await
            .map_err(|e| e.to_string())?;
        if !info.update_available {
            return Ok(format!(
                "DevDock v{} is already up to date.",
                info.current_version
            ));
        }
        // Stop running services gracefully so installer can replace binaries cleanly
        let _ = services::stop_all(&state).await;
        updater::download_and_launch_update(&app, &info, silent.unwrap_or(false))
            .await
            .map_err(|e| e.to_string())
    }
    .await;

    state.active_downloads.write().await.remove(UPDATE_LOCK_KEY);
    result
}

#[tauri::command]
async fn update_config(state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, String> {
    config::validate_config(&config).map_err(|e| e.to_string())?;
    ensure_directories(&config).map_err(|e| e.to_string())?;
    env_manager::set_windows_startup_enabled(config.launch_at_startup)
        .map_err(|e| e.to_string())?;
    save_config(&config).map_err(|e| e.to_string())?;
    {
        let mut cfg = state.config.write().await;
        *cfg = config.clone();
    }
    let _ = vhosts::regenerate_vhosts(&config);
    append_devdock_log("INFO", "Configuration updated");
    Ok(config)
}

#[tauri::command]
async fn get_runtimes(state: State<'_, AppState>) -> Result<Vec<RuntimeToolView>, String> {
    let cfg = state.config.read().await.clone();
    let cat = state.catalog.read().await.clone();
    Ok(build_runtime_views(&cat, &cfg))
}

#[tauri::command]
async fn check_runtime_updates(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let mut cat = state.catalog.write().await;
    let found = refresh_catalog_from_upstream(&mut cat).await;
    append_devdock_log(
        "INFO",
        &format!("Checked upstream updates ({} new versions discovered)", found.len()),
    );
    Ok(found)
}

#[tauri::command]
async fn install_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    tool_id: String,
    version: String,
) -> Result<(), String> {
    let release = {
        let cat = state.catalog.read().await;
        cat.iter()
            .find(|t| t.id == tool_id)
            .and_then(|t| t.releases.iter().find(|r| r.version == version))
            .cloned()
            .ok_or_else(|| format!("Release {} {} not found in catalog", tool_id, version))?
    };

    downloader::install_runtime(app, &state, tool_id, release)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn switch_runtime_version(
    state: State<'_, AppState>,
    tool_id: String,
    version: String,
) -> Result<AppConfig, String> {
    config::validate_safe_segment("tool_id", &tool_id).map_err(|e| e.to_string())?;
    config::validate_safe_segment("version", &version).map_err(|e| e.to_string())?;
    let installed = config::list_installed_versions(&tool_id);
    if !installed.iter().any(|v| v == &version) {
        return Err(format!(
            "Version '{}' of '{}' is not installed.",
            version, tool_id
        ));
    }

    let was_running = {
        let procs = state.processes.read().await;
        procs.contains_key(&tool_id)
    };
    if was_running {
        let _ = services::stop_service(&state, &tool_id).await;
    }

    let updated = {
        let mut cfg = state.config.write().await;
        cfg.active_versions.insert(tool_id.clone(), version.clone());
        save_config(&cfg).map_err(|e| e.to_string())?;
        // Instantly update dynamic shims so EVERY terminal (even open ones) switches versions!
        let _ = shims::regenerate_shims(&cfg);
        cfg.clone()
    };

    if was_running {
        let _ = services::start_service(&state, &tool_id).await;
    }

    append_devdock_log("INFO", &format!("Switched {} to version {}", tool_id, version));
    Ok(updated)
}

#[tauri::command]
async fn uninstall_runtime(
    state: State<'_, AppState>,
    tool_id: String,
    version: String,
) -> Result<(), String> {
    let is_active = {
        let cfg = state.config.read().await;
        cfg.active_versions.get(&tool_id).map(|v| v == &version).unwrap_or(false)
    };
    if is_active {
        let _ = services::stop_service(&state, &tool_id).await;
    }
    downloader::uninstall_runtime(&state, &tool_id, &version)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_services_status(state: State<'_, AppState>) -> Result<Vec<ServiceStatus>, String> {
    Ok(services::get_services_status(&state).await)
}

#[tauri::command]
async fn start_service(state: State<'_, AppState>, service_id: String) -> Result<(), String> {
    services::start_service(&state, &service_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop_service(state: State<'_, AppState>, service_id: String) -> Result<(), String> {
    services::stop_service(&state, &service_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn restart_service(state: State<'_, AppState>, service_id: String) -> Result<(), String> {
    services::restart_service(&state, &service_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn start_all_services(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    services::start_all(&state)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn stop_all_services(state: State<'_, AppState>) -> Result<(), String> {
    services::stop_all(&state).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_sites(state: State<'_, AppState>) -> Result<Vec<SiteInfo>, String> {
    let cfg = state.config.read().await.clone();
    Ok(vhosts::discover_sites(&cfg))
}

#[tauri::command]
async fn toggle_site_ssl(
    state: State<'_, AppState>,
    site_name: String,
    enable: bool,
) -> Result<Vec<SiteInfo>, String> {
    let cfg = {
        let mut cfg = state.config.write().await;
        if let Some(linked) = cfg
            .linked_sites
            .iter_mut()
            .find(|s| s.name == site_name || s.domain == site_name)
        {
            linked.ssl_enabled = enable;
        } else if enable {
            cfg.ssl_disabled_sites.retain(|s| s != &site_name);
        } else if !cfg.ssl_disabled_sites.contains(&site_name) {
            cfg.ssl_disabled_sites.push(site_name.clone());
        }
        save_config(&cfg).map_err(|e| e.to_string())?;
        cfg.clone()
    };

    let _ = vhosts::regenerate_vhosts(&cfg);
    let nginx_running = state.processes.read().await.contains_key("nginx");
    if nginx_running {
        let _ = services::restart_service(&state, "nginx").await;
    }
    Ok(vhosts::discover_sites(&cfg))
}

#[tauri::command]
async fn link_existing_project(
    state: State<'_, AppState>,
    path: String,
    custom_domain: String,
    doc_root: Option<String>,
    ssl_enabled: bool,
    sync_hosts: bool,
) -> Result<Vec<SiteInfo>, String> {
    let cfg = {
        let mut cfg = state.config.write().await;
        vhosts::link_existing_project(&mut cfg, path, custom_domain, doc_root, ssl_enabled)
            .map_err(|e| e.to_string())?;
        save_config(&cfg).map_err(|e| e.to_string())?;
        cfg.clone()
    };

    vhosts::regenerate_vhosts(&cfg).map_err(|e| e.to_string())?;
    if sync_hosts {
        let _ = vhosts::sync_windows_hosts(&cfg);
    }
    let nginx_running = state.processes.read().await.contains_key("nginx");
    if nginx_running {
        let _ = services::restart_service(&state, "nginx").await;
    }
    Ok(vhosts::discover_sites(&cfg))
}

#[tauri::command]
async fn unlink_project(state: State<'_, AppState>, domain: String) -> Result<Vec<SiteInfo>, String> {
    let cfg = {
        let mut cfg = state.config.write().await;
        vhosts::unlink_project(&mut cfg, &domain).map_err(|e| e.to_string())?;
        save_config(&cfg).map_err(|e| e.to_string())?;
        cfg.clone()
    };

    let _ = vhosts::regenerate_vhosts(&cfg);
    let nginx_running = state.processes.read().await.contains_key("nginx");
    if nginx_running {
        let _ = services::restart_service(&state, "nginx").await;
    }
    Ok(vhosts::discover_sites(&cfg))
}

#[tauri::command]
async fn open_site_url(state: State<'_, AppState>, url: String) -> Result<(), String> {
    // Auto-start Nginx & PHP if installed and not yet running so browser never hangs!
    let _ = services::ensure_web_stack_running(&state).await;
    tools::open_http_url(&url).map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_db_manager(state: State<'_, AppState>, tool_id: String) -> Result<String, String> {
    let cfg = state.config.read().await.clone();

    // Auto-start MariaDB if installed & stopped so DB connection works right away!
    if cfg.active_versions.contains_key("mariadb") && !services::is_port_open(cfg.ports.mariadb) {
        let _ = services::start_service(&state, "mariadb").await;
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    match tool_id.as_str() {
        "heidisql" => {
            let exe = config::find_tool_executable(&cfg, "heidisql", &["heidisql.exe"])
                .ok_or_else(|| "HeidiSQL is not installed yet. Install it in Runtimes first.".to_string())?;
            let mut cmd = std::process::Command::new(exe);
            cmd.args(["-h", "127.0.0.1", "-u", "root", "-P", &cfg.ports.mariadb.to_string()]);
            cmd.spawn().map_err(|e| e.to_string())?;
            Ok("Launched HeidiSQL Portable!".to_string())
        }
        "adminer" => {
            services::start_service(&state, "adminer")
                .await
                .map_err(|e| e.to_string())?;
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            let url = format!(
                "http://127.0.0.1:{}/?server=127.0.0.1:{}&username=root",
                cfg.ports.adminer, cfg.ports.mariadb
            );
            tools::open_http_url(&url).map_err(|e| e.to_string())?;
            Ok(format!("Opened Adminer at {}", url))
        }
        "phpmyadmin" => {
            services::start_service(&state, "phpmyadmin")
                .await
                .map_err(|e| e.to_string())?;
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            let url = format!("http://127.0.0.1:{}/", cfg.ports.phpmyadmin);
            tools::open_http_url(&url).map_err(|e| e.to_string())?;
            Ok(format!("Opened phpMyAdmin at {}", url))
        }
        _ => Err(format!("Unknown DB manager: {}", tool_id)),
    }
}

#[tauri::command]
async fn sync_vhosts_and_hosts(state: State<'_, AppState>) -> Result<String, String> {
    let cfg = state.config.read().await.clone();
    vhosts::regenerate_vhosts(&cfg).map_err(|e| e.to_string())?;
    let msg = vhosts::sync_windows_hosts(&cfg).map_err(|e| e.to_string())?;
    let nginx_running = state.processes.read().await.contains_key("nginx");
    if nginx_running {
        let _ = services::restart_service(&state, "nginx").await;
    }
    Ok(msg)
}

#[tauri::command]
async fn get_ssl_status() -> Result<SslStatus, String> {
    Ok(vhosts::get_ssl_status())
}

#[tauri::command]
async fn trust_root_ca() -> Result<String, String> {
    vhosts::trust_root_ca().map_err(|e| e.to_string())
}

#[tauri::command]
async fn scan_ports(state: State<'_, AppState>) -> Result<Vec<PortEntry>, String> {
    let cfg = state.config.read().await.clone();
    let pids: HashSet<u32> = state
        .processes
        .read()
        .await
        .values()
        .map(|p| p.pid)
        .collect();
    tokio::task::spawn_blocking(move || doctor::scan_ports(&cfg, &pids))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn kill_port_process(pid: u32) -> Result<String, String> {
    doctor::kill_process_by_pid(pid).map_err(|e| e.to_string())
}

#[tauri::command]
async fn auto_resolve_ports(
    state: State<'_, AppState>,
    strategy: Option<String>,
) -> Result<AutoResolveReport, String> {
    let mode = strategy.unwrap_or_else(|| "smart".to_string());
    doctor::auto_resolve_port_conflicts(&state, &mode)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_diagnostics(state: State<'_, AppState>) -> Result<Vec<DiagnosticIssue>, String> {
    let _ = services::adopt_orphaned_devdock_processes(&state).await;
    let cfg = state.config.read().await.clone();
    let pids: HashSet<u32> = state
        .processes
        .read()
        .await
        .values()
        .map(|p| p.pid)
        .collect();
    tokio::task::spawn_blocking(move || doctor::run_stack_diagnostics(&cfg, &pids))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn fix_diagnostic_issue(
    state: State<'_, AppState>,
    issue_id: String,
) -> Result<String, String> {
    doctor::fix_diagnostic_issue(&state, &issue_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn auto_fix_all_issues(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    doctor::auto_fix_all_issues(&state)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_system_telemetry(state: State<'_, AppState>) -> Result<SystemTelemetry, String> {
    let cfg = state.config.read().await.clone();
    tokio::task::spawn_blocking(move || doctor::get_system_telemetry(&cfg))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn sync_windows_path(state: State<'_, AppState>, enable: bool) -> Result<String, String> {
    let cfg = state.config.read().await.clone();
    tokio::task::spawn_blocking(move || env_manager::set_shims_in_user_path(&cfg, enable))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_env_overview(state: State<'_, AppState>) -> Result<EnvOverview, String> {
    let cfg = state.config.read().await.clone();
    tokio::task::spawn_blocking(move || env_manager::get_env_overview(&cfg))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn regenerate_shims(state: State<'_, AppState>) -> Result<Vec<ShimInfo>, String> {
    let cfg = state.config.read().await.clone();
    shims::regenerate_shims(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
async fn set_user_env_var(name: String, value: String) -> Result<(), String> {
    env_manager::set_user_env_var(&name, &value).map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_user_env_var(name: String) -> Result<(), String> {
    env_manager::delete_user_env_var(&name).map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_user_path_entries(entries: Vec<String>) -> Result<(), String> {
    env_manager::update_user_path_entries(entries).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_php_extensions(state: State<'_, AppState>) -> Result<Vec<PhpExtension>, String> {
    let cfg = state.config.read().await.clone();
    doctor::list_php_extensions(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
async fn toggle_php_extension(
    state: State<'_, AppState>,
    ext_name: String,
    enable: bool,
) -> Result<(), String> {
    let cfg = state.config.read().await.clone();
    doctor::toggle_php_extension(&cfg, &ext_name, enable).map_err(|e| e.to_string())?;
    let php_running = state.processes.read().await.contains_key("php");
    if php_running {
        let _ = services::restart_service(&state, "php").await;
    }
    Ok(())
}

#[tauri::command]
async fn get_php_ini_settings(state: State<'_, AppState>) -> Result<PhpIniSettings, String> {
    let cfg = state.config.read().await.clone();
    doctor::read_php_ini_settings(&cfg).map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_php_ini_settings(
    state: State<'_, AppState>,
    settings: PhpIniSettings,
) -> Result<(), String> {
    let cfg = state.config.read().await.clone();
    doctor::update_php_ini_settings(&cfg, settings).map_err(|e| e.to_string())?;
    let php_running = state.processes.read().await.contains_key("php");
    if php_running {
        let _ = services::restart_service(&state, "php").await;
    }
    Ok(())
}

#[tauri::command]
async fn open_dev_terminal(
    state: State<'_, AppState>,
    working_dir: Option<String>,
) -> Result<(), String> {
    let cfg = state.config.read().await.clone();
    tools::open_dev_terminal(&cfg, working_dir).map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_in_vscode(path: String) -> Result<(), String> {
    tools::open_in_vscode(&path).map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_external(target: String) -> Result<(), String> {
    tools::open_path_or_url(&target).map_err(|e| e.to_string())
}

#[tauri::command]
async fn quick_create_project(
    state: State<'_, AppState>,
    name: String,
    template: String,
) -> Result<String, String> {
    let cfg = state.config.read().await.clone();
    let msg = tools::quick_create_project(&cfg, &name, &template)
        .await
        .map_err(|e| e.to_string())?;
    let nginx_running = state.processes.read().await.contains_key("nginx");
    if nginx_running {
        let _ = services::restart_service(&state, "nginx").await;
    }
    Ok(msg)
}

#[tauri::command]
async fn list_logs() -> Result<Vec<LogFileInfo>, String> {
    Ok(logs::list_log_sources())
}

#[tauri::command]
async fn read_log(log_id: String, max_lines: Option<usize>) -> Result<String, String> {
    Ok(logs::read_log_tail(&log_id, max_lines.unwrap_or(250)))
}

#[tauri::command]
async fn clear_log(log_id: String) -> Result<(), String> {
    logs::clear_log(&log_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_databases(
    state: State<'_, AppState>,
    engine: Option<String>,
) -> Result<Vec<DatabaseInfo>, String> {
    let cfg = state.config.read().await.clone();
    let eng = engine.unwrap_or_else(|| "mariadb".to_string());
    tokio::task::spawn_blocking(move || match eng.as_str() {
        "postgres" => databases::list_postgres_databases(&cfg),
        _ => databases::list_mariadb_databases(&cfg),
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn create_database(
    state: State<'_, AppState>,
    name: String,
    engine: Option<String>,
) -> Result<String, String> {
    let cfg = state.config.read().await.clone();
    let eng = engine.unwrap_or_else(|| "mariadb".to_string());
    tokio::task::spawn_blocking(move || match eng.as_str() {
        "postgres" => databases::create_postgres_database(&cfg, &name),
        _ => databases::create_mariadb_database(&cfg, &name),
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn drop_database(
    state: State<'_, AppState>,
    name: String,
    engine: Option<String>,
) -> Result<String, String> {
    let cfg = state.config.read().await.clone();
    let eng = engine.unwrap_or_else(|| "mariadb".to_string());
    tokio::task::spawn_blocking(move || match eng.as_str() {
        "postgres" => databases::drop_postgres_database(&cfg, &name),
        _ => databases::drop_mariadb_database(&cfg, &name),
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn backup_database(
    state: State<'_, AppState>,
    name: String,
    engine: Option<String>,
) -> Result<BackupFileInfo, String> {
    let cfg = state.config.read().await.clone();
    let eng = engine.unwrap_or_else(|| "mariadb".to_string());
    tokio::task::spawn_blocking(move || match eng.as_str() {
        "postgres" => databases::backup_postgres_database(&cfg, &name),
        _ => databases::backup_mariadb_database(&cfg, &name),
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_db_backups() -> Result<Vec<BackupFileInfo>, String> {
    tokio::task::spawn_blocking(databases::list_db_backups)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn restore_db_backup(
    state: State<'_, AppState>,
    db_name: String,
    sql_path: String,
    engine: Option<String>,
) -> Result<String, String> {
    let cfg = state.config.read().await.clone();
    let eng = engine.unwrap_or_else(|| "mariadb".to_string());
    tokio::task::spawn_blocking(move || match eng.as_str() {
        "postgres" => databases::restore_postgres_sql_file(&cfg, &db_name, &sql_path),
        _ => databases::restore_mariadb_sql_file(&cfg, &db_name, &sql_path),
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_db_backup(filename: String) -> Result<(), String> {
    databases::delete_db_backup(&filename).map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_backups_dir() -> Result<String, String> {
    let dir = config::backups_dir();
    let _ = std::fs::create_dir_all(&dir);
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
async fn auto_wire_project_env(
    state: State<'_, AppState>,
    project_path: String,
    site_url: String,
    db_name: Option<String>,
) -> Result<String, String> {
    let cfg = state.config.read().await.clone();
    tokio::task::spawn_blocking(move || {
        databases::auto_wire_project_env(&cfg, &project_path, &site_url, db_name)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::new();
    append_devdock_log("INFO", "DevDock starting up");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .setup(|app| {
            let handle = app.handle();
            let _ = tray::setup_tray(handle);

            // Regenerate dynamic shims, auto-refresh live internet catalog & auto-start services
            let app_handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                let state = app_handle.state::<AppState>();
                // Adopt any DevDock services that survived an app restart or upgrade
                let _ = services::adopt_orphaned_devdock_processes(&state).await;
                let cfg = state.config.read().await.clone();
                let _ = shims::regenerate_shims(&cfg);
                if cfg.auto_start_services {
                    let _ = services::start_all(&state).await;
                }
                // Live-fetch latest software versions from the internet in the background!
                let discovered = {
                    let mut cat = state.catalog.write().await;
                    refresh_catalog_from_upstream(&mut cat).await
                };
                if !discovered.is_empty() {
                    append_devdock_log(
                        "INFO",
                        &format!("Auto-synced {} live releases from internet", discovered.len()),
                    );
                    let _ = app_handle.emit("catalog-updated", discovered.len());
                }

                // Check for DevDock application updates based on Settings (auto vs manual)
                if cfg.auto_check_updates || cfg.update_mode == "auto" {
                    if let Ok(info) = updater::check_for_app_update().await {
                        if info.update_available {
                            let _ = app_handle.emit("app-update-available", info.clone());
                            if cfg.update_mode == "auto" && info.download_url.is_some() {
                                const UPDATE_LOCK_KEY: &str = "__devdock_app_update__";
                                let acquired = {
                                    let mut active = state.active_downloads.write().await;
                                    if active.contains_key(UPDATE_LOCK_KEY) {
                                        false
                                    } else {
                                        active.insert(UPDATE_LOCK_KEY.to_string(), true);
                                        true
                                    }
                                };
                                if acquired {
                                    append_devdock_log(
                                        "INFO",
                                        &format!(
                                            "Auto-update mode active: downloading DevDock v{}",
                                            info.latest_version
                                        ),
                                    );
                                    let _ = services::stop_all(&state).await;
                                    if let Err(e) =
                                        updater::download_and_launch_update(&app_handle, &info, true)
                                            .await
                                    {
                                        append_devdock_log(
                                            "ERROR",
                                            &format!("Auto-update failed: {}", e),
                                        );
                                    }
                                    state.active_downloads.write().await.remove(UPDATE_LOCK_KEY);
                                }
                            }
                        }
                    }
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app_handle = window.app_handle().clone();
                let should_minimize = tauri::async_runtime::block_on(async {
                    let state = app_handle.state::<AppState>();
                    let cfg = state.config.read().await;
                    cfg.minimize_to_tray
                });
                if should_minimize {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    tauri::async_runtime::block_on(async {
                        let state = app_handle.state::<AppState>();
                        let _ = services::stop_all(&state).await;
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            get_app_data_path,
            get_app_version,
            check_app_update,
            install_app_update,
            update_config,
            get_runtimes,
            check_runtime_updates,
            install_runtime,
            switch_runtime_version,
            uninstall_runtime,
            get_services_status,
            start_service,
            stop_service,
            restart_service,
            start_all_services,
            stop_all_services,
            get_sites,
            toggle_site_ssl,
            link_existing_project,
            unlink_project,
            open_site_url,
            open_db_manager,
            sync_vhosts_and_hosts,
            get_ssl_status,
            trust_root_ca,
            scan_ports,
            kill_port_process,
            auto_resolve_ports,
            run_diagnostics,
            fix_diagnostic_issue,
            auto_fix_all_issues,
            get_system_telemetry,
            sync_windows_path,
            get_env_overview,
            regenerate_shims,
            set_user_env_var,
            delete_user_env_var,
            update_user_path_entries,
            get_php_extensions,
            toggle_php_extension,
            get_php_ini_settings,
            save_php_ini_settings,
            open_dev_terminal,
            open_in_vscode,
            open_external,
            quick_create_project,
            list_logs,
            read_log,
            clear_log,
            list_databases,
            create_database,
            drop_database,
            backup_database,
            list_db_backups,
            restore_db_backup,
            delete_db_backup,
            get_backups_dir,
            auto_wire_project_env,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DevDock");
}
