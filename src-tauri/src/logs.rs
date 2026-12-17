use crate::config::logs_dir;
use anyhow::Result;
use serde::Serialize;
use std::fs;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFileInfo {
    pub id: String,
    pub label: String,
    pub filename: String,
    pub size_bytes: u64,
}

pub fn list_log_sources() -> Vec<LogFileInfo> {
    let sources = [
        ("devdock", "DevDock Activity", "devdock.log"),
        ("nginx-error", "Nginx Error", "nginx-error.log"),
        ("nginx-access", "Nginx Access", "nginx-access.log"),
        ("php", "PHP-CGI", "php-cgi.log"),
        ("mariadb", "MariaDB", "mariadb.log"),
        ("postgres", "PostgreSQL", "postgres.log"),
        ("redis", "Redis", "redis.log"),
        ("mailpit", "Mailpit", "mailpit.log"),
    ];

    sources
        .iter()
        .map(|(id, label, filename)| {
            let path = logs_dir().join(filename);
            let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            LogFileInfo {
                id: id.to_string(),
                label: label.to_string(),
                filename: filename.to_string(),
                size_bytes: size,
            }
        })
        .collect()
}

fn filename_for_log_id(id: &str) -> &'static str {
    match id {
        "nginx-error" => "nginx-error.log",
        "nginx-access" => "nginx-access.log",
        "php" => "php-cgi.log",
        "mariadb" => "mariadb.log",
        "postgres" => "postgres.log",
        "redis" => "redis.log",
        "mailpit" => "mailpit.log",
        _ => "devdock.log",
    }
}

pub fn read_log_tail(id: &str, max_lines: usize) -> String {
    let path = logs_dir().join(filename_for_log_id(id));
    let Ok(content) = fs::read_to_string(&path) else {
        return String::new();
    };
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

pub fn clear_log(id: &str) -> Result<()> {
    let path = logs_dir().join(filename_for_log_id(id));
    if path.exists() {
        fs::write(path, "")?;
    }
    Ok(())
}
