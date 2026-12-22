use crate::config::{AppConfig, append_devdock_log, bin_dir};
use crate::shims::{ShimInfo, list_active_shims, regenerate_shims, shims_dir};
use anyhow::{anyhow, Context, Result};
use serde::Serialize;

#[cfg(target_os = "windows")]
use winreg::{
    RegKey, RegValue,
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, RegType},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVarEntry {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathEntryInfo {
    pub path: String,
    pub exists: bool,
    pub is_devdock_shims: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvOverview {
    pub shims_dir: String,
    pub shims_in_path: bool,
    pub shims_is_first: bool,
    pub shims: Vec<ShimInfo>,
    pub path_entries: Vec<PathEntryInfo>,
    pub user_vars: Vec<EnvVarEntry>,
}

/// Broadcasts WM_SETTINGCHANGE("Environment") to all top-level Windows apps so
/// Explorer and new shells pick up registry environment changes immediately.
#[cfg(target_os = "windows")]
pub fn broadcast_env_change() {
    #[link(name = "user32")]
    extern "system" {
        fn SendMessageTimeoutW(
            hwnd: isize,
            msg: u32,
            wparam: usize,
            lparam: *const u16,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }

    const HWND_BROADCAST: isize = 0xffff;
    const WM_SETTINGCHANGE: u32 = 0x001A;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;

    let env_wide: Vec<u16> = "Environment\0".encode_utf16().collect();
    let mut result: usize = 0;
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            env_wide.as_ptr(),
            SMTO_ABORTIFHUNG,
            1000,
            &mut result,
        );
    }
}

#[cfg(not(target_os = "windows"))]
pub fn broadcast_env_change() {}

#[cfg(target_os = "windows")]
pub fn read_raw_user_path() -> Result<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu
        .open_subkey_with_flags("Environment", KEY_READ)
        .context("Failed to open HKCU\\Environment")?;
    let val: String = env.get_value("Path").unwrap_or_default();
    Ok(val)
}

#[cfg(not(target_os = "windows"))]
pub fn read_raw_user_path() -> Result<String> {
    Ok(std::env::var("PATH").unwrap_or_default())
}

#[cfg(target_os = "windows")]
fn write_raw_user_path(path_value: &str) -> Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (env, _) = hkcu
        .create_subkey_with_flags("Environment", KEY_WRITE)
        .context("Failed to open HKCU\\Environment for writing")?;

    // Preserve REG_EXPAND_SZ so %USERPROFILE% etc. continue expanding properly!
    let mut wide: Vec<u16> = path_value.encode_utf16().collect();
    wide.push(0);
    let bytes: Vec<u8> = wide.iter().flat_map(|w| w.to_le_bytes()).collect();
    let reg_val = RegValue {
        bytes: bytes.into(),
        vtype: RegType::REG_EXPAND_SZ,
    };
    env.set_raw_value("Path", &reg_val)
        .context("Failed to write Path to HKCU\\Environment")?;

    broadcast_env_change();
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn write_raw_user_path(_path_value: &str) -> Result<()> {
    Ok(())
}

pub fn split_path_entries(raw: &str) -> Vec<String> {
    raw.split(';')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn is_shims_in_user_path() -> bool {
    let shims_lower = shims_dir().to_string_lossy().to_lowercase();
    let raw = read_raw_user_path().unwrap_or_default();
    split_path_entries(&raw)
        .iter()
        .any(|p| p.trim_end_matches('\\').to_lowercase() == shims_lower.trim_end_matches('\\'))
}

/// Enables or disables `%LOCALAPPDATA%\DevDock\shims` at position #1 of Windows User PATH.
/// Also strips any legacy version-specific DevDock bin entries to keep PATH spotless.
pub fn set_shims_in_user_path(cfg: &AppConfig, enable: bool) -> Result<String> {
    let shims = shims_dir();
    let shims_str = shims.to_string_lossy().to_string();
    let shims_lower = shims_str.trim_end_matches('\\').to_lowercase();
    let legacy_bin_prefix = bin_dir().to_string_lossy().to_lowercase();

    let raw = read_raw_user_path().unwrap_or_default();
    let mut entries: Vec<String> = split_path_entries(&raw)
        .into_iter()
        .filter(|p| {
            let norm = p.trim_end_matches('\\').to_lowercase();
            norm != shims_lower && !norm.starts_with(&legacy_bin_prefix)
        })
        .collect();

    if enable {
        let _ = regenerate_shims(cfg);
        entries.insert(0, shims_str.clone());
    }

    write_raw_user_path(&entries.join(";"))?;

    let msg = if enable {
        format!(
            "Auto-Shim PATH enabled at position #1 ({}). Switching versions in DevDock now updates every terminal immediately!",
            shims_str
        )
    } else {
        "Removed DevDock shims from Windows User PATH.".to_string()
    };
    append_devdock_log("INFO", &msg);
    Ok(msg)
}

pub fn get_env_overview(cfg: &AppConfig) -> EnvOverview {
    let shims_path = shims_dir();
    let shims_str = shims_path.to_string_lossy().to_string();
    let shims_lower = shims_str.trim_end_matches('\\').to_lowercase();

    let raw_path = read_raw_user_path().unwrap_or_default();
    let raw_entries = split_path_entries(&raw_path);

    let mut shims_in_path = false;
    let mut shims_is_first = false;

    let path_entries: Vec<PathEntryInfo> = raw_entries
        .iter()
        .enumerate()
        .map(|(idx, p)| {
            let is_shims = p.trim_end_matches('\\').to_lowercase() == shims_lower;
            if is_shims {
                shims_in_path = true;
                if idx == 0 {
                    shims_is_first = true;
                }
            }
            let exists = std::path::Path::new(p).exists() || p.contains('%');
            PathEntryInfo {
                path: p.clone(),
                exists,
                is_devdock_shims: is_shims,
            }
        })
        .collect();

    let user_vars = list_user_env_vars().unwrap_or_default();
    let shims = list_active_shims(cfg);

    EnvOverview {
        shims_dir: shims_str,
        shims_in_path,
        shims_is_first,
        shims,
        path_entries,
        user_vars,
    }
}

#[cfg(target_os = "windows")]
pub fn list_user_env_vars() -> Result<Vec<EnvVarEntry>> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu
        .open_subkey_with_flags("Environment", KEY_READ)
        .context("Failed to read HKCU\\Environment")?;

    let mut vars = Vec::new();
    for item in env.enum_values().flatten() {
        let (name, _val) = item;
        if name.eq_ignore_ascii_case("Path") {
            continue;
        }
        if let Ok(str_val) = env.get_value::<String, _>(&name) {
            vars.push(EnvVarEntry {
                name,
                value: str_val,
            });
        }
    }
    vars.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(vars)
}

#[cfg(not(target_os = "windows"))]
pub fn list_user_env_vars() -> Result<Vec<EnvVarEntry>> {
    Ok(Vec::new())
}

pub fn validate_env_var_name(name: &str) -> Result<String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err(anyhow!("Variable name cannot be empty."));
    }
    if clean.len() > 255 {
        return Err(anyhow!("Variable name is too long (max 255 characters)."));
    }
    if clean.eq_ignore_ascii_case("Path") {
        return Err(anyhow!("Use the PATH list manager to edit Path."));
    }
    if clean
        .chars()
        .any(|c| c == '=' || c == '\0' || c.is_control())
    {
        return Err(anyhow!(
            "Variable name contains forbidden characters ('=', NUL, or control chars)."
        ));
    }
    Ok(clean.to_string())
}

pub fn validate_env_var_value(value: &str) -> Result<()> {
    if value.contains('\0') {
        return Err(anyhow!("Variable value cannot contain NUL bytes."));
    }
    Ok(())
}

pub fn validate_path_entry(entry: &str) -> Result<String> {
    let trimmed = entry.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("PATH entry cannot be empty."));
    }
    if trimmed
        .chars()
        .any(|c| c == ';' || c == '\0' || c.is_control())
    {
        return Err(anyhow!(
            "PATH entry '{}' contains forbidden characters (';', NUL, or newlines).",
            trimmed
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(target_os = "windows")]
pub fn set_user_env_var(name: &str, value: &str) -> Result<()> {
    let clean_name = validate_env_var_name(name)?;
    validate_env_var_value(value)?;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (env, _) = hkcu
        .create_subkey_with_flags("Environment", KEY_WRITE)
        .context("Failed to open HKCU\\Environment")?;

    if value.contains('%') {
        let mut wide: Vec<u16> = value.encode_utf16().collect();
        wide.push(0);
        let bytes: Vec<u8> = wide.iter().flat_map(|w| w.to_le_bytes()).collect();
        env.set_raw_value(
            &clean_name,
            &RegValue {
                bytes: bytes.into(),
                vtype: RegType::REG_EXPAND_SZ,
            },
        )?;
    } else {
        env.set_value(&clean_name, &value)?;
    }

    broadcast_env_change();
    append_devdock_log("INFO", &format!("Set Windows User env var {}", clean_name));
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_user_env_var(name: &str, value: &str) -> Result<()> {
    let _ = validate_env_var_name(name)?;
    validate_env_var_value(value)?;
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn delete_user_env_var(name: &str) -> Result<()> {
    let clean_name = validate_env_var_name(name)?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu
        .open_subkey_with_flags("Environment", KEY_WRITE)
        .context("Failed to open HKCU\\Environment")?;
    env.delete_value(&clean_name)
        .with_context(|| format!("Failed to delete {}", clean_name))?;
    broadcast_env_change();
    append_devdock_log("INFO", &format!("Deleted Windows User env var {}", clean_name));
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn delete_user_env_var(name: &str) -> Result<()> {
    let _ = validate_env_var_name(name)?;
    Ok(())
}

pub fn update_user_path_entries(entries: Vec<String>) -> Result<()> {
    let mut deduped = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for entry in entries {
        if entry.trim().is_empty() {
            continue;
        }
        let validated = validate_path_entry(&entry)?;
        let key = validated.trim_end_matches('\\').to_lowercase();
        if seen.insert(key) {
            deduped.push(validated);
        }
    }
    write_raw_user_path(&deduped.join(";"))?;
    append_devdock_log(
        "INFO",
        &format!("Updated Windows User PATH ({} entries)", deduped.len()),
    );
    Ok(())
}

#[cfg(target_os = "windows")]
const RUN_KEY_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const RUN_VALUE_NAME: &str = "DevDock";

/// Checks whether DevDock is registered to launch automatically when Windows starts.
#[cfg(target_os = "windows")]
pub fn get_windows_startup_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(run_key) = hkcu.open_subkey_with_flags(RUN_KEY_PATH, KEY_READ) else {
        return false;
    };
    run_key
        .get_value::<String, _>(RUN_VALUE_NAME)
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
pub fn get_windows_startup_enabled() -> bool {
    false
}

/// Registers or removes DevDock from Windows User Startup (`HKCU\...\Run`, no UAC required).
#[cfg(target_os = "windows")]
pub fn set_windows_startup_enabled(enable: bool) -> Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (run_key, _) = hkcu
        .create_subkey_with_flags(RUN_KEY_PATH, KEY_WRITE)
        .context("Failed to open Windows Startup registry key")?;

    if enable {
        let exe = std::env::current_exe()
            .context("Failed to locate current DevDock executable path")?;
        let cmd = format!("\"{}\"", exe.to_string_lossy());
        run_key
            .set_value(RUN_VALUE_NAME, &cmd)
            .context("Failed to register DevDock in Windows Startup")?;
        append_devdock_log("INFO", &format!("Enabled Windows Startup: {}", cmd));
    } else {
        let _ = run_key.delete_value(RUN_VALUE_NAME);
        append_devdock_log("INFO", "Disabled Windows Startup for DevDock");
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_windows_startup_enabled(_enable: bool) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_env_var_validation_blocks_corruption() {
        assert!(validate_env_var_name("JAVA_HOME").is_ok());
        assert!(validate_env_var_name("").is_err());
        assert!(validate_env_var_name("PATH").is_err());
        assert!(validate_env_var_name("FOO=BAR").is_err());
        assert!(validate_env_var_name("FOO\0BAR").is_err());
        assert!(validate_env_var_name("FOO\nBAR").is_err());

        assert!(validate_env_var_value("C:\\jdk-21").is_ok());
        assert!(validate_env_var_value("bad\0truncated").is_err());
    }

    #[test]
    fn test_path_entry_validation_blocks_nul_and_semicolon() {
        assert!(validate_path_entry(r"C:\Program Files\Git\cmd").is_ok());
        assert!(validate_path_entry(r"C:\foo;C:\bar").is_err());
        assert!(validate_path_entry("C:\\foo\0bar").is_err());
        assert!(validate_path_entry("C:\\foo\r\nbar").is_err());
    }
}
