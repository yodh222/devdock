use crate::catalog::RuntimeRelease;
use crate::config::{
    append_devdock_log, bin_dir, data_dir, save_config, tmp_dir, unwrap_single_subdir,
    validate_safe_segment,
};
use crate::state::AppState;
use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const MAX_ARCHIVE_ENTRIES: usize = 50_000;
const MAX_ARCHIVE_BYTES: u64 = 2 * 1024 * 1024 * 1024; // 2 GiB safety cap

struct TempFileGuard(PathBuf);
impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn validate_download_url(url: &str) -> Result<()> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        return Err(anyhow!(
            "Refusing to download from non-HTTPS URL: {}",
            trimmed
        ));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(anyhow!("Download URL contains invalid characters."));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressEvent {
    pub tool_id: String,
    pub version: String,
    pub stage: String, // "downloading" | "extracting" | "configuring" | "done" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub message: String,
}

fn emit_progress(app: &AppHandle, event: DownloadProgressEvent) {
    let _ = app.emit("download-progress", event);
}

pub async fn install_runtime(
    app: AppHandle,
    state: &AppState,
    tool_id: String,
    release: RuntimeRelease,
) -> Result<()> {
    validate_safe_segment("tool_id", &tool_id)?;
    validate_safe_segment("version", &release.version)?;
    validate_download_url(&release.download_url)?;

    let key = format!("{}:{}", tool_id, release.version);
    {
        let mut active = state.active_downloads.write().await;
        if active.contains_key(&key) {
            return Err(anyhow!("Already downloading {} {}", tool_id, release.version));
        }
        active.insert(key.clone(), true);
    }

    let result = do_install(&app, state, &tool_id, &release).await;

    {
        let mut active = state.active_downloads.write().await;
        active.remove(&key);
    }

    if let Err(ref e) = result {
        append_devdock_log(
            "ERROR",
            &format!("Install failed for {} {}: {}", tool_id, release.version, e),
        );
        emit_progress(
            &app,
            DownloadProgressEvent {
                tool_id: tool_id.clone(),
                version: release.version.clone(),
                stage: "error".to_string(),
                downloaded_bytes: 0,
                total_bytes: 0,
                percent: 0.0,
                message: e.to_string(),
            },
        );
    }

    result
}

async fn do_install(
    app: &AppHandle,
    state: &AppState,
    tool_id: &str,
    release: &RuntimeRelease,
) -> Result<()> {
    append_devdock_log(
        "INFO",
        &format!(
            "Installing {} {} from {}",
            tool_id, release.version, release.download_url
        ),
    );

    emit_progress(
        app,
        DownloadProgressEvent {
            tool_id: tool_id.to_string(),
            version: release.version.clone(),
            stage: "downloading".to_string(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 0.0,
            message: format!("Connecting to download {} {}...", tool_id, release.version),
        },
    );

    let client = reqwest::Client::builder()
        .user_agent("DevDock/1.3 (Windows NT 10.0; Win64; x64)")
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .build()?;

    let resp = client
        .get(&release.download_url)
        .send()
        .await
        .with_context(|| format!("Failed to fetch {}", release.download_url))?;

    if !resp.status().is_success() {
        return Err(anyhow!(
            "Download returned HTTP {} for {}",
            resp.status(),
            release.download_url
        ));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    fs::create_dir_all(tmp_dir())?;
    let ext = match release.file_type.as_str() {
        "phar" => "phar",
        "php" => "php",
        "tar.gz" => "tar.gz",
        _ => "zip",
    };
    let tmp_file_path = tmp_dir().join(format!("{}-{}.{}", tool_id, release.version, ext));
    let _tmp_guard = TempFileGuard(tmp_file_path.clone());

    let mut file = File::create(&tmp_file_path)?;
    let mut downloaded: u64 = 0;
    let mut last_emit_pct: f64 = -1.0;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("Network error while streaming download")?;
        file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;

        let pct = if total_bytes > 0 {
            (downloaded as f64 / total_bytes as f64) * 100.0
        } else {
            0.0
        };

        if (pct - last_emit_pct).abs() >= 1.5 || downloaded == total_bytes {
            last_emit_pct = pct;
            emit_progress(
                app,
                DownloadProgressEvent {
                    tool_id: tool_id.to_string(),
                    version: release.version.clone(),
                    stage: "downloading".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: pct.min(100.0),
                    message: format!(
                        "Downloading {:.1} MB{}",
                        downloaded as f64 / 1_048_576.0,
                        if total_bytes > 0 {
                            format!(" / {:.1} MB", total_bytes as f64 / 1_048_576.0)
                        } else {
                            String::new()
                        }
                    ),
                },
            );
        }
    }
    file.flush()?;
    drop(file);

    let target_dir = bin_dir().join(tool_id).join(&release.version);
    if target_dir.exists() {
        let _ = fs::remove_dir_all(&target_dir);
    }
    fs::create_dir_all(&target_dir)?;

    if release.file_type == "phar" {
        emit_progress(
            app,
            DownloadProgressEvent {
                tool_id: tool_id.to_string(),
                version: release.version.clone(),
                stage: "configuring".to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: 92.0,
                message: "Configuring Composer wrapper...".to_string(),
            },
        );
        let phar_dest = target_dir.join("composer.phar");
        fs::copy(&tmp_file_path, &phar_dest)?;
        let bat_dest = target_dir.join("composer.bat");
        fs::write(&bat_dest, "@echo off\r\nphp \"%~dp0composer.phar\" %*\r\n")?;
    } else if release.file_type == "php" {
        emit_progress(
            app,
            DownloadProgressEvent {
                tool_id: tool_id.to_string(),
                version: release.version.clone(),
                stage: "configuring".to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: 92.0,
                message: format!("Configuring {} web app...", tool_id),
            },
        );
        let index_dest = target_dir.join("index.php");
        fs::copy(&tmp_file_path, &index_dest)?;
    } else if release.file_type == "tar.gz" {
        emit_progress(
            app,
            DownloadProgressEvent {
                tool_id: tool_id.to_string(),
                version: release.version.clone(),
                stage: "extracting".to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: 85.0,
                message: format!("Extracting {} {} (.tar.gz)...", tool_id, release.version),
            },
        );

        let tar_path = tmp_file_path.clone();
        let extract_dest = target_dir.clone();
        tokio::task::spawn_blocking(move || extract_tar_gz(&tar_path, &extract_dest)).await??;
    } else {
        emit_progress(
            app,
            DownloadProgressEvent {
                tool_id: tool_id.to_string(),
                version: release.version.clone(),
                stage: "extracting".to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
                percent: 85.0,
                message: format!("Extracting {} {}...", tool_id, release.version),
            },
        );

        let zip_path = tmp_file_path.clone();
        let extract_dest = target_dir.clone();
        tokio::task::spawn_blocking(move || extract_zip(&zip_path, &extract_dest)).await??;
    }

    let _ = fs::remove_file(&tmp_file_path);

    // Post-install configuration
    emit_progress(
        app,
        DownloadProgressEvent {
            tool_id: tool_id.to_string(),
            version: release.version.clone(),
            stage: "configuring".to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            percent: 95.0,
            message: format!("Configuring {} {}...", tool_id, release.version),
        },
    );

    let root = unwrap_single_subdir(&target_dir);
    post_install_setup(tool_id, &root)?;

    // Activate newly installed version & regenerate dynamic CLI shims automatically
    {
        let mut cfg = state.config.write().await;
        cfg.active_versions
            .insert(tool_id.to_string(), release.version.clone());
        save_config(&cfg)?;
        let _ = crate::shims::regenerate_shims(&cfg);
    }

    append_devdock_log(
        "INFO",
        &format!("Installed & activated {} {}", tool_id, release.version),
    );

    emit_progress(
        app,
        DownloadProgressEvent {
            tool_id: tool_id.to_string(),
            version: release.version.clone(),
            stage: "done".to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            percent: 100.0,
            message: format!("{} {} is ready!", tool_id, release.version),
        },
    );

    Ok(())
}

fn sanitize_archive_rel_path(raw: &Path) -> Result<PathBuf> {
    let mut clean = PathBuf::new();
    for comp in raw.components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(anyhow!(
                    "Archive entry contains forbidden path traversal component: {}",
                    raw.display()
                ));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(anyhow!("Archive entry resolved to an empty path"));
    }
    Ok(clean)
}

pub fn extract_tar_gz(tar_gz_path: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    let file = File::open(tar_gz_path)?;
    let gz = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(gz);

    let mut total_written: u64 = 0;
    let mut entry_count: usize = 0;

    for entry_res in archive.entries()? {
        entry_count += 1;
        if entry_count > MAX_ARCHIVE_ENTRIES {
            return Err(anyhow!(
                "Archive exceeds maximum allowed entry count ({})",
                MAX_ARCHIVE_ENTRIES
            ));
        }

        let mut entry = entry_res?;
        let entry_type = entry.header().entry_type();
        if entry_type.is_symlink() || entry_type.is_hard_link() {
            return Err(anyhow!(
                "Archive contains disallowed symlink/hardlink entry"
            ));
        }

        let rel = entry.path()?;
        let clean_rel = sanitize_archive_rel_path(&rel)?;
        let out_path = dest.join(clean_rel);

        if entry_type.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else if entry_type.is_file() {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let remaining = MAX_ARCHIVE_BYTES.saturating_sub(total_written);
            let mut limited = (&mut entry).take(remaining.saturating_add(1));
            let mut outfile = File::create(&out_path)?;
            let copied = std::io::copy(&mut limited, &mut outfile)?;
            total_written = total_written.saturating_add(copied);
            if total_written > MAX_ARCHIVE_BYTES {
                return Err(anyhow!(
                    "Archive extraction aborted: decompressed size exceeded safety limit"
                ));
            }
        }
    }
    Ok(())
}

pub fn extract_zip(zip_path: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(anyhow!(
            "ZIP archive exceeds maximum allowed entry count ({})",
            MAX_ARCHIVE_ENTRIES
        ));
    }

    let mut total_written: u64 = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(enclosed) = entry.enclosed_name() else {
            return Err(anyhow!(
                "ZIP archive contains unsafe path traversal entry: {}",
                entry.name()
            ));
        };
        let out_path = dest.join(enclosed);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let remaining = MAX_ARCHIVE_BYTES.saturating_sub(total_written);
            let mut limited = (&mut entry).take(remaining.saturating_add(1));
            let mut outfile = File::create(&out_path)?;
            let copied = std::io::copy(&mut limited, &mut outfile)?;
            total_written = total_written.saturating_add(copied);
            if total_written > MAX_ARCHIVE_BYTES {
                return Err(anyhow!(
                    "ZIP extraction aborted: decompressed size exceeded safety limit"
                ));
            }
        }
    }
    Ok(())
}

fn post_install_setup(tool_id: &str, root: &Path) -> Result<()> {
    if tool_id == "php" {
        let ini_path = root.join("php.ini");
        if !ini_path.exists() {
            let dev_ini = root.join("php.ini-development");
            if dev_ini.exists() {
                let mut content = fs::read_to_string(&dev_ini)?;
                // Enable essential extensions for Laravel / WordPress / modern PHP out-of-the-box
                let defaults = [
                    ";extension_dir = \"ext\"",
                    ";extension=curl",
                    ";extension=fileinfo",
                    ";extension=gd",
                    ";extension=intl",
                    ";extension=mbstring",
                    ";extension=mysqli",
                    ";extension=openssl",
                    ";extension=pdo_mysql",
                    ";extension=pdo_sqlite",
                    ";extension=sqlite3",
                    ";extension=zip",
                ];
                for line in defaults {
                    let uncommented = line.trim_start_matches(';');
                    content = content.replace(line, uncommented);
                }
                // Sensible dev defaults
                content = content
                    .replace("memory_limit = 128M", "memory_limit = 512M")
                    .replace("upload_max_filesize = 2M", "upload_max_filesize = 128M")
                    .replace("post_max_size = 8M", "post_max_size = 128M")
                    .replace("max_execution_time = 30", "max_execution_time = 120");
                fs::write(&ini_path, content)?;
            }
        }
    } else if tool_id == "mariadb" {
        // Initialize MariaDB data directory if empty
        let db_data = data_dir().join("mariadb");
        let is_empty = fs::read_dir(&db_data)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true);
        if is_empty {
            let install_db = root.join("bin").join("mariadb-install-db.exe");
            let alt_install_db = root.join("bin").join("mysql_install_db.exe");
            let installer = if install_db.exists() {
                Some(install_db)
            } else if alt_install_db.exists() {
                Some(alt_install_db)
            } else {
                None
            };
            if let Some(exe) = installer {
                let mut cmd = std::process::Command::new(exe);
                cmd.arg(format!("--datadir={}", db_data.to_string_lossy()));
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000);
                }
                let _ = cmd.output();
            }
        }
    } else if tool_id == "postgres" {
        let pg_data = data_dir().join("postgres");
        let is_empty = fs::read_dir(&pg_data)
            .map(|mut d| d.next().is_none())
            .unwrap_or(true);
        if is_empty {
            let initdb = root.join("bin").join("initdb.exe");
            if initdb.exists() {
                let mut cmd = std::process::Command::new(initdb);
                cmd.args([
                    "-D",
                    &pg_data.to_string_lossy(),
                    "-U",
                    "postgres",
                    "-E",
                    "UTF8",
                    "--no-locale",
                ]);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000);
                }
                let _ = cmd.output();
            }
        }
    } else if tool_id == "adminer" {
        // Install a clean dark minimalist Adminer CSS skin automatically!
        let css_path = root.join("adminer.css");
        if !css_path.exists() {
            let _ = fs::write(
                &css_path,
                r#"body { font-family: Inter, system-ui, sans-serif; background: #0b1120; color: #e2e8f0; }
a, a:visited { color: #34d399; text-decoration: none; }
a:hover { text-decoration: underline; }
#menu { background: #0f172a; border-right: 1px solid #1e293b; color: #cbd5e1; }
#menu h1 { background: #0f172a; border-bottom: 1px solid #1e293b; color: #f8fafc; }
#content { background: #0b1120; }
table { border-color: #1e293b; }
th, thead td { background: #1e293b; color: #f1f5f9; border-color: #334155; }
td { background: #0f172a; border-color: #1e293b; color: #e2e8f0; }
tr.odd td { background: #111827; }
input, select, textarea { background: #0f172a; color: #f8fafc; border: 1px solid #334155; border-radius: 6px; padding: 4px 8px; }
input[type=submit] { background: #22c55e; color: #052e16; font-weight: 600; border: none; padding: 6px 14px; cursor: pointer; }
.message { background: rgba(34,197,94,0.12); border: 1px solid rgba(34,197,94,0.3); color: #4ade80; }
.error { background: rgba(239,68,68,0.12); border: 1px solid rgba(239,68,68,0.3); color: #f87171; }
"#,
            );
        }
    } else if tool_id == "phpmyadmin" {
        // Auto-configure phpMyAdmin for 1-click local MariaDB/MySQL root login (no password prompt friction!)
        let cfg_path = root.join("config.inc.php");
        let pma_cfg = r#"<?php
$cfg['blowfish_secret'] = 'devdock-local-pma-secret-32chars!';
$i = 0;
$i++;
$cfg['Servers'][$i]['auth_type'] = 'config';
$cfg['Servers'][$i]['host'] = '127.0.0.1';
$cfg['Servers'][$i]['user'] = 'root';
$cfg['Servers'][$i]['password'] = '';
$cfg['Servers'][$i]['AllowNoPassword'] = true;
$cfg['SendErrorReports'] = 'never';
"#;
        let _ = fs::write(&cfg_path, pma_cfg);
    }
    Ok(())
}

pub async fn uninstall_runtime(state: &AppState, tool_id: &str, version: &str) -> Result<()> {
    validate_safe_segment("tool_id", tool_id)?;
    validate_safe_segment("version", version)?;

    let root_bin = bin_dir();
    let target = root_bin.join(tool_id).join(version);
    if target.exists() {
        let canon_bin = fs::canonicalize(&root_bin)?;
        let canon_target = fs::canonicalize(&target)?;
        if !canon_target.starts_with(&canon_bin) || canon_target == canon_bin {
            return Err(anyhow!(
                "Refusing to remove path outside DevDock bin directory"
            ));
        }
        fs::remove_dir_all(&canon_target)
            .with_context(|| format!("Cannot remove {} {} (is it currently running?)", tool_id, version))?;
    }
    {
        let mut cfg = state.config.write().await;
        crate::config::sync_installed_active_versions(&mut cfg);
        save_config(&cfg)?;
        let _ = crate::shims::regenerate_shims(&cfg);
    }
    append_devdock_log("INFO", &format!("Uninstalled {} {}", tool_id, version));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    #[test]
    fn test_validate_download_url_requires_https() {
        assert!(validate_download_url("https://nginx.org/download/nginx-1.28.0.zip").is_ok());
        assert!(validate_download_url("http://insecure.example/foo.zip").is_err());
        assert!(validate_download_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_download_url("https://example.com/a\nb").is_err());
    }

    #[test]
    fn test_extract_zip_blocks_zip_slip() {
        let temp_root = std::env::temp_dir().join(format!(
            "devdock-test-zipslip-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&temp_root);
        fs::create_dir_all(&temp_root).unwrap();

        let zip_path = temp_root.join("evil.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("../../escape.txt", options).unwrap();
            zip.write_all(b"pwned").unwrap();
            zip.finish().unwrap();
        }

        let extract_dir = temp_root.join("out");
        let res = extract_zip(&zip_path, &extract_dir);
        assert!(res.is_err(), "Zip Slip entry must be rejected");
        assert!(!temp_root.join("escape.txt").exists());
        let _ = fs::remove_dir_all(&temp_root);
    }

    #[test]
    fn test_extract_tar_gz_blocks_tar_slip() {
        let temp_root = std::env::temp_dir().join(format!(
            "devdock-test-tarslip-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&temp_root);
        fs::create_dir_all(&temp_root).unwrap();

        let tar_path = temp_root.join("evil.tar.gz");
        {
            let file = File::create(&tar_path).unwrap();
            let enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
            let mut builder = tar::Builder::new(enc);
            let mut header = tar::Header::new_gnu();
            header.set_entry_type(tar::EntryType::Symlink);
            header.set_size(0);
            header.set_cksum();
            builder
                .append_link(&mut header, "evil_link", "C:\\Windows\\System32")
                .unwrap();
            builder.finish().unwrap();
        }

        let extract_dir = temp_root.join("out");
        let res = extract_tar_gz(&tar_path, &extract_dir);
        assert!(res.is_err(), "Symlink inside tar.gz must be rejected");
        let _ = fs::remove_dir_all(&temp_root);
    }
}
