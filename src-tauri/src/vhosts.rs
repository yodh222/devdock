use crate::config::{AppConfig, LinkedSite, append_devdock_log, certs_dir, etc_dir};
use anyhow::{anyhow, Context, Result};
use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyIdMethod, KeyPair, KeyUsagePurpose, SanType,
};
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use time::{Duration, OffsetDateTime};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

const HOSTS_PATH: &str = r"C:\Windows\System32\drivers\etc\hosts";
const HOSTS_MARKER_START: &str = "# >>> DevDock Managed Hosts (Do Not Edit Manually)";
const HOSTS_MARKER_END: &str = "# <<< DevDock Managed Hosts";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteInfo {
    pub name: String,
    pub domain: String,
    pub url: String,
    pub path: String,
    pub doc_root: String,
    pub framework: String,
    pub ssl_enabled: bool,
    pub cert_ready: bool,
    pub hosts_synced: bool,
    pub is_linked: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SslStatus {
    pub ca_exists: bool,
    pub ca_trusted: bool,
    pub ca_path: String,
}

pub fn detect_framework(project_dir: &Path) -> (String, PathBuf) {
    if project_dir.join("artisan").exists() && project_dir.join("public").is_dir() {
        return ("Laravel".to_string(), project_dir.join("public"));
    }
    if project_dir.join("symfony.lock").exists() && project_dir.join("public").is_dir() {
        return ("Symfony".to_string(), project_dir.join("public"));
    }
    if project_dir.join("wp-config.php").exists() || project_dir.join("wp-includes").is_dir() {
        return ("WordPress".to_string(), project_dir.to_path_buf());
    }
    if project_dir.join("manage.py").exists() {
        return ("Django".to_string(), project_dir.to_path_buf());
    }
    if project_dir.join("pyproject.toml").exists() || project_dir.join("requirements.txt").exists() {
        return ("Python".to_string(), project_dir.to_path_buf());
    }
    let pkg_json = project_dir.join("package.json");
    if pkg_json.exists() {
        if let Ok(raw) = fs::read_to_string(&pkg_json) {
            if raw.contains("\"next\"") {
                return ("Next.js".to_string(), project_dir.to_path_buf());
            }
            if raw.contains("\"vite\"") {
                let dist = project_dir.join("dist");
                let root = if dist.is_dir() {
                    dist
                } else {
                    project_dir.to_path_buf()
                };
                return ("Vite".to_string(), root);
            }
        }
        return ("Node.js".to_string(), project_dir.to_path_buf());
    }
    if project_dir.join("index.php").exists() {
        return ("PHP".to_string(), project_dir.to_path_buf());
    }
    if project_dir.join("public").join("index.php").exists() {
        return ("PHP".to_string(), project_dir.join("public"));
    }
    if project_dir.join("public").join("index.html").exists() {
        return ("Static".to_string(), project_dir.join("public"));
    }
    ("Static".to_string(), project_dir.to_path_buf())
}

fn slugify_domain_part(folder_name: &str) -> String {
    let slug: String = folder_name
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    slug.trim_matches('-').to_string()
}

fn build_site_info(
    cfg: &AppConfig,
    hosts_content: &str,
    name: String,
    domain: String,
    path: PathBuf,
    custom_doc_root: Option<&str>,
    ssl_enabled: bool,
    is_linked: bool,
) -> SiteInfo {
    let (framework, auto_doc_root) = detect_framework(&path);
    let doc_root = custom_doc_root
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            let p = PathBuf::from(s);
            if p.is_absolute() {
                p
            } else {
                path.join(p)
            }
        })
        .unwrap_or(auto_doc_root);

    let cert_file = certs_dir().join(format!("{}.crt", domain));
    let key_file = certs_dir().join(format!("{}.key", domain));
    let cert_ready = cert_file.exists() && key_file.exists();
    let hosts_synced = hosts_content.lines().any(|l| {
        let trimmed = l.trim();
        !trimmed.starts_with('#')
            && trimmed
                .split_whitespace()
                .any(|tok| tok.eq_ignore_ascii_case(&domain))
    });

    let scheme = if ssl_enabled && cert_ready {
        "https"
    } else {
        "http"
    };
    let port_part = if scheme == "https" && cfg.ports.https != 443 {
        format!(":{}", cfg.ports.https)
    } else if scheme == "http" && cfg.ports.http != 80 {
        format!(":{}", cfg.ports.http)
    } else {
        String::new()
    };

    SiteInfo {
        name,
        domain: domain.clone(),
        url: format!("{}://{}{}", scheme, domain, port_part),
        path: path.to_string_lossy().to_string(),
        doc_root: doc_root.to_string_lossy().to_string(),
        framework,
        ssl_enabled,
        cert_ready,
        hosts_synced,
        is_linked,
    }
}

pub fn discover_sites(cfg: &AppConfig) -> Vec<SiteInfo> {
    let hosts_content = fs::read_to_string(HOSTS_PATH).unwrap_or_default();
    let suffix = cfg.domain_suffix.trim_start_matches('.');
    let mut sites: Vec<SiteInfo> = Vec::new();
    let mut seen_domains: HashSet<String> = HashSet::new();

    // 1. User-linked external projects (any folder on any drive with custom domain!)
    for linked in &cfg.linked_sites {
        let path = PathBuf::from(&linked.path);
        if !path.exists() {
            continue;
        }
        let domain_lower = linked.domain.to_lowercase();
        if seen_domains.insert(domain_lower) {
            sites.push(build_site_info(
                cfg,
                &hosts_content,
                linked.name.clone(),
                linked.domain.clone(),
                path,
                linked.doc_root.as_deref(),
                linked.ssl_enabled,
                true,
            ));
        }
    }

    // 2. Auto-discovered folders inside projects_dir (www/)
    let www = PathBuf::from(&cfg.projects_dir);
    if www.exists() {
        if let Ok(entries) = fs::read_dir(&www) {
            for entry in entries.flatten() {
                if !entry.path().is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let slug = slugify_domain_part(&name);
                let domain = format!("{}.{}", if slug.is_empty() { &name } else { &slug }, suffix);
                if !seen_domains.insert(domain.to_lowercase()) {
                    continue;
                }
                let ssl_enabled = cfg.auto_ssl && !cfg.ssl_disabled_sites.contains(&name);
                let custom_dr = cfg.custom_doc_roots.get(&name).map(|s| s.as_str());
                sites.push(build_site_info(
                    cfg,
                    &hosts_content,
                    name,
                    domain,
                    entry.path(),
                    custom_dr,
                    ssl_enabled,
                    false,
                ));
            }
        }
    }

    sites.sort_by(|a, b| {
        b.is_linked
            .cmp(&a.is_linked)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    sites
}

pub fn normalize_custom_domain(raw: &str, default_suffix: &str) -> String {
    let cleaned = raw
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_lowercase();
    if cleaned.contains('.') {
        cleaned
    } else {
        let slug = slugify_domain_part(&cleaned);
        let suf = default_suffix.trim_start_matches('.');
        format!("{}.{}", if slug.is_empty() { "app" } else { &slug }, suf)
    }
}

pub fn link_existing_project(
    cfg: &mut AppConfig,
    path: String,
    custom_domain: String,
    doc_root: Option<String>,
    ssl_enabled: bool,
) -> Result<LinkedSite> {
    let dir = PathBuf::from(&path);
    if !dir.exists() || !dir.is_dir() {
        return Err(anyhow!("Folder does not exist: {}", path));
    }
    let name = dir
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "project".to_string());
    let domain = normalize_custom_domain(
        if custom_domain.trim().is_empty() {
            &name
        } else {
            &custom_domain
        },
        &cfg.domain_suffix,
    );

    // Replace existing link with same domain or path
    cfg.linked_sites.retain(|s| {
        !s.domain.eq_ignore_ascii_case(&domain) && !s.path.eq_ignore_ascii_case(&path)
    });

    let linked = LinkedSite {
        name,
        domain: domain.clone(),
        path,
        doc_root: doc_root.filter(|s| !s.trim().is_empty()),
        ssl_enabled,
    };
    cfg.linked_sites.push(linked.clone());
    append_devdock_log("INFO", &format!("Linked external project {} -> {}", linked.path, domain));
    Ok(linked)
}

pub fn unlink_project(cfg: &mut AppConfig, domain: &str) -> Result<()> {
    let before = cfg.linked_sites.len();
    cfg.linked_sites
        .retain(|s| !s.domain.eq_ignore_ascii_case(domain));
    if cfg.linked_sites.len() == before {
        return Err(anyhow!("Linked site '{}' not found.", domain));
    }
    append_devdock_log("INFO", &format!("Unlinked project {}", domain));
    Ok(())
}

fn make_ca_params() -> CertificateParams {
    let mut params = CertificateParams::default();
    let now = OffsetDateTime::now_utc();
    params.not_before = now - Duration::days(1);
    params.not_after = now + Duration::days(3650); // 10 years
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_identifier_method = KeyIdMethod::Sha256;
    params.use_authority_key_identifier_extension = true;

    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, "DevDock Local Development Root CA");
    dn.push(DnType::OrganizationName, "DevDock");
    params.distinguished_name = dn;
    params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    params
}

pub fn ensure_root_ca() -> Result<(PathBuf, PathBuf)> {
    let dir = certs_dir();
    fs::create_dir_all(&dir)?;
    let ca_cert_path = dir.join("devdock-root-ca.crt");
    let ca_key_path = dir.join("devdock-root-ca.key");

    if ca_cert_path.exists() && ca_key_path.exists() {
        return Ok((ca_cert_path, ca_key_path));
    }

    let params = make_ca_params();
    let key_pair = KeyPair::generate()?;
    let cert = params.self_signed(&key_pair)?;

    fs::write(&ca_cert_path, cert.pem())?;
    fs::write(&ca_key_path, key_pair.serialize_pem())?;
    append_devdock_log("INFO", "Generated DevDock Local Root CA certificate (10y)");

    Ok((ca_cert_path, ca_key_path))
}

pub fn ensure_site_cert(domain: &str) -> Result<(PathBuf, PathBuf)> {
    let (ca_cert_path, ca_key_path) = ensure_root_ca()?;
    let dir = certs_dir();
    let cert_path = dir.join(format!("{}.crt", domain));
    let key_path = dir.join(format!("{}.key", domain));

    if cert_path.exists() && key_path.exists() {
        return Ok((cert_path, key_path));
    }

    let ca_key_pem = fs::read_to_string(&ca_key_path)?;
    let ca_cert_pem = fs::read_to_string(&ca_cert_path)?;
    let ca_key = KeyPair::from_pem(&ca_key_pem)?;
    let mut ca_params = CertificateParams::from_ca_cert_pem(&ca_cert_pem)?;
    ca_params.key_identifier_method = KeyIdMethod::Sha256;
    let ca_cert = ca_params.self_signed(&ca_key)?;

    // Chrome/Brave strictly require leaf cert validity <= 398 days! Use 365 days.
    let now = OffsetDateTime::now_utc();
    let mut site_params =
        CertificateParams::new(vec![domain.to_string(), format!("*.{}", domain)])?;
    site_params.not_before = now - Duration::days(1);
    site_params.not_after = now + Duration::days(365);
    site_params.key_identifier_method = KeyIdMethod::Sha256;
    site_params.use_authority_key_identifier_extension = true;

    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, domain);
    dn.push(DnType::OrganizationName, "DevDock Local Site");
    site_params.distinguished_name = dn;
    site_params.subject_alt_names = vec![
        SanType::DnsName(domain.try_into()?),
        SanType::DnsName(format!("*.{}", domain).try_into()?),
    ];
    site_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyEncipherment,
    ];
    site_params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];

    let site_key = KeyPair::generate()?;
    let site_cert = site_params.signed_by(&site_key, &ca_cert, &ca_key)?;

    // Fullchain PEM (leaf + Root CA) so browsers always verify chain cleanly
    let fullchain = format!("{}\n{}", site_cert.pem(), ca_cert_pem);
    fs::write(&cert_path, fullchain)?;
    fs::write(&key_path, site_key.serialize_pem())?;
    append_devdock_log(
        "INFO",
        &format!("Generated 365-day local TLS certificate for {}", domain),
    );

    Ok((cert_path, key_path))
}

pub fn get_ssl_status() -> SslStatus {
    let dir = certs_dir();
    let ca_cert_path = dir.join("devdock-root-ca.crt");
    let ca_exists = ca_cert_path.exists();
    let mut ca_trusted = false;

    if ca_exists {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            let out = Command::new("certutil")
                .args(["-user", "-store", "Root", "DevDock Local Development Root CA"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            if let Ok(o) = out {
                ca_trusted = o.status.success();
            }
        }
    }

    SslStatus {
        ca_exists,
        ca_trusted,
        ca_path: ca_cert_path.to_string_lossy().to_string(),
    }
}

pub fn trust_root_ca() -> Result<String> {
    let (ca_cert_path, _) = ensure_root_ca()?;
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("certutil")
            .args([
                "-user",
                "-addstore",
                "Root",
                &ca_cert_path.to_string_lossy(),
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .context("Failed to run certutil")?;

        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            return Err(anyhow!(
                "Failed to trust Root CA: {} {}",
                stdout.trim(),
                stderr.trim()
            ));
        }
    }
    append_devdock_log("INFO", "Installed DevDock Root CA into Windows User Trusted Root Store");
    Ok("DevDock Root CA is now trusted by Windows & browsers!".to_string())
}

pub fn regenerate_vhosts(cfg: &AppConfig) -> Result<usize> {
    let sites_dir = etc_dir().join("nginx").join("sites-enabled");
    fs::create_dir_all(&sites_dir)?;

    if let Ok(entries) = fs::read_dir(&sites_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("conf") {
                let _ = fs::remove_file(p);
            }
        }
    }

    if !cfg.auto_vhosts && cfg.linked_sites.is_empty() {
        return Ok(0);
    }

    let sites = discover_sites(cfg);
    let mut count = 0;

    for site in &sites {
        let doc_root = site.doc_root.replace('\\', "/");
        let ssl_block = if site.ssl_enabled {
            if let Ok((cert_p, key_p)) = ensure_site_cert(&site.domain) {
                let cert_str = cert_p.to_string_lossy().replace('\\', "/");
                let key_str = key_p.to_string_lossy().replace('\\', "/");
                format!(
                    r#"    listen       {https_port} ssl;
    ssl_certificate      "{cert_str}";
    ssl_certificate_key  "{key_str}";
"#,
                    https_port = cfg.ports.https,
                    cert_str = cert_str,
                    key_str = key_str
                )
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let vhost_conf = format!(
            r#"# Auto-generated by DevDock for {name}
server {{
    listen       {http_port};
{ssl_block}    server_name  {domain} *.{domain};
    root         "{doc_root}";
    index        index.php index.html index.htm;

    charset utf-8;

    location / {{
        try_files $uri $uri/ /index.php?$query_string;
    }}

    location ~ \.php$ {{
        fastcgi_pass   127.0.0.1:{php_port};
        fastcgi_index  index.php;
        fastcgi_param  SCRIPT_FILENAME $document_root$fastcgi_script_name;
        fastcgi_param  QUERY_STRING $query_string;
        fastcgi_param  REQUEST_METHOD $request_method;
        fastcgi_param  CONTENT_TYPE $content_type;
        fastcgi_param  CONTENT_LENGTH $content_length;
        fastcgi_param  SCRIPT_NAME $fastcgi_script_name;
        fastcgi_param  REQUEST_URI $request_uri;
        fastcgi_param  DOCUMENT_URI $document_uri;
        fastcgi_param  DOCUMENT_ROOT $document_root;
        fastcgi_param  SERVER_PROTOCOL $server_protocol;
        fastcgi_param  REMOTE_ADDR $remote_addr;
        fastcgi_param  REMOTE_PORT $remote_port;
        fastcgi_param  SERVER_ADDR $server_addr;
        fastcgi_param  SERVER_PORT $server_port;
        fastcgi_param  SERVER_NAME $server_name;
    }}

    location ~ /\.(?!well-known).* {{
        deny all;
    }}
}}
"#,
            name = site.name,
            http_port = cfg.ports.http,
            ssl_block = ssl_block,
            domain = site.domain,
            doc_root = doc_root,
            php_port = cfg.ports.php_cgi
        );

        let file_path = sites_dir.join(format!("{}.conf", site.domain));
        fs::write(file_path, vhost_conf)?;
        count += 1;
    }

    append_devdock_log("INFO", &format!("Regenerated {} Nginx virtual host configs", count));
    Ok(count)
}

pub fn sync_windows_hosts(cfg: &AppConfig) -> Result<String> {
    let sites = discover_sites(cfg);
    let existing = fs::read_to_string(HOSTS_PATH).unwrap_or_default();

    let mut cleaned_lines: Vec<&str> = Vec::new();
    let mut inside_block = false;
    for line in existing.lines() {
        if line.trim() == HOSTS_MARKER_START {
            inside_block = true;
            continue;
        }
        if line.trim() == HOSTS_MARKER_END {
            inside_block = false;
            continue;
        }
        if !inside_block {
            cleaned_lines.push(line);
        }
    }

    while cleaned_lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        cleaned_lines.pop();
    }

    let mut output = cleaned_lines.join("\r\n");
    if !sites.is_empty() {
        output.push_str("\r\n\r\n");
        output.push_str(HOSTS_MARKER_START);
        output.push_str("\r\n");
        for site in &sites {
            output.push_str(&format!("127.0.0.1       {}\r\n", site.domain));
        }
        output.push_str(HOSTS_MARKER_END);
        output.push_str("\r\n");
    }

    if fs::write(HOSTS_PATH, &output).is_ok() {
        append_devdock_log("INFO", &format!("Synced {} domains to Windows hosts file", sites.len()));
        return Ok(format!("Synced {} local domains to hosts file.", sites.len()));
    }

    let staging = crate::config::tmp_dir().join("devdock-hosts.tmp");
    fs::create_dir_all(crate::config::tmp_dir())?;
    fs::write(&staging, &output)?;

    let ps_cmd = format!(
        "Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile -Command Copy-Item -Force ''{}'' ''{}'''",
        staging.to_string_lossy().replace('\'', "''"),
        HOSTS_PATH
    );

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let status = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .context("Failed to request Administrator permission for hosts file")?;

        if !status.success() {
            return Err(anyhow!("Administrator elevation was cancelled or failed."));
        }
    }

    let _ = fs::remove_file(&staging);
    append_devdock_log("INFO", &format!("Synced {} domains to Windows hosts file (elevated)", sites.len()));
    Ok(format!("Synced {} local domains to Windows hosts file!", sites.len()))
}
