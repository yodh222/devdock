use crate::config::{
    AppConfig, append_devdock_log, backups_dir, find_tool_executable, validate_safe_segment,
};
use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const SYSTEM_DATABASES: &[&str] = &[
    "information_schema",
    "mysql",
    "performance_schema",
    "sys",
];

const PG_SYSTEM_DATABASES: &[&str] = &["postgres", "template0", "template1"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseInfo {
    pub name: String,
    pub tables_count: u64,
    pub size_mb: f64,
    pub is_system: bool,
    pub engine: String, // "mariadb" | "postgres"
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileInfo {
    pub filename: String,
    pub db_name: String,
    pub engine: String, // "mariadb" | "postgres"
    pub path: String,
    pub size_bytes: u64,
    pub modified_at: String,
}

/// Strictly validates a MySQL/MariaDB database identifier to prevent SQL injection.
pub fn validate_db_name(name: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(anyhow!(
            "Database name must be between 1 and 64 characters."
        ));
    }
    let first = trimmed.chars().next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err(anyhow!(
            "Database name must start with a letter or underscore."
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(anyhow!(
            "Database name may only contain ASCII letters, numbers, and underscores."
        ));
    }
    Ok(trimmed.to_string())
}

pub fn is_system_database(name: &str) -> bool {
    SYSTEM_DATABASES
        .iter()
        .any(|s| s.eq_ignore_ascii_case(name.trim()))
}

pub fn is_postgres_system_database(name: &str) -> bool {
    PG_SYSTEM_DATABASES
        .iter()
        .any(|s| s.eq_ignore_ascii_case(name.trim()))
}

fn find_psql_client(cfg: &AppConfig) -> Result<PathBuf> {
    find_tool_executable(cfg, "postgres", &["psql.exe"]).ok_or_else(|| {
        anyhow!("PostgreSQL CLI (`psql.exe`) not found. Install PostgreSQL in Runtimes first.")
    })
}

fn find_pg_dump_client(cfg: &AppConfig) -> Result<PathBuf> {
    find_tool_executable(cfg, "postgres", &["pg_dump.exe"]).ok_or_else(|| {
        anyhow!("PostgreSQL dump CLI (`pg_dump.exe`) not found. Install PostgreSQL in Runtimes first.")
    })
}

fn run_psql_query(cfg: &AppConfig, db: &str, sql: &str) -> Result<String> {
    let exe = find_psql_client(cfg)?;
    let mut cmd = Command::new(exe);
    cmd.args([
        "-h",
        "127.0.0.1",
        "-p",
        &cfg.ports.postgres.to_string(),
        "-U",
        "postgres",
        "-d",
        db,
        "-t",
        "-A",
        "-F",
        "\t",
        "-c",
        sql,
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .context("Failed to execute PostgreSQL CLI (`psql.exe`)")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("PostgreSQL query failed: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn list_postgres_databases(cfg: &AppConfig) -> Result<Vec<DatabaseInfo>> {
    let sql = "SELECT datname, ROUND(pg_database_size(datname) / 1048576.0, 2) FROM pg_database WHERE datistemplate = false ORDER BY datname;";
    let raw = run_psql_query(cfg, "postgres", sql)?;
    let mut dbs = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.is_empty() || parts[0].trim().is_empty() {
            continue;
        }
        let name = parts[0].trim().to_string();
        let size_mb = parts
            .get(1)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
        let is_system = is_postgres_system_database(&name);
        dbs.push(DatabaseInfo {
            name,
            tables_count: 0,
            size_mb,
            is_system,
            engine: "postgres".to_string(),
        });
    }
    dbs.sort_by(|a, b| a.is_system.cmp(&b.is_system).then(a.name.cmp(&b.name)));
    Ok(dbs)
}

pub fn create_postgres_database(cfg: &AppConfig, name: &str) -> Result<String> {
    let db = validate_db_name(name)?;
    if is_postgres_system_database(&db) {
        return Err(anyhow!("Cannot create reserved PostgreSQL database '{}'.", db));
    }
    let sql = format!("CREATE DATABASE \"{}\" WITH ENCODING 'UTF8';", db);
    run_psql_query(cfg, "postgres", &sql)?;
    append_devdock_log("INFO", &format!("Created PostgreSQL database '{}'", db));
    Ok(format!("PostgreSQL database '{}' created (UTF8).", db))
}

pub fn drop_postgres_database(cfg: &AppConfig, name: &str) -> Result<String> {
    let db = validate_db_name(name)?;
    if is_postgres_system_database(&db) {
        return Err(anyhow!(
            "Refusing to drop critical PostgreSQL database '{}'.",
            db
        ));
    }
    let terminate = format!(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '{}' AND pid <> pg_backend_pid();",
        db
    );
    let _ = run_psql_query(cfg, "postgres", &terminate);
    let sql = format!("DROP DATABASE IF EXISTS \"{}\";", db);
    run_psql_query(cfg, "postgres", &sql)?;
    append_devdock_log("WARN", &format!("Dropped PostgreSQL database '{}'", db));
    Ok(format!("PostgreSQL database '{}' deleted.", db))
}

pub fn backup_postgres_database(cfg: &AppConfig, name: &str) -> Result<BackupFileInfo> {
    let db = validate_db_name(name)?;
    let exe = find_pg_dump_client(cfg)?;
    let dir = backups_dir();
    fs::create_dir_all(&dir)?;

    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let filename = format!("pg__{}__{}.sql", db, ts);
    let out_path = dir.join(&filename);
    let out_file = File::create(&out_path)?;

    let mut cmd = Command::new(exe);
    cmd.args([
        "-h",
        "127.0.0.1",
        "-p",
        &cfg.ports.postgres.to_string(),
        "-U",
        "postgres",
        "--clean",
        "--if-exists",
        &db,
    ])
    .stdout(Stdio::from(out_file));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd.output().context("Failed to execute pg_dump")?;
    if !out.status.success() {
        let _ = fs::remove_file(&out_path);
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("PostgreSQL backup failed: {}", stderr.trim()));
    }

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    append_devdock_log(
        "INFO",
        &format!("Backed up PostgreSQL database '{}' -> {}", db, filename),
    );

    Ok(BackupFileInfo {
        filename,
        db_name: db,
        engine: "postgres".to_string(),
        path: out_path.to_string_lossy().to_string(),
        size_bytes,
        modified_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    })
}

pub fn restore_postgres_sql_file(
    cfg: &AppConfig,
    db_name: &str,
    sql_path_str: &str,
) -> Result<String> {
    let db = validate_db_name(db_name)?;
    if is_postgres_system_database(&db) {
        return Err(anyhow!(
            "Refusing to restore SQL into system PostgreSQL database '{}'.",
            db
        ));
    }
    let sql_path = PathBuf::from(sql_path_str.trim());
    if !sql_path.is_file() {
        return Err(anyhow!("SQL file not found: {}", sql_path.display()));
    }
    let ext = sql_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "sql" {
        return Err(anyhow!("Only .sql dump files can be restored."));
    }

    // Best-effort ensure target database exists
    let _ = create_postgres_database(cfg, &db);

    let exe = find_psql_client(cfg)?;
    let input_file = File::open(&sql_path)
        .with_context(|| format!("Cannot open SQL file {}", sql_path.display()))?;

    let mut cmd = Command::new(exe);
    cmd.args([
        "-h",
        "127.0.0.1",
        "-p",
        &cfg.ports.postgres.to_string(),
        "-U",
        "postgres",
        "-d",
        &db,
    ])
    .stdin(Stdio::from(input_file));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd.output().context("Failed to execute PostgreSQL restore")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("PostgreSQL restore failed: {}", stderr.trim()));
    }

    append_devdock_log(
        "INFO",
        &format!("Restored {} into PostgreSQL database '{}'", sql_path.display(), db),
    );
    Ok(format!(
        "Imported '{}' into PostgreSQL database '{}' successfully!",
        sql_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "dump.sql".to_string()),
        db
    ))
}

fn find_mysql_client(cfg: &AppConfig) -> Result<PathBuf> {
    find_tool_executable(cfg, "mariadb", &["mariadb.exe", "mysql.exe"]).ok_or_else(|| {
        anyhow!("MariaDB CLI (`mariadb.exe` / `mysql.exe`) not found. Install MariaDB in Runtimes first.")
    })
}

fn find_mysqldump_client(cfg: &AppConfig) -> Result<PathBuf> {
    find_tool_executable(cfg, "mariadb", &["mariadb-dump.exe", "mysqldump.exe"]).ok_or_else(|| {
        anyhow!("MariaDB dump CLI (`mariadb-dump.exe` / `mysqldump.exe`) not found. Install MariaDB in Runtimes first.")
    })
}

fn run_mysql_query(cfg: &AppConfig, sql: &str) -> Result<String> {
    let exe = find_mysql_client(cfg)?;
    let mut cmd = Command::new(exe);
    cmd.args([
        "-h",
        "127.0.0.1",
        "-P",
        &cfg.ports.mariadb.to_string(),
        "-u",
        "root",
        "--batch",
        "--skip-column-names",
        "-e",
        sql,
    ]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
        .output()
        .context("Failed to execute MariaDB CLI client")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("MariaDB query failed: {}", stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

pub fn list_mariadb_databases(cfg: &AppConfig) -> Result<Vec<DatabaseInfo>> {
    let sql = "SELECT s.SCHEMA_NAME, COUNT(t.TABLE_NAME), COALESCE(ROUND(SUM(t.DATA_LENGTH + t.INDEX_LENGTH) / 1048576, 2), 0) FROM information_schema.SCHEMATA s LEFT JOIN information_schema.TABLES t ON s.SCHEMA_NAME = t.TABLE_SCHEMA GROUP BY s.SCHEMA_NAME ORDER BY s.SCHEMA_NAME;";
    let raw = run_mysql_query(cfg, sql)?;
    let mut dbs = Vec::new();

    for line in raw.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.is_empty() || parts[0].trim().is_empty() {
            continue;
        }
        let name = parts[0].trim().to_string();
        let tables_count = parts
            .get(1)
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let size_mb = parts
            .get(2)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
        let is_system = is_system_database(&name);
        dbs.push(DatabaseInfo {
            name,
            tables_count,
            size_mb,
            is_system,
            engine: "mariadb".to_string(),
        });
    }

    // Show user databases first, then system databases
    dbs.sort_by(|a, b| a.is_system.cmp(&b.is_system).then(a.name.cmp(&b.name)));
    Ok(dbs)
}

pub fn create_mariadb_database(cfg: &AppConfig, name: &str) -> Result<String> {
    let db = validate_db_name(name)?;
    if is_system_database(&db) {
        return Err(anyhow!("Cannot create reserved system database '{}'.", db));
    }
    let sql = format!(
        "CREATE DATABASE IF NOT EXISTS `{}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;",
        db
    );
    run_mysql_query(cfg, &sql)?;
    append_devdock_log("INFO", &format!("Created MariaDB database '{}'", db));
    Ok(format!("Database '{}' created (utf8mb4).", db))
}

pub fn drop_mariadb_database(cfg: &AppConfig, name: &str) -> Result<String> {
    let db = validate_db_name(name)?;
    if is_system_database(&db) {
        return Err(anyhow!(
            "Refusing to drop critical system database '{}'.",
            db
        ));
    }
    let sql = format!("DROP DATABASE IF EXISTS `{}`;", db);
    run_mysql_query(cfg, &sql)?;
    append_devdock_log("WARN", &format!("Dropped MariaDB database '{}'", db));
    Ok(format!("Database '{}' deleted.", db))
}

pub fn backup_mariadb_database(cfg: &AppConfig, name: &str) -> Result<BackupFileInfo> {
    let db = validate_db_name(name)?;
    let exe = find_mysqldump_client(cfg)?;
    let dir = backups_dir();
    fs::create_dir_all(&dir)?;

    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let filename = format!("{}__{}.sql", db, ts);
    let out_path = dir.join(&filename);
    let out_file = File::create(&out_path)?;

    let mut cmd = Command::new(exe);
    cmd.args([
        "-h",
        "127.0.0.1",
        "-P",
        &cfg.ports.mariadb.to_string(),
        "-u",
        "root",
        "--single-transaction",
        "--routines",
        "--triggers",
        "--add-drop-table",
        &db,
    ])
    .stdout(Stdio::from(out_file));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd.output().context("Failed to execute MariaDB dump")?;
    if !out.status.success() {
        let _ = fs::remove_file(&out_path);
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("SQL backup failed: {}", stderr.trim()));
    }

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    append_devdock_log(
        "INFO",
        &format!("Backed up database '{}' -> {}", db, filename),
    );

    Ok(BackupFileInfo {
        filename,
        db_name: db,
        engine: "mariadb".to_string(),
        path: out_path.to_string_lossy().to_string(),
        size_bytes,
        modified_at: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    })
}

pub fn list_db_backups() -> Vec<BackupFileInfo> {
    let dir = backups_dir();
    if !dir.exists() {
        return Vec::new();
    }
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            if p.extension()
                .and_then(|e| e.to_str())
                .map(|e| !e.eq_ignore_ascii_case("sql"))
                .unwrap_or(true)
            {
                continue;
            }
            let filename = entry.file_name().to_string_lossy().to_string();
            let (engine, db_name) = if let Some(rest) = filename.strip_prefix("pg__") {
                (
                    "postgres".to_string(),
                    rest.split("__")
                        .next()
                        .unwrap_or(rest)
                        .trim_end_matches(".sql")
                        .to_string(),
                )
            } else {
                (
                    "mariadb".to_string(),
                    filename
                        .split("__")
                        .next()
                        .unwrap_or(&filename)
                        .trim_end_matches(".sql")
                        .to_string(),
                )
            };
            let meta = fs::metadata(&p).ok();
            let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let modified_at = meta
                .and_then(|m| m.modified().ok())
                .map(|t| {
                    let dt: chrono::DateTime<chrono::Local> = t.into();
                    dt.format("%Y-%m-%d %H:%M:%S").to_string()
                })
                .unwrap_or_default();

            items.push(BackupFileInfo {
                filename,
                db_name,
                engine,
                path: p.to_string_lossy().to_string(),
                size_bytes,
                modified_at,
            });
        }
    }
    items.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
    items
}

pub fn restore_mariadb_sql_file(
    cfg: &AppConfig,
    db_name: &str,
    sql_path_str: &str,
) -> Result<String> {
    let db = validate_db_name(db_name)?;
    if is_system_database(&db) {
        return Err(anyhow!(
            "Refusing to restore SQL into system database '{}'.",
            db
        ));
    }
    let sql_path = PathBuf::from(sql_path_str.trim());
    if !sql_path.is_file() {
        return Err(anyhow!("SQL file not found: {}", sql_path.display()));
    }
    let ext = sql_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "sql" {
        return Err(anyhow!("Only .sql dump files can be restored."));
    }

    // Ensure target database exists before importing
    let _ = create_mariadb_database(cfg, &db)?;

    let exe = find_mysql_client(cfg)?;
    let input_file = File::open(&sql_path)
        .with_context(|| format!("Cannot open SQL file {}", sql_path.display()))?;

    let mut cmd = Command::new(exe);
    cmd.args([
        "-h",
        "127.0.0.1",
        "-P",
        &cfg.ports.mariadb.to_string(),
        "-u",
        "root",
        &db,
    ])
    .stdin(Stdio::from(input_file));
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd.output().context("Failed to execute SQL restore")?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(anyhow!("SQL restore failed: {}", stderr.trim()));
    }

    append_devdock_log(
        "INFO",
        &format!("Restored {} into database '{}'", sql_path.display(), db),
    );
    Ok(format!(
        "Imported '{}' into database '{}' successfully!",
        sql_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "dump.sql".to_string()),
        db
    ))
}

pub fn delete_db_backup(filename: &str) -> Result<()> {
    validate_safe_segment("backup filename", filename)?;
    if !filename.to_ascii_lowercase().ends_with(".sql") {
        return Err(anyhow!("Can only delete .sql backup files."));
    }
    let dir = backups_dir();
    let target = dir.join(filename);
    if !target.is_file() {
        return Err(anyhow!("Backup file '{}' not found.", filename));
    }
    let canon_dir = fs::canonicalize(&dir)?;
    let canon_target = fs::canonicalize(&target)?;
    if !canon_target.starts_with(&canon_dir) || canon_target == canon_dir {
        return Err(anyhow!("Refusing to delete file outside backups directory."));
    }
    fs::remove_file(&canon_target)?;
    append_devdock_log("INFO", &format!("Deleted SQL backup '{}'", filename));
    Ok(())
}

/// Merges key/value pairs into an existing `.env` text while preserving comments & unrelated keys.
pub fn merge_env_content(existing: &str, updates: &[(&str, String)]) -> String {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut lines: Vec<String> = existing
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                if let Some((k, _)) = trimmed.split_once('=') {
                    let key = k.trim();
                    for (uk, uv) in updates {
                        if key == *uk {
                            seen.insert(*uk);
                            return format!("{}={}", uk, uv);
                        }
                    }
                }
            }
            line.to_string()
        })
        .collect();

    let missing: Vec<String> = updates
        .iter()
        .filter(|(k, _)| !seen.contains(*k))
        .map(|(k, v)| format!("{}={}", k, v))
        .collect();

    if !missing.is_empty() {
        if !lines.is_empty() && !lines.last().map(|l| l.trim().is_empty()).unwrap_or(true) {
            lines.push(String::new());
        }
        lines.push("# Synced by DevDock".to_string());
        lines.extend(missing);
    }

    let mut out = lines.join("\n");
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn suggest_db_name_from_project(project_dir: &Path) -> String {
    let raw = project_dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "app".to_string());
    let mut slug: String = raw
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    while slug.contains("__") {
        slug = slug.replace("__", "_");
    }
    slug = slug.trim_matches('_').chars().take(48).collect();
    if slug.is_empty() || !slug.chars().next().unwrap().is_ascii_alphabetic() {
        format!("db_{}", if slug.is_empty() { "app" } else { &slug })
    } else {
        slug
    }
}

/// 1-Click Auto-Wires a project's `.env` file with DevDock's active URL, MariaDB, Redis, and Mailpit settings.
pub fn auto_wire_project_env(
    cfg: &AppConfig,
    project_path: &str,
    site_url: &str,
    db_name: Option<String>,
) -> Result<String> {
    let dir = PathBuf::from(project_path.trim());
    if !dir.is_dir() {
        return Err(anyhow!("Project directory does not exist: {}", project_path));
    }

    let db = match db_name.filter(|s| !s.trim().is_empty()) {
        Some(custom) => validate_db_name(&custom)?,
        None => suggest_db_name_from_project(&dir),
    };

    let env_path = dir.join(".env");
    let example_path = dir.join(".env.example");
    let base_content = if env_path.is_file() {
        fs::read_to_string(&env_path).unwrap_or_default()
    } else if example_path.is_file() {
        fs::read_to_string(&example_path).unwrap_or_default()
    } else {
        String::new()
    };

    let clean_url = site_url
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect::<String>();

    let updates = [
        ("APP_URL", clean_url),
        ("DB_CONNECTION", "mysql".to_string()),
        ("DB_HOST", "127.0.0.1".to_string()),
        ("DB_PORT", cfg.ports.mariadb.to_string()),
        ("DB_DATABASE", db.clone()),
        ("DB_USERNAME", "root".to_string()),
        ("DB_PASSWORD", String::new()),
        ("REDIS_HOST", "127.0.0.1".to_string()),
        ("REDIS_PORT", cfg.ports.redis.to_string()),
        ("MAIL_MAILER", "smtp".to_string()),
        ("MAIL_HOST", "127.0.0.1".to_string()),
        ("MAIL_PORT", cfg.ports.mailpit_smtp.to_string()),
    ];

    let merged = merge_env_content(&base_content, &updates);
    let tmp = dir.join(".env.devdock.tmp");
    fs::write(&tmp, &merged)?;
    if fs::rename(&tmp, &env_path).is_err() {
        fs::write(&env_path, &merged)?;
        let _ = fs::remove_file(&tmp);
    }

    // Best-effort: auto-create the database in MariaDB if MariaDB is running
    let mut db_note = String::new();
    if crate::services::is_port_open(cfg.ports.mariadb)
        && create_mariadb_database(cfg, &db).is_ok()
    {
        db_note = format!(" & created DB '{}'", db);
    }

    let msg = format!(
        "Synced .env (DB: {}:{}/{}, Redis: :{}, Mailpit: :{}){}.",
        "127.0.0.1", cfg.ports.mariadb, db, cfg.ports.redis, cfg.ports.mailpit_smtp, db_note
    );
    append_devdock_log("INFO", &format!("Auto-wired .env for {}: {}", dir.display(), msg));
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_db_name_blocks_sql_injection() {
        assert!(validate_db_name("my_laravel_app").is_ok());
        assert!(validate_db_name("_app2").is_ok());
        assert!(validate_db_name("app; DROP DATABASE mysql;--").is_err());
        assert!(validate_db_name("app`test").is_err());
        assert!(validate_db_name("123numeric").is_err());
        assert!(validate_db_name("has space").is_err());
        assert!(validate_db_name("has-dash").is_err());
        assert!(validate_db_name("").is_err());
        assert!(validate_db_name(&"a".repeat(65)).is_err());
    }

    #[test]
    fn test_system_database_protection() {
        assert!(is_system_database("mysql"));
        assert!(is_system_database("INFORMATION_SCHEMA"));
        assert!(is_system_database("performance_schema"));
        assert!(is_system_database("sys"));
        assert!(!is_system_database("my_app"));

        assert!(is_postgres_system_database("postgres"));
        assert!(is_postgres_system_database("TEMPLATE0"));
        assert!(is_postgres_system_database("template1"));
        assert!(!is_postgres_system_database("my_pg_app"));
    }

    #[test]
    fn test_delete_db_backup_blocks_traversal() {
        assert!(delete_db_backup("../../config.json").is_err());
        assert!(delete_db_backup("..\\config.json").is_err());
        assert!(delete_db_backup("not_a_sql.txt").is_err());
    }

    #[test]
    fn test_merge_env_content_preserves_comments_and_updates_ports() {
        let existing = "# App Config\nAPP_NAME=MyShop\nDB_PORT=3306\nDB_DATABASE=old\n";
        let merged = merge_env_content(
            existing,
            &[
                ("DB_PORT", "3307".to_string()),
                ("DB_DATABASE", "myshop".to_string()),
                ("MAIL_PORT", "1025".to_string()),
            ],
        );
        assert!(merged.contains("# App Config"));
        assert!(merged.contains("APP_NAME=MyShop"));
        assert!(merged.contains("DB_PORT=3307"));
        assert!(merged.contains("DB_DATABASE=myshop"));
        assert!(merged.contains("MAIL_PORT=1025"));
        assert!(!merged.contains("DB_PORT=3306"));
    }

    #[test]
    fn test_suggest_db_name_from_project() {
        assert_eq!(
            suggest_db_name_from_project(Path::new(r"D:\Projects\My-Cool App!")),
            "my_cool_app"
        );
        assert_eq!(
            suggest_db_name_from_project(Path::new(r"D:\Projects\123shop")),
            "db_123shop"
        );
    }
}
