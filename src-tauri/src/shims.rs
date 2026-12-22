use crate::config::{
    AppConfig, active_tool_root, append_devdock_log, app_data_dir, find_tool_executable,
    is_windows_reserved_name,
};
use anyhow::{anyhow, Result};
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

fn is_safe_shim_command(cmd: &str) -> bool {
    if cmd.is_empty() || cmd.len() > 64 || cmd == "." || cmd == ".." || cmd.contains("..") {
        return false;
    }
    if is_windows_reserved_name(cmd) {
        return false;
    }
    cmd.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

fn escape_cmd_value(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control() && *c != '"')
        .collect::<String>()
        .replace('%', "%%")
}

fn escape_posix_double_quoted(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if c.is_control() {
            continue;
        }
        match c {
            '\\' | '"' | '$' | '`' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShimInfo {
    pub command: String,
    pub tool_id: String,
    pub version: String,
    pub target_path: String,
    pub shim_path: String,
}

pub fn shims_dir() -> PathBuf {
    app_data_dir().join("shims")
}

struct ShimSpec {
    command: String,
    tool_id: String,
    version: String,
    target_exe: PathBuf,
    extra_args_prefix: Option<String>,
    extra_path_dirs: Vec<PathBuf>,
    is_batch_target: bool,
}

fn collect_shim_specs(cfg: &AppConfig) -> Vec<ShimSpec> {
    let mut specs = Vec::new();
    let mut seen_cmds: HashSet<String> = HashSet::new();

    let mut push_spec = |spec: ShimSpec| {
        if !is_safe_shim_command(&spec.command) {
            return;
        }
        let key = spec.command.to_lowercase();
        if seen_cmds.insert(key) {
            specs.push(spec);
        }
    };

    // 1. Python (python, python3, py, pip, pip3 + Scripts/*.exe)
    if let (Some(ver), Some(root)) = (
        cfg.active_versions.get("python"),
        active_tool_root(cfg, "python"),
    ) {
        let scripts_dir = root.join("Scripts");
        let extra_dirs = vec![root.clone(), scripts_dir.clone()];

        if let Some(py_exe) = find_tool_executable(cfg, "python", &["python.exe"]) {
            for alias in ["python", "python3", "py"] {
                push_spec(ShimSpec {
                    command: alias.to_string(),
                    tool_id: "python".to_string(),
                    version: ver.clone(),
                    target_exe: py_exe.clone(),
                    extra_args_prefix: None,
                    extra_path_dirs: extra_dirs.clone(),
                    is_batch_target: false,
                });
            }
            // pip & pip3 run via `python.exe -m pip` so relocatable paths never break!
            for pip_alias in ["pip", "pip3"] {
                push_spec(ShimSpec {
                    command: pip_alias.to_string(),
                    tool_id: "python".to_string(),
                    version: ver.clone(),
                    target_exe: py_exe.clone(),
                    extra_args_prefix: Some("-m pip".to_string()),
                    extra_path_dirs: extra_dirs.clone(),
                    is_batch_target: false,
                });
            }
        }

        // Auto-shim user-installed Python CLI scripts in Scripts/ (e.g., pytest, flask, uvicorn, ruff)
        if scripts_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&scripts_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("exe")).unwrap_or(false) {
                        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                            let lower = stem.to_lowercase();
                            if lower.starts_with("pip") {
                                continue;
                            }
                            push_spec(ShimSpec {
                                command: stem.to_string(),
                                tool_id: "python".to_string(),
                                version: ver.clone(),
                                target_exe: p,
                                extra_args_prefix: None,
                                extra_path_dirs: extra_dirs.clone(),
                                is_batch_target: false,
                            });
                        }
                    }
                }
            }
        }
    }

    // 2. PHP
    if let (Some(ver), Some(root)) = (cfg.active_versions.get("php"), active_tool_root(cfg, "php")) {
        let extra = vec![root.clone()];
        for (cmd, exe) in [("php", "php.exe"), ("php-cgi", "php-cgi.exe")] {
            if let Some(target) = find_tool_executable(cfg, "php", &[exe]) {
                push_spec(ShimSpec {
                    command: cmd.to_string(),
                    tool_id: "php".to_string(),
                    version: ver.clone(),
                    target_exe: target,
                    extra_args_prefix: None,
                    extra_path_dirs: extra.clone(),
                    is_batch_target: false,
                });
            }
        }
    }

    // 3. Composer (dynamically calls active PHP + composer.phar)
    if let (Some(ver), Some(root)) = (
        cfg.active_versions.get("composer"),
        active_tool_root(cfg, "composer"),
    ) {
        let phar = root.join("composer.phar");
        if phar.exists() {
            if let Some(php_exe) = find_tool_executable(cfg, "php", &["php.exe"]) {
                let mut extra = vec![root.clone()];
                if let Some(php_root) = active_tool_root(cfg, "php") {
                    extra.insert(0, php_root);
                }
                push_spec(ShimSpec {
                    command: "composer".to_string(),
                    tool_id: "composer".to_string(),
                    version: ver.clone(),
                    target_exe: php_exe,
                    extra_args_prefix: Some(format!("\"{}\"", phar.to_string_lossy())),
                    extra_path_dirs: extra,
                    is_batch_target: false,
                });
            }
        }
    }

    // 4. Node.js (node, npm, npx, corepack)
    if let (Some(ver), Some(root)) = (
        cfg.active_versions.get("node"),
        active_tool_root(cfg, "node"),
    ) {
        let extra = vec![root.clone()];
        if let Some(node_exe) = find_tool_executable(cfg, "node", &["node.exe"]) {
            push_spec(ShimSpec {
                command: "node".to_string(),
                tool_id: "node".to_string(),
                version: ver.clone(),
                target_exe: node_exe,
                extra_args_prefix: None,
                extra_path_dirs: extra.clone(),
                is_batch_target: false,
            });
        }
        for cmd in ["npm", "npx", "corepack"] {
            let bat = root.join(format!("{}.cmd", cmd));
            if bat.exists() {
                push_spec(ShimSpec {
                    command: cmd.to_string(),
                    tool_id: "node".to_string(),
                    version: ver.clone(),
                    target_exe: bat,
                    extra_args_prefix: None,
                    extra_path_dirs: extra.clone(),
                    is_batch_target: true,
                });
            }
        }
    }

    // 5. MariaDB / MySQL CLI
    if let (Some(ver), Some(root)) = (
        cfg.active_versions.get("mariadb"),
        active_tool_root(cfg, "mariadb"),
    ) {
        let bin = root.join("bin");
        let extra = vec![bin.clone(), root.clone()];
        let candidates: &[(&str, &[&str])] = &[
            ("mysql", &["mysql.exe", "mariadb.exe"]),
            ("mariadb", &["mariadb.exe", "mysql.exe"]),
            ("mysqldump", &["mysqldump.exe", "mariadb-dump.exe"]),
            ("mysqladmin", &["mysqladmin.exe", "mariadb-admin.exe"]),
        ];
        for (cmd, exes) in candidates {
            if let Some(target) = find_tool_executable(cfg, "mariadb", exes) {
                push_spec(ShimSpec {
                    command: (*cmd).to_string(),
                    tool_id: "mariadb".to_string(),
                    version: ver.clone(),
                    target_exe: target,
                    extra_args_prefix: None,
                    extra_path_dirs: extra.clone(),
                    is_batch_target: false,
                });
            }
        }
    }

    // 6. Bun, Go, Deno, uv, PostgreSQL, Nginx, Caddy, Apache, Redis, Mailpit, HeidiSQL
    let singles: &[(&str, &str, &[&str])] = &[
        ("bun", "bun", &["bun.exe"]),
        ("bunx", "bun", &["bun.exe"]),
        ("go", "go", &["go.exe"]),
        ("gofmt", "go", &["gofmt.exe"]),
        ("deno", "deno", &["deno.exe"]),
        ("uv", "uv", &["uv.exe"]),
        ("uvx", "uv", &["uvx.exe"]),
        ("psql", "postgres", &["psql.exe"]),
        ("pg_dump", "postgres", &["pg_dump.exe"]),
        ("nginx", "nginx", &["nginx.exe"]),
        ("caddy", "caddy", &["caddy.exe"]),
        ("httpd", "apache", &["httpd.exe"]),
        ("redis-server", "redis", &["redis-server.exe"]),
        ("redis-cli", "redis", &["redis-cli.exe"]),
        ("mailpit", "mailpit", &["mailpit.exe"]),
        ("heidisql", "heidisql", &["heidisql.exe"]),
    ];
    for (cmd, tool, exes) in singles {
        if let (Some(ver), Some(root)) = (
            cfg.active_versions.get(*tool),
            active_tool_root(cfg, tool),
        ) {
            if let Some(target) = find_tool_executable(cfg, tool, exes) {
                let mut extra = vec![root.clone()];
                let bin_sub = root.join("bin");
                if bin_sub.is_dir() {
                    extra.insert(0, bin_sub);
                }
                let prefix = if *cmd == "bunx" {
                    Some("x".to_string())
                } else {
                    None
                };
                push_spec(ShimSpec {
                    command: (*cmd).to_string(),
                    tool_id: (*tool).to_string(),
                    version: ver.clone(),
                    target_exe: target,
                    extra_args_prefix: prefix,
                    extra_path_dirs: extra,
                    is_batch_target: false,
                });
            }
        }
    }

    specs
}

fn write_shim_files(dir: &Path, spec: &ShimSpec) -> Result<PathBuf> {
    if !is_safe_shim_command(&spec.command) {
        return Err(anyhow!("Refusing to generate shim for unsafe command '{}'", spec.command));
    }
    let cmd_path = dir.join(format!("{}.cmd", spec.command));
    let sh_path = dir.join(&spec.command);

    let path_prefix: String = spec
        .extra_path_dirs
        .iter()
        .filter(|p| p.exists())
        .map(|p| escape_cmd_value(&p.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(";");

    let target_str = escape_cmd_value(&spec.target_exe.to_string_lossy());
    let args_prefix = spec
        .extra_args_prefix
        .as_deref()
        .map(|a| format!(" {}", a.chars().filter(|c| !c.is_control()).collect::<String>().replace('%', "%%")))
        .unwrap_or_default();

    // 1. Windows CMD / PowerShell shim (.cmd)
    // Uses `setlocal` so PATH adjustments don't leak, and forwards exact exit code.
    let invoke_line = if spec.is_batch_target {
        format!("call \"{}\"{} %*", target_str, args_prefix)
    } else {
        format!("\"{}\"{} %*", target_str, args_prefix)
    };

    let cmd_content = format!(
        "@echo off\r\nsetlocal\r\nset \"PATH={};%PATH%\"\r\n{}\r\nexit /b %ERRORLEVEL%\r\n",
        path_prefix, invoke_line
    );
    fs::write(&cmd_path, cmd_content)?;

    // 2. Git Bash / MSYS2 shim (extensionless POSIX shell script)
    // For Windows .cmd targets like npm.cmd / npx.cmd, prefer the sibling POSIX script (npm / npx) if it exists
    let posix_target_path = if spec.is_batch_target {
        let sibling = spec.target_exe.with_extension("");
        if sibling.exists() {
            sibling
        } else {
            spec.target_exe.clone()
        }
    } else {
        spec.target_exe.clone()
    };
    let to_msys = |p: &Path| -> String {
        let s = p.to_string_lossy().replace('\\', "/");
        if s.len() >= 2 && s.as_bytes()[1] == b':' {
            let drive = (s.as_bytes()[0] as char).to_ascii_lowercase();
            format!("/{}{}", drive, &s[2..])
        } else {
            s
        }
    };
    let target_posix = escape_posix_double_quoted(&to_msys(&posix_target_path));
    let posix_path_prefix: String = spec
        .extra_path_dirs
        .iter()
        .filter(|p| p.exists())
        .map(|p| escape_posix_double_quoted(&to_msys(p)))
        .collect::<Vec<_>>()
        .join(":");
    let args_posix = spec
        .extra_args_prefix
        .as_deref()
        .map(|a| format!(" {}", a.replace('\\', "/").chars().filter(|c| !c.is_control()).collect::<String>()))
        .unwrap_or_default();
    let sh_content = format!(
        "#!/bin/sh\nexport PATH=\"{}:$PATH\"\nexec \"{}\"{} \"$@\"\n",
        posix_path_prefix, target_posix, args_posix
    );
    fs::write(&sh_path, sh_content)?;

    Ok(cmd_path)
}

/// Regenerates `%LOCALAPPDATA%\DevDock\shims` cleanly so EVERY open terminal
/// instantly resolves to the newly selected runtime versions.
pub fn regenerate_shims(cfg: &AppConfig) -> Result<Vec<ShimInfo>> {
    let dir = shims_dir();
    fs::create_dir_all(&dir)?;

    // Clear stale shims first
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() {
                let _ = fs::remove_file(p);
            }
        }
    }

    let specs = collect_shim_specs(cfg);
    let mut infos = Vec::new();
    for spec in &specs {
        if let Ok(shim_path) = write_shim_files(&dir, spec) {
            infos.push(ShimInfo {
                command: spec.command.clone(),
                tool_id: spec.tool_id.clone(),
                version: spec.version.clone(),
                target_path: spec.target_exe.to_string_lossy().to_string(),
                shim_path: shim_path.to_string_lossy().to_string(),
            });
        }
    }

    append_devdock_log(
        "INFO",
        &format!(
            "Regenerated {} dynamic CLI shims in {}",
            infos.len(),
            dir.display()
        ),
    );
    Ok(infos)
}

pub fn list_active_shims(cfg: &AppConfig) -> Vec<ShimInfo> {
    let dir = shims_dir();
    collect_shim_specs(cfg)
        .into_iter()
        .map(|spec| ShimInfo {
            shim_path: dir
                .join(format!("{}.cmd", spec.command))
                .to_string_lossy()
                .to_string(),
            command: spec.command,
            tool_id: spec.tool_id,
            version: spec.version,
            target_path: spec.target_exe.to_string_lossy().to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_safe_shim_command() {
        assert!(is_safe_shim_command("python3"));
        assert!(is_safe_shim_command("redis-cli"));
        assert!(is_safe_shim_command("php_cs"));
        assert!(!is_safe_shim_command("../evil"));
        assert!(!is_safe_shim_command("foo&calc"));
        assert!(!is_safe_shim_command("CON"));
        assert!(!is_safe_shim_command(""));
    }

    #[test]
    fn test_shim_escaping_blocks_shell_and_batch_injection() {
        assert_eq!(escape_cmd_value(r#"C:\Users\%TEMP%\"bad"#), r"C:\Users\%%TEMP%%\bad");
        assert_eq!(
            escape_posix_double_quoted("/c/Users/$(whoami)/`id`/\"x\"\n"),
            r#"/c/Users/\$(whoami)/\`id\`/\"x\""#
        );
    }
}
