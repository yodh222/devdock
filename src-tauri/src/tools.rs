use crate::config::{
    AppConfig, append_devdock_log, build_isolated_path, tmp_dir, validate_safe_segment,
};
use crate::downloader::extract_zip;
use anyhow::{anyhow, Context, Result};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn escape_ps_single_quoted(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('\'', "''")
}

/// Launches Windows Terminal (or PowerShell fallback) with DevDock's isolated PATH pre-injected.
pub fn open_dev_terminal(cfg: &AppConfig, working_dir: Option<String>) -> Result<()> {
    let dir = working_dir
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(&cfg.projects_dir));
    if !dir.is_dir() {
        fs::create_dir_all(&dir)?;
    }

    let isolated_path = build_isolated_path(cfg);
    let py_ver = escape_ps_single_quoted(
        cfg.active_versions
            .get("python")
            .map(|s| s.as_str())
            .unwrap_or("—"),
    );
    let php_ver = escape_ps_single_quoted(
        cfg.active_versions
            .get("php")
            .map(|s| s.as_str())
            .unwrap_or("—"),
    );
    let node_ver = escape_ps_single_quoted(
        cfg.active_versions
            .get("node")
            .map(|s| s.as_str())
            .unwrap_or("—"),
    );

    let banner = format!(
        "Write-Host 'DevDock Terminal' -ForegroundColor Green -NoNewline; Write-Host ' | Python {} | PHP {} | Node {}' -ForegroundColor DarkGray",
        py_ver, php_ver, node_ver
    );

    // Prefer Windows Terminal (`wt.exe`) if available
    let wt_result = Command::new("wt.exe")
        .args([
            "-d",
            &dir.to_string_lossy(),
            "powershell",
            "-NoExit",
            "-Command",
            &banner,
        ])
        .env("PATH", &isolated_path)
        .spawn();

    if wt_result.is_ok() {
        return Ok(());
    }

    // Fallback to classic PowerShell window
    Command::new("powershell")
        .current_dir(&dir)
        .args(["-NoExit", "-Command", &banner])
        .env("PATH", &isolated_path)
        .spawn()
        .context("Failed to launch terminal")?;

    Ok(())
}

fn find_vscode_executable() -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(';') {
            let trimmed = dir.trim();
            if trimmed.is_empty() {
                continue;
            }
            for bin in ["code.exe", "Code.exe", "code.cmd"] {
                let candidate = PathBuf::from(trimmed).join(bin);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    if let Some(local) = dirs::data_local_dir() {
        let user_install = local.join("Programs").join("Microsoft VS Code").join("Code.exe");
        if user_install.is_file() {
            return Some(user_install);
        }
    }
    let sys_install = PathBuf::from(r"C:\Program Files\Microsoft VS Code\Code.exe");
    if sys_install.is_file() {
        return Some(sys_install);
    }
    None
}

pub fn open_in_vscode(path: &str) -> Result<()> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(anyhow!("Invalid path for VS Code."));
    }
    let target = PathBuf::from(trimmed);
    if !target.exists() {
        return Err(anyhow!("Path does not exist: {}", trimmed));
    }

    let exe = find_vscode_executable()
        .ok_or_else(|| anyhow!("VS Code (`code`) not found in PATH or standard install locations"))?;

    let mut cmd = Command::new(&exe);
    cmd.arg(&target);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .context("Failed to launch VS Code")?;
    Ok(())
}

pub fn open_http_url(url: &str) -> Result<()> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
        return Err(anyhow!(
            "Refusing to open non-HTTP(S) URL: {}",
            trimmed
        ));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(anyhow!("URL contains invalid characters."));
    }
    open::that(trimmed).with_context(|| format!("Failed to open {}", trimmed))
}

pub fn validate_open_target(target: &str) -> Result<()> {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(anyhow!("Invalid target path or URL."));
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        if trimmed.chars().any(|c| c.is_whitespace()) {
            return Err(anyhow!("URL contains invalid whitespace."));
        }
        return Ok(());
    }
    let path = Path::new(trimmed);
    if path.is_dir() {
        return Ok(());
    }
    if path.is_file() {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let allowed = matches!(
            ext.as_str(),
            "ini" | "conf" | "log" | "json" | "txt" | "md" | "yaml" | "yml" | "env" | "crt" | "pem"
        );
        if allowed {
            return Ok(());
        }
        return Err(anyhow!(
            "Refusing to launch potentially executable file type '.{}'",
            ext
        ));
    }
    Err(anyhow!(
        "Refusing to open non-existent path or disallowed URI scheme: {}",
        trimmed
    ))
}

pub fn open_path_or_url(target: &str) -> Result<()> {
    validate_open_target(target)?;
    open::that(target.trim()).with_context(|| format!("Failed to open {}", target))
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &dst_path)?;
        } else if ty.is_file() {
            fs::copy(entry.path(), dst_path)?;
        }
    }
    Ok(())
}

fn move_dir_cross_volume(src: &Path, dst: &Path) -> Result<()> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_dir_recursive(src, dst)?;
    let _ = fs::remove_dir_all(src);
    Ok(())
}

/// Quick-create a new local project from a template.
pub async fn quick_create_project(
    cfg: &AppConfig,
    name: &str,
    template: &str,
) -> Result<String> {
    let clean_name: String = name
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if clean_name.is_empty() {
        return Err(anyhow!("Project name must contain letters or numbers."));
    }
    validate_safe_segment("project name", &clean_name)?;

    let www = PathBuf::from(&cfg.projects_dir);
    fs::create_dir_all(&www)?;
    let target_dir = www.join(&clean_name);
    if target_dir.exists() {
        return Err(anyhow!(
            "A folder named '{}' already exists in {}",
            clean_name,
            cfg.projects_dir
        ));
    }

    let isolated_path = build_isolated_path(cfg);

    match template {
        "blank-php" => {
            fs::create_dir_all(&target_dir)?;
            let index = format!(
                r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <title>{name}</title>
  <style>
    body {{ font-family: Inter, system-ui, sans-serif; background: #090d16; color: #f8fafc; display: grid; place-items: center; min-height: 100vh; margin: 0; }}
    .box {{ background: #111827; border: 1px solid #1f2937; padding: 32px 40px; border-radius: 14px; }}
    code {{ color: #4ade80; font-family: 'JetBrains Mono', monospace; }}
  </style>
</head>
<body>
  <div class="box">
    <h1>{name}</h1>
    <p>Created with DevDock · PHP <code><?= PHP_VERSION ?></code></p>
  </div>
</body>
</html>
"#,
                name = clean_name
            );
            fs::write(target_dir.join("index.php"), index)?;
        }
        "wordpress" => {
            append_devdock_log("INFO", &format!("Downloading WordPress for '{}'", clean_name));
            let client = reqwest::Client::builder()
                .user_agent("DevDock/1.4.1")
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(Duration::from_secs(60))
                .build()?;
            let resp = client
                .get("https://wordpress.org/latest.zip")
                .send()
                .await
                .context("Failed to connect to wordpress.org")?;
            if !resp.status().is_success() {
                return Err(anyhow!(
                    "WordPress download failed with HTTP {}",
                    resp.status()
                ));
            }
            let bytes = resp.bytes().await?;
            fs::create_dir_all(tmp_dir())?;
            let zip_file = tmp_dir().join(format!("wp-{}.zip", clean_name));
            let stage = tmp_dir().join(format!("wp-extract-{}", clean_name));
            let mut f = File::create(&zip_file)?;
            f.write_all(&bytes)?;
            drop(f);

            if stage.exists() {
                let _ = fs::remove_dir_all(&stage);
            }
            fs::create_dir_all(&stage)?;
            let zp = zip_file.clone();
            let st = stage.clone();
            let extract_res = tokio::task::spawn_blocking(move || extract_zip(&zp, &st)).await?;
            let _ = fs::remove_file(&zip_file);
            if let Err(e) = extract_res {
                let _ = fs::remove_dir_all(&stage);
                return Err(e);
            }
            let inner = stage.join("wordpress");
            let move_res = if inner.exists() {
                move_dir_cross_volume(&inner, &target_dir)
            } else {
                move_dir_cross_volume(&stage, &target_dir)
            };
            let _ = fs::remove_dir_all(&stage);
            move_res?;
        }
        "laravel" => {
            if !cfg.active_versions.contains_key("php") || !cfg.active_versions.contains_key("composer") {
                return Err(anyhow!(
                    "Laravel requires PHP and Composer. Install them in Runtimes with 1 click first!"
                ));
            }
            let www_clone = www.clone();
            let name_clone = clean_name.clone();
            let path_env = isolated_path.clone();
            tokio::task::spawn_blocking(move || {
                let mut cmd = Command::new("cmd");
                cmd.current_dir(&www_clone)
                    .args([
                        "/C",
                        "composer",
                        "create-project",
                        "laravel/laravel",
                        &name_clone,
                        "--prefer-dist",
                        "--no-interaction",
                    ])
                    .env("PATH", &path_env);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let out = cmd.output().context("Failed to execute composer")?;
                if !out.status.success() {
                    return Err(anyhow!(
                        "Composer failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
                Ok(())
            })
            .await??;
        }
        "symfony" => {
            if !cfg.active_versions.contains_key("php") || !cfg.active_versions.contains_key("composer") {
                return Err(anyhow!(
                    "Symfony requires PHP and Composer. Install them in Runtimes first!"
                ));
            }
            let www_clone = www.clone();
            let name_clone = clean_name.clone();
            let path_env = isolated_path.clone();
            tokio::task::spawn_blocking(move || {
                let mut cmd = Command::new("cmd");
                cmd.current_dir(&www_clone)
                    .args([
                        "/C",
                        "composer",
                        "create-project",
                        "symfony/skeleton",
                        &name_clone,
                        "--no-interaction",
                    ])
                    .env("PATH", &path_env);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let out = cmd.output().context("Failed to execute composer")?;
                if !out.status.success() {
                    return Err(anyhow!(
                        "Composer failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
                Ok(())
            })
            .await??;
        }
        "vite-react" => {
            let www_clone = www.clone();
            let name_clone = clean_name.clone();
            let path_env = isolated_path.clone();
            tokio::task::spawn_blocking(move || {
                let mut cmd = Command::new("cmd");
                cmd.current_dir(&www_clone)
                    .args([
                        "/C",
                        "npm",
                        "create",
                        "vite@latest",
                        &name_clone,
                        "--",
                        "--template",
                        "react-ts",
                    ])
                    .env("PATH", &path_env);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let out = cmd.output().context("Failed to execute npm create vite")?;
                if !out.status.success() {
                    return Err(anyhow!(
                        "Vite scaffolding failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
                Ok(())
            })
            .await??;
        }
        "nextjs" => {
            let www_clone = www.clone();
            let name_clone = clean_name.clone();
            let path_env = isolated_path.clone();
            tokio::task::spawn_blocking(move || {
                let mut cmd = Command::new("cmd");
                cmd.current_dir(&www_clone)
                    .args([
                        "/C",
                        "npx",
                        "--yes",
                        "create-next-app@latest",
                        &name_clone,
                        "--ts",
                        "--tailwind",
                        "--eslint",
                        "--app",
                        "--use-npm",
                        "--yes",
                    ])
                    .env("PATH", &path_env);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                let out = cmd.output().context("Failed to execute create-next-app")?;
                if !out.status.success() {
                    return Err(anyhow!(
                        "Next.js scaffolding failed: {}",
                        String::from_utf8_lossy(&out.stderr)
                    ));
                }
                Ok(())
            })
            .await??;
        }
        _ => return Err(anyhow!("Unknown template: {}", template)),
    }

    // Auto-regenerate vhosts right away
    let _ = crate::vhosts::regenerate_vhosts(cfg);
    append_devdock_log(
        "INFO",
        &format!("Created {} project '{}'", template, clean_name),
    );
    Ok(format!(
        "Project '{}' created! Domain: {}.{}",
        clean_name,
        clean_name.to_lowercase(),
        cfg.domain_suffix.trim_start_matches('.')
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_ps_single_quoted_neutralizes_injection() {
        let evil = "3.13'; Start-Process calc; '\n";
        let escaped = escape_ps_single_quoted(evil);
        assert_eq!(escaped, "3.13''; Start-Process calc; ''");
        assert!(!escaped.contains('\n'));
    }

    #[test]
    fn test_open_http_url_blocks_dangerous_schemes() {
        assert!(open_http_url("file:///C:/Windows/System32/calc.exe").is_err());
        assert!(open_http_url("javascript:alert(1)").is_err());
        assert!(open_http_url("cmd.exe /c whoami").is_err());
        assert!(open_http_url("https://myapp.test/foo bar").is_err());
    }

    #[test]
    fn test_open_in_vscode_rejects_invalid_and_missing_paths() {
        assert!(open_in_vscode("").is_err());
        assert!(open_in_vscode("C:\\nonexistent_devdock_path_12345 & calc").is_err());
        assert!(open_in_vscode("foo\0bar").is_err());
    }

    #[test]
    fn test_validate_open_target_blocks_executables_and_uri_schemes() {
        assert!(validate_open_target("https://github.com/yodh222/devdock").is_ok());
        assert!(validate_open_target("http://127.0.0.1:8025").is_ok());
        assert!(validate_open_target(&std::env::temp_dir().to_string_lossy()).is_ok());

        // Block dangerous URI schemes
        assert!(validate_open_target("javascript:alert(1)").is_err());
        assert!(validate_open_target("ms-msdt:/id PCWDiagnostic").is_err());
        assert!(validate_open_target("file:///C:/Windows/System32/calc.exe").is_err());

        // Block real executable files while allowing safe config files
        let tmp_dir = std::env::temp_dir();
        let fake_bat = tmp_dir.join(format!("devdock-test-{}.bat", std::process::id()));
        let fake_ini = tmp_dir.join(format!("devdock-test-{}.ini", std::process::id()));
        fs::write(&fake_bat, "@echo pwn").unwrap();
        fs::write(&fake_ini, "memory_limit = 512M").unwrap();

        assert!(validate_open_target(&fake_bat.to_string_lossy()).is_err());
        assert!(validate_open_target(&fake_ini.to_string_lossy()).is_ok());

        let _ = fs::remove_file(&fake_bat);
        let _ = fs::remove_file(&fake_ini);
    }
}
