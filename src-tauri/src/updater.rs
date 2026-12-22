use crate::config::{append_devdock_log, tmp_dir, validate_safe_segment};
use crate::downloader::validate_download_url;
use anyhow::{anyhow, Context, Result};
use futures_util::StreamExt;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub const GITHUB_REPO: &str = "yodh222/devdock";
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024; // 512 MiB safety cap

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub release_notes: String,
    pub published_at: Option<String>,
    pub release_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateProgressEvent {
    pub version: String,
    pub stage: String, // "downloading" | "launching" | "done" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub message: String,
}

fn emit_update_progress(app: &AppHandle, event: AppUpdateProgressEvent) {
    let _ = app.emit("app-update-progress", event);
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let cur_clean = current.trim().trim_start_matches('v');
    let lat_clean = latest.trim().trim_start_matches('v');
    match (Version::parse(cur_clean), Version::parse(lat_clean)) {
        (Ok(c), Ok(l)) => l > c,
        _ => false,
    }
}

pub fn validate_update_download_url(url: &str) -> Result<()> {
    validate_download_url(url)?;
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|e| anyhow!("Malformed update download URL: {}", e))?;
    if parsed.scheme() != "https" {
        return Err(anyhow!("Update download URL must use HTTPS"));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(anyhow!(
            "Update download URL must not contain embedded credentials"
        ));
    }
    let Some(host) = parsed.host_str() else {
        return Err(anyhow!("Update download URL is missing a valid host"));
    };
    let host_lower = host.to_ascii_lowercase();
    let allowed = host_lower == "github.com"
        || host_lower == "githubusercontent.com"
        || host_lower.ends_with(".githubusercontent.com");
    if !allowed {
        return Err(anyhow!(
            "Refusing to download DevDock update from untrusted host '{}'",
            host
        ));
    }
    Ok(())
}

fn build_updater_http_client(timeout_secs: Option<u64>) -> Result<reqwest::Client> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            return attempt.error("Too many redirects while downloading DevDock update");
        }
        let url_str = attempt.url().as_str();
        if validate_update_download_url(url_str).is_err() {
            return attempt.error("Blocked redirect to untrusted update host");
        }
        attempt.follow()
    });
    let mut builder = reqwest::Client::builder()
        .user_agent(format!(
            "DevDock/{} (+https://github.com/{})",
            CURRENT_VERSION, GITHUB_REPO
        ))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(60))
        .redirect(policy);
    if let Some(secs) = timeout_secs {
        builder = builder.timeout(Duration::from_secs(secs));
    }
    Ok(builder.build()?)
}

fn select_windows_installer_asset(
    assets: &[serde_json::Value],
) -> Option<(String, String, u64)> {
    let mut best_msi: Option<(String, String, u64)> = None;

    for asset in assets {
        let (Some(name), Some(dl)) = (
            asset["name"].as_str(),
            asset["browser_download_url"].as_str(),
        ) else {
            continue;
        };
        if validate_safe_segment("asset_name", name).is_err()
            || validate_update_download_url(dl).is_err()
        {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        let size = asset["size"].as_u64().unwrap_or(0);
        if lower.ends_with(".exe") {
            return Some((name.to_string(), dl.to_string(), size));
        }
        if lower.ends_with(".msi") && best_msi.is_none() {
            best_msi = Some((name.to_string(), dl.to_string(), size));
        }
    }

    best_msi
}

pub async fn check_for_app_update() -> Result<AppUpdateInfo> {
    let client = reqwest::Client::builder()
        .user_agent(format!("DevDock/{} (+https://github.com/{})", CURRENT_VERSION, GITHUB_REPO))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(15))
        .build()?;

    let api_url = format!("https://api.github.com/repos/{}/releases/latest", GITHUB_REPO);
    let resp = client
        .get(&api_url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("Failed to reach GitHub Releases API")?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(AppUpdateInfo {
            current_version: CURRENT_VERSION.to_string(),
            latest_version: CURRENT_VERSION.to_string(),
            update_available: false,
            release_name: format!("DevDock v{}", CURRENT_VERSION),
            release_notes: "No GitHub releases published yet.".to_string(),
            published_at: None,
            release_url: format!("https://github.com/{}/releases", GITHUB_REPO),
            download_url: None,
            asset_name: None,
            asset_size_bytes: 0,
        });
    }

    if !resp.status().is_success() {
        return Err(anyhow!(
            "GitHub Releases API returned HTTP {}",
            resp.status()
        ));
    }

    let val: serde_json::Value = resp.json().await.context("Invalid GitHub Releases JSON")?;
    let tag = val["tag_name"]
        .as_str()
        .unwrap_or(CURRENT_VERSION)
        .trim_start_matches('v')
        .to_string();
    let release_name = val["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&tag)
        .to_string();
    let release_notes = val["body"].as_str().unwrap_or("").trim().to_string();
    let published_at = val["published_at"].as_str().map(|s| s.to_string());
    let release_url = val["html_url"]
        .as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("https://github.com/{}/releases", GITHUB_REPO));

    let picked = val["assets"]
        .as_array()
        .and_then(|arr| select_windows_installer_asset(arr));

    let (asset_name, download_url, asset_size_bytes) = match picked {
        Some((n, u, sz)) => (Some(n), Some(u), sz),
        None => (None, None, 0),
    };

    let update_available = is_newer_version(CURRENT_VERSION, &tag);

    Ok(AppUpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: tag,
        update_available,
        release_name,
        release_notes,
        published_at,
        release_url,
        download_url,
        asset_name,
        asset_size_bytes,
    })
}

pub async fn download_and_launch_update(
    app: &AppHandle,
    info: &AppUpdateInfo,
    silent: bool,
) -> Result<String> {
    let download_url = info
        .download_url
        .as_deref()
        .ok_or_else(|| {
            anyhow!(
                "No Windows installer (.exe/.msi) attached to release v{}. Please download from GitHub Releases.",
                info.latest_version
            )
        })?;
    let asset_name = info
        .asset_name
        .as_deref()
        .ok_or_else(|| anyhow!("Missing installer asset filename."))?;

    validate_update_download_url(download_url)?;
    validate_safe_segment("asset_name", asset_name)?;

    let lower_asset = asset_name.to_ascii_lowercase();
    if !(lower_asset.ends_with(".exe") || lower_asset.ends_with(".msi")) {
        return Err(anyhow!(
            "Unsupported installer extension for '{}'",
            asset_name
        ));
    }

    append_devdock_log(
        "INFO",
        &format!(
            "Downloading DevDock v{} update ({})",
            info.latest_version, asset_name
        ),
    );

    emit_update_progress(
        app,
        AppUpdateProgressEvent {
            version: info.latest_version.clone(),
            stage: "downloading".to_string(),
            downloaded_bytes: 0,
            total_bytes: info.asset_size_bytes,
            percent: 0.0,
            message: format!("Connecting to download DevDock v{}...", info.latest_version),
        },
    );

    let client = build_updater_http_client(None)?;

    let resp = client
        .get(download_url)
        .send()
        .await
        .with_context(|| format!("Failed to download {}", download_url))?;

    if !resp.status().is_success() {
        return Err(anyhow!(
            "Update download failed with HTTP {}",
            resp.status()
        ));
    }

    let total_bytes = resp.content_length().unwrap_or(info.asset_size_bytes);
    if total_bytes > MAX_INSTALLER_BYTES {
        return Err(anyhow!("Installer exceeds maximum allowed size (512 MB)."));
    }

    let update_dir = tmp_dir().join("updates");
    fs::create_dir_all(&update_dir)?;
    let installer_path: PathBuf = update_dir.join(asset_name);

    let mut file = File::create(&installer_path)?;
    let mut downloaded: u64 = 0;
    let mut last_emit_pct: f64 = -1.0;
    let mut stream = resp.bytes_stream();

    while let Some(chunk_res) = stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&installer_path);
                return Err(anyhow!("Network error during update download: {}", e));
            }
        };
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_INSTALLER_BYTES {
            drop(file);
            let _ = fs::remove_file(&installer_path);
            return Err(anyhow!("Installer exceeded maximum allowed download size."));
        }
        if let Err(e) = file.write_all(&chunk) {
            drop(file);
            let _ = fs::remove_file(&installer_path);
            return Err(e.into());
        }

        let pct = if total_bytes > 0 {
            (downloaded as f64 / total_bytes as f64) * 100.0
        } else {
            0.0
        };
        if (pct - last_emit_pct).abs() >= 2.0 || downloaded == total_bytes {
            last_emit_pct = pct;
            emit_update_progress(
                app,
                AppUpdateProgressEvent {
                    version: info.latest_version.clone(),
                    stage: "downloading".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: pct.min(100.0),
                    message: format!(
                        "Downloading v{}: {:.1} MB{}",
                        info.latest_version,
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

    emit_update_progress(
        app,
        AppUpdateProgressEvent {
            version: info.latest_version.clone(),
            stage: "launching".to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            percent: 100.0,
            message: format!("Launching DevDock v{} installer...", info.latest_version),
        },
    );

    if lower_asset.ends_with(".msi") {
        let mut cmd = Command::new("msiexec");
        cmd.arg("/i").arg(&installer_path);
        if silent {
            cmd.arg("/passive");
        }
        cmd.spawn().context("Failed to launch MSI installer")?;
    } else {
        let mut cmd = Command::new(&installer_path);
        if silent {
            cmd.arg("/S");
        }
        cmd.spawn().context("Failed to launch DevDock installer")?;
    }

    emit_update_progress(
        app,
        AppUpdateProgressEvent {
            version: info.latest_version.clone(),
            stage: "done".to_string(),
            downloaded_bytes: downloaded,
            total_bytes,
            percent: 100.0,
            message: format!("DevDock v{} installer started!", info.latest_version),
        },
    );

    append_devdock_log(
        "INFO",
        &format!("Launched DevDock v{} installer", info.latest_version),
    );
    Ok(format!(
        "Downloaded and launched DevDock v{} installer.",
        info.latest_version
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_newer_version() {
        assert!(is_newer_version("1.2.1", "1.3.0"));
        assert!(is_newer_version("v1.2.1", "v1.3.0"));
        assert!(is_newer_version("1.2.1", "2.0.0"));
        assert!(!is_newer_version("1.3.0", "1.3.0"));
        assert!(!is_newer_version("1.3.0", "1.2.1"));
        assert!(!is_newer_version("1.3.0", "not-a-version"));
    }

    #[test]
    fn test_validate_update_download_url() {
        assert!(validate_update_download_url(
            "https://github.com/yodh222/devdock/releases/download/v1.3.0/DevDock_1.3.0_x64-setup.exe"
        )
        .is_ok());
        assert!(validate_update_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset/foo.msi"
        )
        .is_ok());
        assert!(validate_update_download_url(
            "http://github.com/yodh222/devdock/releases/download/v1.3.0/setup.exe"
        )
        .is_err());
        assert!(validate_update_download_url(
            "https://evil.example.com/DevDock_setup.exe"
        )
        .is_err());
        // Adversarial URL parser confusion / SSRF bypass attempts
        assert!(validate_update_download_url(
            "https://evil.com@github.com/yodh222/devdock/setup.exe"
        )
        .is_err());
        assert!(validate_update_download_url(
            "https://github.com@evil.com/setup.exe"
        )
        .is_err());
        assert!(validate_update_download_url(
            "https://evil.com\\.githubusercontent.com/setup.exe"
        )
        .is_err());
        assert!(validate_update_download_url(
            "https://evil.com:443@objects.githubusercontent.com/setup.exe"
        )
        .is_err());
        assert!(validate_update_download_url(
            "https://notgithubusercontent.com/setup.exe"
        )
        .is_err());
    }

    #[test]
    fn test_select_windows_installer_asset() {
        let assets = vec![
            serde_json::json!({
                "name": "DevDock_1.3.0.AppImage",
                "browser_download_url": "https://github.com/yodh222/devdock/releases/download/v1.3.0/DevDock_1.3.0.AppImage",
                "size": 1000
            }),
            serde_json::json!({
                "name": "../../evil.exe",
                "browser_download_url": "https://github.com/yodh222/devdock/releases/download/v1.3.0/evil.exe",
                "size": 1000
            }),
            serde_json::json!({
                "name": "DevDock_1.3.0_x64_en-US.msi",
                "browser_download_url": "https://github.com/yodh222/devdock/releases/download/v1.3.0/DevDock_1.3.0_x64_en-US.msi",
                "size": 5000
            }),
            serde_json::json!({
                "name": "DevDock_1.3.0_x64-setup.exe",
                "browser_download_url": "https://github.com/yodh222/devdock/releases/download/v1.3.0/DevDock_1.3.0_x64-setup.exe",
                "size": 4500
            }),
        ];
        let picked = select_windows_installer_asset(&assets).unwrap();
        assert_eq!(picked.0, "DevDock_1.3.0_x64-setup.exe");
        assert_eq!(picked.2, 4500);
    }
}
