use crate::config::{AppConfig, compare_versions_desc, list_installed_versions, validate_safe_segment};
use crate::downloader::validate_download_url;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeRelease {
    pub version: String,
    pub label: String,
    pub download_url: String,
    pub file_type: String, // "zip" | "tar.gz" | "phar" | "php"
    pub recommended: bool,
    pub size_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogTool {
    pub id: String,
    pub name: String,
    pub category: String, // "web" | "language" | "database" | "dbms" | "cache" | "tools"
    pub description: String,
    pub is_service: bool,
    pub homepage: String,
    pub releases: Vec<RuntimeRelease>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeToolView {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub is_service: bool,
    pub homepage: String,
    pub installed_versions: Vec<String>,
    pub active_version: Option<String>,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub releases: Vec<RuntimeRelease>,
}

pub fn default_catalog() -> Vec<CatalogTool> {
    vec![
        // === WEB SERVERS ===
        CatalogTool {
            id: "nginx".to_string(),
            name: "Nginx".to_string(),
            category: "web".to_string(),
            description: "High-performance HTTP & HTTPS reverse proxy with automatic *.test virtual hosts.".to_string(),
            is_service: true,
            homepage: "https://nginx.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "1.28.0".to_string(),
                    label: "1.28.0 (Stable)".to_string(),
                    download_url: "https://nginx.org/download/nginx-1.28.0.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~2.1 MB".to_string(),
                },
                RuntimeRelease {
                    version: "1.26.3".to_string(),
                    label: "1.26.3 (Legacy)".to_string(),
                    download_url: "https://nginx.org/download/nginx-1.26.3.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~2.0 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "caddy".to_string(),
            name: "Caddy".to_string(),
            category: "web".to_string(),
            description: "Modern extensible HTTP/3 web server & reverse proxy written in Go.".to_string(),
            is_service: false,
            homepage: "https://caddyserver.com".to_string(),
            releases: vec![RuntimeRelease {
                version: "2.11.9".to_string(),
                label: "2.11.9 (Latest)".to_string(),
                download_url: "https://github.com/caddyserver/caddy/releases/download/v2.11.9/caddy_2.11.9_windows_amd64.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~16 MB".to_string(),
            }],
        },
        CatalogTool {
            id: "apache".to_string(),
            name: "Apache HTTP".to_string(),
            category: "web".to_string(),
            description: "Classic Apache HTTP Server (Win64 VS17) with native .htaccess support.".to_string(),
            is_service: true,
            homepage: "https://www.apachelounge.com".to_string(),
            releases: vec![RuntimeRelease {
                version: "2.4.63".to_string(),
                label: "2.4.63 (VS17 Win64)".to_string(),
                download_url: "https://www.apachelounge.com/download/VS17/binaries/httpd-2.4.63-250207-win64-VS17.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~11 MB".to_string(),
            }],
        },
        // === LANGUAGES ===
        CatalogTool {
            id: "php".to_string(),
            name: "PHP".to_string(),
            category: "language".to_string(),
            description: "Official Windows PHP NTS (FastCGI) — auto-synced from windows.php.net (7.4 to 8.6+).".to_string(),
            is_service: true,
            homepage: "https://windows.php.net".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "8.4.5".to_string(),
                    label: "8.4.5 (Stable)".to_string(),
                    download_url: "https://windows.php.net/downloads/releases/archives/php-8.4.5-nts-Win32-vs17-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~32 MB".to_string(),
                },
                RuntimeRelease {
                    version: "8.3.19".to_string(),
                    label: "8.3.19 (LTS)".to_string(),
                    download_url: "https://windows.php.net/downloads/releases/archives/php-8.3.19-nts-Win32-vs16-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~31 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "python".to_string(),
            name: "Python".to_string(),
            category: "language".to_string(),
            description: "Standalone CPython with pip & venv — switch versions live across all open terminals via shims.".to_string(),
            is_service: false,
            homepage: "https://www.python.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "3.13.18".to_string(),
                    label: "3.13.18 (Recommended)".to_string(),
                    download_url: "https://github.com/astral-sh/python-build-standalone/releases/download/20261215/cpython-3.13.18%2B20261215-x86_64-pc-windows-msvc-install_only.tar.gz".to_string(),
                    file_type: "tar.gz".to_string(),
                    recommended: true,
                    size_hint: "~46 MB".to_string(),
                },
                RuntimeRelease {
                    version: "3.12.16".to_string(),
                    label: "3.12.16 (Stable)".to_string(),
                    download_url: "https://github.com/astral-sh/python-build-standalone/releases/download/20261215/cpython-3.12.16%2B20261215-x86_64-pc-windows-msvc-install_only.tar.gz".to_string(),
                    file_type: "tar.gz".to_string(),
                    recommended: false,
                    size_hint: "~45 MB".to_string(),
                },
                RuntimeRelease {
                    version: "3.14.11".to_string(),
                    label: "3.14.11 (Latest)".to_string(),
                    download_url: "https://github.com/astral-sh/python-build-standalone/releases/download/20261215/cpython-3.14.11%2B20261215-x86_64-pc-windows-msvc-install_only.tar.gz".to_string(),
                    file_type: "tar.gz".to_string(),
                    recommended: false,
                    size_hint: "~49 MB".to_string(),
                },
                RuntimeRelease {
                    version: "3.11.18".to_string(),
                    label: "3.11.18 (Legacy)".to_string(),
                    download_url: "https://github.com/astral-sh/python-build-standalone/releases/download/20261215/cpython-3.11.18%2B20261215-x86_64-pc-windows-msvc-install_only.tar.gz".to_string(),
                    file_type: "tar.gz".to_string(),
                    recommended: false,
                    size_hint: "~47 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "node".to_string(),
            name: "Node.js".to_string(),
            category: "language".to_string(),
            description: "JavaScript runtime with npm & npx — auto-synced with latest LTS & Current from nodejs.org.".to_string(),
            is_service: false,
            homepage: "https://nodejs.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "26.15.0".to_string(),
                    label: "26.15.0 (LTS Lithium)".to_string(),
                    download_url: "https://nodejs.org/dist/v26.15.0/node-v26.15.0-win-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~31 MB".to_string(),
                },
                RuntimeRelease {
                    version: "24.24.0".to_string(),
                    label: "24.24.0 (LTS Krypton)".to_string(),
                    download_url: "https://nodejs.org/dist/v24.24.0/node-v24.24.0-win-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~30 MB".to_string(),
                },
                RuntimeRelease {
                    version: "22.14.0".to_string(),
                    label: "22.14.0 (LTS Jod)".to_string(),
                    download_url: "https://nodejs.org/dist/v22.14.0/node-v22.14.0-win-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~29 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "bun".to_string(),
            name: "Bun".to_string(),
            category: "language".to_string(),
            description: "All-in-one ultra-fast JavaScript/TypeScript runtime, bundler, and package manager.".to_string(),
            is_service: false,
            homepage: "https://bun.sh".to_string(),
            releases: vec![RuntimeRelease {
                version: "1.4.5".to_string(),
                label: "1.4.5 (Latest)".to_string(),
                download_url: "https://github.com/oven-sh/bun/releases/download/bun-v1.4.5/bun-windows-x64.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~38 MB".to_string(),
            }],
        },
        CatalogTool {
            id: "go".to_string(),
            name: "Go".to_string(),
            category: "language".to_string(),
            description: "Official Go compiler & toolchain — auto-synced from go.dev.".to_string(),
            is_service: false,
            homepage: "https://go.dev".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "1.27.5".to_string(),
                    label: "1.27.5 (Latest)".to_string(),
                    download_url: "https://go.dev/dl/go1.27.5.windows-amd64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~75 MB".to_string(),
                },
                RuntimeRelease {
                    version: "1.26.12".to_string(),
                    label: "1.26.12 (Previous)".to_string(),
                    download_url: "https://go.dev/dl/go1.26.12.windows-amd64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~73 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "deno".to_string(),
            name: "Deno".to_string(),
            category: "language".to_string(),
            description: "Secure-by-default TypeScript & JavaScript runtime built in Rust.".to_string(),
            is_service: false,
            homepage: "https://deno.com".to_string(),
            releases: vec![RuntimeRelease {
                version: "2.9.9".to_string(),
                label: "2.9.9 (Latest)".to_string(),
                download_url: "https://github.com/denoland/deno/releases/download/v2.9.9/deno-x86_64-pc-windows-msvc.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~44 MB".to_string(),
            }],
        },
        // === DATABASES & CACHE ===
        CatalogTool {
            id: "mariadb".to_string(),
            name: "MariaDB".to_string(),
            category: "database".to_string(),
            description: "Drop-in MySQL-compatible relational database with persistent volume across upgrades.".to_string(),
            is_service: true,
            homepage: "https://mariadb.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "11.4.5".to_string(),
                    label: "11.4.5 (LTS)".to_string(),
                    download_url: "https://archive.mariadb.org/mariadb-11.4.5/winx64-packages/mariadb-11.4.5-winx64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~92 MB".to_string(),
                },
                RuntimeRelease {
                    version: "10.11.11".to_string(),
                    label: "10.11.11 (LTS Classic)".to_string(),
                    download_url: "https://archive.mariadb.org/mariadb-10.11.11/winx64-packages/mariadb-10.11.11-winx64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~86 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "postgres".to_string(),
            name: "PostgreSQL".to_string(),
            category: "database".to_string(),
            description: "Portable PostgreSQL server + psql CLI with auto-initialized persistent data volume.".to_string(),
            is_service: true,
            homepage: "https://www.postgresql.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "17.4".to_string(),
                    label: "17.4-1 (Win64 Portable)".to_string(),
                    download_url: "https://get.enterprisedb.com/postgresql/postgresql-17.4-1-windows-x64-binaries.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~245 MB".to_string(),
                },
                RuntimeRelease {
                    version: "16.8".to_string(),
                    label: "16.8-1 (Win64 Portable)".to_string(),
                    download_url: "https://get.enterprisedb.com/postgresql/postgresql-16.8-1-windows-x64-binaries.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~235 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "redis".to_string(),
            name: "Redis".to_string(),
            category: "cache".to_string(),
            description: "In-memory cache & queue broker for Laravel, BullMQ, sessions, and real-time apps.".to_string(),
            is_service: true,
            homepage: "https://redis.io".to_string(),
            releases: vec![RuntimeRelease {
                version: "5.0.14.1".to_string(),
                label: "5.0.14.1 (Windows Native)".to_string(),
                download_url: "https://github.com/tporadowski/redis/releases/download/v5.0.14.1/Redis-x64-5.0.14.1.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~5.4 MB".to_string(),
            }],
        },
        // === DATABASE MANAGERS (DBMS) ===
        CatalogTool {
            id: "adminer".to_string(),
            name: "Adminer".to_string(),
            category: "dbms".to_string(),
            description: "Ultra-lightweight (~400 KB) web DBMS for MariaDB, MySQL, PostgreSQL & SQLite with sleek dark theme.".to_string(),
            is_service: false,
            homepage: "https://www.adminer.org".to_string(),
            releases: vec![RuntimeRelease {
                version: "6.3.2".to_string(),
                label: "6.3.2 (Ultra-Light 1-File)".to_string(),
                download_url: "https://github.com/vrana/adminer/releases/download/v6.3.2/adminer-6.3.2-en.php".to_string(),
                file_type: "php".to_string(),
                recommended: true,
                size_hint: "~0.4 MB".to_string(),
            }],
        },
        CatalogTool {
            id: "phpmyadmin".to_string(),
            name: "phpMyAdmin".to_string(),
            category: "dbms".to_string(),
            description: "Classic full-featured MySQL & MariaDB web manager — pre-configured for 1-click passwordless root login.".to_string(),
            is_service: false,
            homepage: "https://www.phpmyadmin.net".to_string(),
            releases: vec![RuntimeRelease {
                version: "5.2.3".to_string(),
                label: "5.2.3 (Latest Official)".to_string(),
                download_url: "https://files.phpmyadmin.net/phpMyAdmin/5.2.3/phpMyAdmin-5.2.3-all-languages.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~15 MB".to_string(),
            }],
        },
        CatalogTool {
            id: "heidisql".to_string(),
            name: "HeidiSQL".to_string(),
            category: "dbms".to_string(),
            description: "Blazing-fast native Windows GUI DBMS for MariaDB, MySQL, PostgreSQL & SQLite (Laragon favorite!).".to_string(),
            is_service: false,
            homepage: "https://www.heidisql.com".to_string(),
            releases: vec![RuntimeRelease {
                version: "12.23".to_string(),
                label: "12.23 (Win64 Portable)".to_string(),
                download_url: "https://github.com/HeidiSQL/HeidiSQL/releases/download/v12.23/HeidiSQL_12.23_64_Portable.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~6.2 MB".to_string(),
            }],
        },
        // === DEV TOOLS ===
        CatalogTool {
            id: "composer".to_string(),
            name: "Composer".to_string(),
            category: "tools".to_string(),
            description: "PHP dependency manager — dynamically wired to whichever PHP version is active.".to_string(),
            is_service: false,
            homepage: "https://getcomposer.org".to_string(),
            releases: vec![RuntimeRelease {
                version: "2.8.6".to_string(),
                label: "2.8.6 (Latest Stable)".to_string(),
                download_url: "https://getcomposer.org/download/2.8.6/composer.phar".to_string(),
                file_type: "phar".to_string(),
                recommended: true,
                size_hint: "~3.0 MB".to_string(),
            }],
        },
        CatalogTool {
            id: "uv".to_string(),
            name: "uv (Astral)".to_string(),
            category: "tools".to_string(),
            description: "100x faster Python package & virtual environment manager built in Rust.".to_string(),
            is_service: false,
            homepage: "https://docs.astral.sh/uv".to_string(),
            releases: vec![RuntimeRelease {
                version: "0.13.17".to_string(),
                label: "0.13.17 (Latest)".to_string(),
                download_url: "https://github.com/astral-sh/uv/releases/download/0.13.17/uv-x86_64-pc-windows-msvc.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~14 MB".to_string(),
            }],
        },
        CatalogTool {
            id: "mailpit".to_string(),
            name: "Mailpit".to_string(),
            category: "tools".to_string(),
            description: "Local SMTP catcher (:1025) & sleek Web Inbox (:8025) for testing app emails effortlessly.".to_string(),
            is_service: true,
            homepage: "https://mailpit.axllent.org".to_string(),
            releases: vec![RuntimeRelease {
                version: "1.24.0".to_string(),
                label: "1.24.0 (Latest)".to_string(),
                download_url: "https://github.com/axllent/mailpit/releases/download/v1.24.0/mailpit-windows-amd64.zip".to_string(),
                file_type: "zip".to_string(),
                recommended: true,
                size_hint: "~8.5 MB".to_string(),
            }],
        },
    ]
}

pub fn build_runtime_views(catalog: &[CatalogTool], cfg: &AppConfig) -> Vec<RuntimeToolView> {
    catalog
        .iter()
        .map(|tool| {
            let installed = list_installed_versions(&tool.id);
            let active = cfg.active_versions.get(&tool.id).cloned();
            let latest = tool.releases.first().map(|r| r.version.clone());
            let update_available = match (&active, &latest) {
                (Some(act), Some(lat)) => {
                    compare_versions_desc(lat, act) == std::cmp::Ordering::Less
                }
                _ => false,
            };

            RuntimeToolView {
                id: tool.id.clone(),
                name: tool.name.clone(),
                category: tool.category.clone(),
                description: tool.description.clone(),
                is_service: tool.is_service,
                homepage: tool.homepage.clone(),
                installed_versions: installed,
                active_version: active,
                latest_version: latest,
                update_available,
                releases: tool.releases.clone(),
            }
        })
        .collect()
}

fn merge_releases(tool: &mut CatalogTool, incoming: Vec<RuntimeRelease>, updated: &mut Vec<String>) {
    for rel in incoming {
        if validate_safe_segment("version", &rel.version).is_err()
            || validate_download_url(&rel.download_url).is_err()
        {
            continue;
        }
        if !tool.releases.iter().any(|r| r.version == rel.version) {
            updated.push(format!("{} {}", tool.name, rel.version));
            tool.releases.push(rel);
        }
    }
    tool.releases
        .sort_by(|a, b| compare_versions_desc(&a.version, &b.version));
}

async fn fetch_github_single(
    client: &reqwest::Client,
    repo: &str,
    asset_matcher: fn(&str) -> bool,
    file_type: &str,
    size_fallback: &str,
    strip_prefix: &str,
) -> Vec<RuntimeRelease> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let Ok(resp) = client.get(&url).send().await else {
        return Vec::new();
    };
    let Ok(val) = resp.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    let Some(tag) = val["tag_name"].as_str() else {
        return Vec::new();
    };
    let ver = tag
        .trim_start_matches(strip_prefix)
        .trim_start_matches('v')
        .to_string();
    let Some(assets) = val["assets"].as_array() else {
        return Vec::new();
    };
    for asset in assets {
        let Some(name) = asset["name"].as_str() else {
            continue;
        };
        if asset_matcher(name) {
            if let Some(dl) = asset["browser_download_url"].as_str() {
                let sz = asset["size"].as_u64().unwrap_or(0);
                let size_hint = if sz > 0 {
                    format!("~{:.1} MB", sz as f64 / 1_048_576.0)
                } else {
                    size_fallback.to_string()
                };
                return vec![RuntimeRelease {
                    version: ver.clone(),
                    label: format!("{} (Latest)", ver),
                    download_url: dl.to_string(),
                    file_type: file_type.to_string(),
                    recommended: true,
                    size_hint,
                }];
            }
        }
    }
    Vec::new()
}

/// Concurrently queries official upstream feeds for ALL major runtimes and merges them into the catalog.
pub async fn refresh_catalog_from_upstream(catalog: &mut [CatalogTool]) -> Vec<String> {
    let mut updated_tools = Vec::new();
    let client = match reqwest::Client::builder()
        .user_agent("DevDock/1.5.0 (+https://github.com/yodh222/devdock)")
        .timeout(Duration::from_secs(10))
        .build()
    {
        Ok(c) => c,
        Err(_) => return updated_tools,
    };

    let (
        node_rels,
        php_rels,
        py_rels,
        go_rels,
        composer_rels,
        pma_rels,
        mailpit_rels,
        bun_rels,
        deno_rels,
        caddy_rels,
        uv_rels,
        adminer_rels,
        heidi_rels,
    ) = tokio::join!(
        // 1. Node.js (top 4 stable/LTS major lines, skipping alpha/rc)
        async {
            let mut out = Vec::new();
            if let Ok(resp) = client.get("https://nodejs.org/dist/index.json").send().await {
                if let Ok(entries) = resp.json::<Vec<serde_json::Value>>().await {
                    let mut seen_majors = HashSet::new();
                    for e in entries {
                        let Some(ver_raw) = e["version"].as_str() else { continue };
                        let ver = ver_raw.trim_start_matches('v');
                        if ver.contains('-') { continue; } // skip alpha/rc/nightly
                        let maj = ver.split('.').next().unwrap_or("").to_string();
                        if !seen_majors.insert(maj) { continue; }
                        let lts = e["lts"].as_str();
                        let label = match lts {
                            Some(name) => format!("{} (LTS {})", ver, name),
                            None => format!("{} (Current)", ver),
                        };
                        out.push(RuntimeRelease {
                            version: ver.to_string(),
                            label,
                            download_url: format!("https://nodejs.org/dist/v{}/node-v{}-win-x64.zip", ver, ver),
                            file_type: "zip".to_string(),
                            recommended: lts.is_some() && out.is_empty(),
                            size_hint: "~31 MB".to_string(),
                        });
                        if out.len() >= 5 { break; }
                    }
                }
            }
            out
        },
        // 2. PHP Windows official releases.json (ALL active PHP 7.4 - 8.6+)
        async {
            let mut out = Vec::new();
            if let Ok(resp) = client.get("https://windows.php.net/downloads/releases/releases.json").send().await {
                if let Ok(val) = resp.json::<serde_json::Value>().await {
                    if let Some(obj) = val.as_object() {
                        for (_minor, info) in obj {
                            let Some(ver) = info["version"].as_str() else { continue };
                            let key = ["nts-vs17-x64", "nts-vs16-x64", "nts-vc15-x64"]
                                .iter()
                                .find(|k| info.get(**k).is_some());
                            if let Some(k) = key {
                                if let Some(zip_path) = info[*k]["zip"]["path"].as_str() {
                                    out.push(RuntimeRelease {
                                        version: ver.to_string(),
                                        label: format!("{} (Official NTS)", ver),
                                        download_url: format!("https://windows.php.net/downloads/releases/{}", zip_path),
                                        file_type: "zip".to_string(),
                                        recommended: false,
                                        size_hint: "~32 MB".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
            out
        },
        // 3. Python standalone (3.11 - 3.14+)
        async {
            let mut out = Vec::new();
            if let Ok(resp) = client.get("https://api.github.com/repos/astral-sh/python-build-standalone/releases/latest").send().await {
                if let Ok(val) = resp.json::<serde_json::Value>().await {
                    if let Some(assets) = val["assets"].as_array() {
                        for asset in assets {
                            let (Some(name), Some(url)) = (asset["name"].as_str(), asset["browser_download_url"].as_str()) else { continue };
                            if name.starts_with("cpython-3.") && name.ends_with("-x86_64-pc-windows-msvc-install_only.tar.gz") {
                                if let Some(ver) = name.strip_prefix("cpython-").and_then(|s| s.split('+').next()) {
                                    let mb = asset["size"].as_u64().unwrap_or(47_000_000) as f64 / 1_048_576.0;
                                    out.push(RuntimeRelease {
                                        version: ver.to_string(),
                                        label: format!("{} (Standalone + pip)", ver),
                                        download_url: url.to_string(),
                                        file_type: "tar.gz".to_string(),
                                        recommended: ver.starts_with("3.13."),
                                        size_hint: format!("~{:.0} MB", mb),
                                    });
                                }
                            }
                        }
                    }
                }
            }
            out
        },
        // 4. Go official JSON
        async {
            let mut out = Vec::new();
            if let Ok(resp) = client.get("https://go.dev/dl/?mode=json").send().await {
                if let Ok(entries) = resp.json::<Vec<serde_json::Value>>().await {
                    for g in entries.into_iter().take(3) {
                        let Some(ver_raw) = g["version"].as_str() else { continue };
                        let ver = ver_raw.trim_start_matches("go");
                        if let Some(files) = g["files"].as_array() {
                            if let Some(f) = files.iter().find(|x| x["os"] == "windows" && x["arch"] == "amd64" && x["kind"] == "archive") {
                                if let Some(fname) = f["filename"].as_str() {
                                    let mb = f["size"].as_u64().unwrap_or(75_000_000) as f64 / 1_048_576.0;
                                    out.push(RuntimeRelease {
                                        version: ver.to_string(),
                                        label: format!("{} (Official)", ver),
                                        download_url: format!("https://go.dev/dl/{}", fname),
                                        file_type: "zip".to_string(),
                                        recommended: out.is_empty(),
                                        size_hint: format!("~{:.0} MB", mb),
                                    });
                                }
                            }
                        }
                    }
                }
            }
            out
        },
        // 5. Composer
        async {
            let mut out = Vec::new();
            if let Ok(resp) = client.get("https://getcomposer.org/versions").send().await {
                if let Ok(val) = resp.json::<serde_json::Value>().await {
                    if let Some(stable) = val["stable"].as_array().and_then(|a| a.first()) {
                        if let (Some(ver), Some(path)) = (stable["version"].as_str(), stable["path"].as_str()) {
                            out.push(RuntimeRelease {
                                version: ver.to_string(),
                                label: format!("{} (Latest Stable)", ver),
                                download_url: format!("https://getcomposer.org{}", path),
                                file_type: "phar".to_string(),
                                recommended: true,
                                size_hint: "~3.0 MB".to_string(),
                            });
                        }
                    }
                }
            }
            out
        },
        // 6. phpMyAdmin
        async {
            let mut out = Vec::new();
            if let Ok(resp) = client.get("https://www.phpmyadmin.net/home_page/version.json").send().await {
                if let Ok(val) = resp.json::<serde_json::Value>().await {
                    if let Some(ver) = val["version"].as_str() {
                        out.push(RuntimeRelease {
                            version: ver.to_string(),
                            label: format!("{} (Latest Official)", ver),
                            download_url: format!("https://files.phpmyadmin.net/phpMyAdmin/{}/phpMyAdmin-{}-all-languages.zip", ver, ver),
                            file_type: "zip".to_string(),
                            recommended: true,
                            size_hint: "~15 MB".to_string(),
                        });
                    }
                }
            }
            out
        },
        // 7-13. GitHub latest releases
        fetch_github_single(&client, "axllent/mailpit", |n| n == "mailpit-windows-amd64.zip", "zip", "~9 MB", "v"),
        fetch_github_single(&client, "oven-sh/bun", |n| n == "bun-windows-x64.zip", "zip", "~38 MB", "bun-v"),
        fetch_github_single(&client, "denoland/deno", |n| n == "deno-x86_64-pc-windows-msvc.zip", "zip", "~44 MB", "v"),
        fetch_github_single(&client, "caddyserver/caddy", |n| n.ends_with("windows_amd64.zip"), "zip", "~16 MB", "v"),
        fetch_github_single(&client, "astral-sh/uv", |n| n == "uv-x86_64-pc-windows-msvc.zip", "zip", "~14 MB", "v"),
        fetch_github_single(&client, "vrana/adminer", |n| n.starts_with("adminer-") && n.ends_with("-en.php"), "php", "~0.4 MB", "v"),
        fetch_github_single(&client, "HeidiSQL/HeidiSQL", |n| n.ends_with("64_Portable.zip"), "zip", "~6 MB", "v"),
    );

    let pairs: &[(&str, Vec<RuntimeRelease>)] = &[
        ("node", node_rels),
        ("php", php_rels),
        ("python", py_rels),
        ("go", go_rels),
        ("composer", composer_rels),
        ("phpmyadmin", pma_rels),
        ("mailpit", mailpit_rels),
        ("bun", bun_rels),
        ("deno", deno_rels),
        ("caddy", caddy_rels),
        ("uv", uv_rels),
        ("adminer", adminer_rels),
        ("heidisql", heidi_rels),
    ];

    for (id, rels) in pairs {
        if rels.is_empty() {
            continue;
        }
        if let Some(tool) = catalog.iter_mut().find(|t| t.id == *id) {
            merge_releases(tool, rels.clone(), &mut updated_tools);
        }
    }

    updated_tools
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_releases_filters_malicious_upstream_entries() {
        let mut catalog = default_catalog();
        let php = catalog.iter_mut().find(|t| t.id == "php").unwrap();
        let initial_len = php.releases.len();
        let mut updated = Vec::new();

        merge_releases(
            php,
            vec![
                RuntimeRelease {
                    version: "../../evil".to_string(),
                    label: "Evil".to_string(),
                    download_url: "https://windows.php.net/evil.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "1 MB".to_string(),
                },
                RuntimeRelease {
                    version: "8.5.0".to_string(),
                    label: "Insecure".to_string(),
                    download_url: "http://evil.com/php.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "1 MB".to_string(),
                },
                RuntimeRelease {
                    version: "8.5.1".to_string(),
                    label: "Valid".to_string(),
                    download_url: "https://windows.php.net/php-8.5.1.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "32 MB".to_string(),
                },
            ],
            &mut updated,
        );

        assert_eq!(php.releases.len(), initial_len + 1);
        assert_eq!(updated, vec!["PHP 8.5.1"]);
    }
}
