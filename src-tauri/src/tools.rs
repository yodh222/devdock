use crate::config::{AppConfig, append_devdock_log, build_isolated_path, tmp_dir};
use crate::downloader::extract_zip;
use anyhow::{anyhow, Context, Result};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Launches Windows Terminal (or PowerShell fallback) with DevDock's isolated PATH pre-injected.
pub fn open_dev_terminal(cfg: &AppConfig, working_dir: Option<String>) -> Result<()> {
    let dir = working_dir
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(&cfg.projects_dir));

    let isolated_path = build_isolated_path(cfg);
    let py_ver = cfg
        .active_versions
        .get("python")
        .cloned()
        .unwrap_or_else(|| "—".to_string());
    let php_ver = cfg
        .active_versions
        .get("php")
        .cloned()
        .unwrap_or_else(|| "—".to_string());
    let node_ver = cfg
        .active_versions
        .get("node")
        .cloned()
        .unwrap_or_else(|| "—".to_string());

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

pub fn open_in_vscode(path: &str) -> Result<()> {
    let mut cmd = Command::new("cmd");
    cmd.args(["/C", "code", path]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn()
        .context("VS Code CLI (`code`) not found in PATH")?;
    Ok(())
}

pub fn open_path_or_url(target: &str) -> Result<()> {
    open::that(target).with_context(|| format!("Failed to open {}", target))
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
                .user_agent("DevDock/1.0")
                .build()?;
            let bytes = client
                .get("https://wordpress.org/latest.zip")
                .send()
                .await?
                .bytes()
                .await?;
            fs::create_dir_all(tmp_dir())?;
            let zip_file = tmp_dir().join(format!("wp-{}.zip", clean_name));
            let mut f = File::create(&zip_file)?;
            f.write_all(&bytes)?;
            drop(f);

            let stage = tmp_dir().join(format!("wp-extract-{}", clean_name));
            if stage.exists() {
                let _ = fs::remove_dir_all(&stage);
            }
            fs::create_dir_all(&stage)?;
            let zp = zip_file.clone();
            let st = stage.clone();
            tokio::task::spawn_blocking(move || extract_zip(&zp, &st)).await??;
            let inner = stage.join("wordpress");
            if inner.exists() {
                fs::rename(&inner, &target_dir)?;
            } else {
                fs::rename(&stage, &target_dir)?;
            }
            let _ = fs::remove_file(&zip_file);
            let _ = fs::remove_dir_all(&stage);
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
