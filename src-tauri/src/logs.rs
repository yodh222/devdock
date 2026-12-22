use crate::config::logs_dir;
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const MAX_TAIL_READ_BYTES: u64 = 256 * 1024; // 256 KiB cap to prevent OOM on huge logs
const MAX_LINES_CAP: usize = 5000;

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
        ("apache-error", "Apache Error", "apache-error.log"),
        ("apache-access", "Apache Access", "apache-access.log"),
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

fn filename_for_log_id(id: &str) -> Option<&'static str> {
    match id {
        "devdock" => Some("devdock.log"),
        "nginx-error" => Some("nginx-error.log"),
        "nginx-access" => Some("nginx-access.log"),
        "apache-error" => Some("apache-error.log"),
        "apache-access" => Some("apache-access.log"),
        "php" => Some("php-cgi.log"),
        "mariadb" => Some("mariadb.log"),
        "postgres" => Some("postgres.log"),
        "redis" => Some("redis.log"),
        "mailpit" => Some("mailpit.log"),
        _ => None,
    }
}

fn read_file_tail_bounded(path: &Path, max_lines: usize) -> String {
    if max_lines == 0 {
        return String::new();
    }
    let capped_lines = max_lines.min(MAX_LINES_CAP);
    let Ok(mut file) = File::open(path) else {
        return String::new();
    };
    let Ok(meta) = file.metadata() else {
        return String::new();
    };
    let file_len = meta.len();
    let mut skipped_prefix = false;
    if file_len > MAX_TAIL_READ_BYTES {
        if file
            .seek(SeekFrom::Start(file_len - MAX_TAIL_READ_BYTES))
            .is_ok()
        {
            skipped_prefix = true;
        }
    }

    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() {
        return String::new();
    }

    let content = String::from_utf8_lossy(&buf);
    let mut lines: Vec<&str> = content.lines().collect();
    // Drop the potentially truncated first line if we seeked into the middle of the file
    if skipped_prefix && !lines.is_empty() {
        lines.remove(0);
    }
    let start = lines.len().saturating_sub(capped_lines);
    lines[start..].join("\n")
}

pub fn read_log_tail(id: &str, max_lines: usize) -> String {
    let Some(filename) = filename_for_log_id(id) else {
        return String::new();
    };
    let path = logs_dir().join(filename);
    read_file_tail_bounded(&path, max_lines)
}

pub fn clear_log(id: &str) -> Result<()> {
    let filename = filename_for_log_id(id)
        .ok_or_else(|| anyhow!("Unknown log source id: '{}'", id))?;
    let path = logs_dir().join(filename);
    if path.exists() {
        fs::write(path, "")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unknown_log_id_rejected() {
        assert!(filename_for_log_id("../../etc/passwd").is_none());
        assert!(filename_for_log_id("unknown").is_none());
        assert!(clear_log("unknown-log-source").is_err());
        assert_eq!(read_log_tail("unknown-log-source", 100), "");
    }

    #[test]
    fn test_bounded_tail_handles_binary_and_large_files() {
        let tmp = std::env::temp_dir().join(format!("devdock-log-test-{}.log", std::process::id()));
        let mut data = Vec::new();
        for i in 0..5000 {
            data.extend_from_slice(format!("line {:05} payload-xxxxxxxxxxxxxxxxxxxxxxxxxxxx\n", i).as_bytes());
        }
        // Append invalid UTF-8 bytes at the end
        data.extend_from_slice(&[0xff, 0xfe, b' ', b'e', b'n', b'd', b'\n']);
        fs::write(&tmp, &data).unwrap();

        let tail = read_file_tail_bounded(&tmp, 3);
        let lines: Vec<&str> = tail.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[2].ends_with("end"));

        assert_eq!(read_file_tail_bounded(&tmp, 0), "");
        let _ = fs::remove_file(&tmp);
    }
}
