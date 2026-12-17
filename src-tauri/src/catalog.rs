use crate::config::{AppConfig, compare_versions_desc, list_installed_versions};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeRelease {
    pub version: String,
    pub label: String,
    pub download_url: String,
    pub file_type: String, // "zip" | "tar.gz" | "phar"
    pub recommended: bool,
    pub size_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogTool {
    pub id: String,
    pub name: String,
    pub category: String, // "web" | "language" | "database" | "cache" | "tools"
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
        CatalogTool {
            id: "nginx".to_string(),
            name: "Nginx".to_string(),
            category: "web".to_string(),
            description: "High-performance HTTP & reverse proxy server with auto virtual hosts & TLS.".to_string(),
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
                    label: "1.26.3 (Legacy Stable)".to_string(),
                    download_url: "https://nginx.org/download/nginx-1.26.3.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~2.0 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "php".to_string(),
            name: "PHP".to_string(),
            category: "language".to_string(),
            description: "PHP Non-Thread-Safe (FastCGI) runtime with 1-click extension toggles.".to_string(),
            is_service: true,
            homepage: "https://windows.php.net".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "8.4.5".to_string(),
                    label: "8.4.5 (Latest)".to_string(),
                    download_url: "https://windows.php.net/downloads/releases/archives/php-8.4.5-nts-Win32-vs17-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~32 MB".to_string(),
                },
                RuntimeRelease {
                    version: "8.3.19".to_string(),
                    label: "8.3.19 (LTS Active)".to_string(),
                    download_url: "https://windows.php.net/downloads/releases/archives/php-8.3.19-nts-Win32-vs16-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~31 MB".to_string(),
                },
                RuntimeRelease {
                    version: "8.2.28".to_string(),
                    label: "8.2.28 (Security)".to_string(),
                    download_url: "https://windows.php.net/downloads/releases/archives/php-8.2.28-nts-Win32-vs16-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~30 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "mariadb".to_string(),
            name: "MariaDB".to_string(),
            category: "database".to_string(),
            description: "Drop-in MySQL-compatible relational database with persistent data volume.".to_string(),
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
            id: "redis".to_string(),
            name: "Redis".to_string(),
            category: "cache".to_string(),
            description: "In-memory key-value store & queue broker for Laravel, queues, and caching.".to_string(),
            is_service: true,
            homepage: "https://redis.io".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "5.0.14.1".to_string(),
                    label: "5.0.14.1 (Windows Native)".to_string(),
                    download_url: "https://github.com/tporadowski/redis/releases/download/v5.0.14.1/Redis-x64-5.0.14.1.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~5.4 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "python".to_string(),
            name: "Python".to_string(),
            category: "language".to_string(),
            description: "Standalone CPython with pip & venv — switch versions and every terminal updates instantly via shims.".to_string(),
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
            description: "JavaScript runtime with npm & npx for Vite, Next.js, Tailwind, and frontend builds.".to_string(),
            is_service: false,
            homepage: "https://nodejs.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "22.14.0".to_string(),
                    label: "22.14.0 (LTS Jod)".to_string(),
                    download_url: "https://nodejs.org/dist/v22.14.0/node-v22.14.0-win-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~29 MB".to_string(),
                },
                RuntimeRelease {
                    version: "20.19.0".to_string(),
                    label: "20.19.0 (LTS Iron)".to_string(),
                    download_url: "https://nodejs.org/dist/v20.19.0/node-v20.19.0-win-x64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: false,
                    size_hint: "~28 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "mailpit".to_string(),
            name: "Mailpit".to_string(),
            category: "tools".to_string(),
            description: "Local SMTP catcher (:1025) & sleek Web Inbox (:8025) for testing emails effortlessly.".to_string(),
            is_service: true,
            homepage: "https://mailpit.axllent.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "1.24.0".to_string(),
                    label: "1.24.0 (Latest)".to_string(),
                    download_url: "https://github.com/axllent/mailpit/releases/download/v1.24.0/mailpit-windows-amd64.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~8.5 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "composer".to_string(),
            name: "Composer".to_string(),
            category: "tools".to_string(),
            description: "Dependency manager for PHP — auto-wired to your active PHP version.".to_string(),
            is_service: false,
            homepage: "https://getcomposer.org".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "2.8.6".to_string(),
                    label: "2.8.6 (Latest Stable)".to_string(),
                    download_url: "https://getcomposer.org/download/2.8.6/composer.phar".to_string(),
                    file_type: "phar".to_string(),
                    recommended: true,
                    size_hint: "~3.0 MB".to_string(),
                },
            ],
        },
        CatalogTool {
            id: "apache".to_string(),
            name: "Apache HTTP".to_string(),
            category: "web".to_string(),
            description: "Classic Apache HTTP Server (Win64) with .htaccess support as alternative to Nginx.".to_string(),
            is_service: true,
            homepage: "https://www.apachelounge.com".to_string(),
            releases: vec![
                RuntimeRelease {
                    version: "2.4.63".to_string(),
                    label: "2.4.63 (VS17 Win64)".to_string(),
                    download_url: "https://www.apachelounge.com/download/VS17/binaries/httpd-2.4.63-250207-win64-VS17.zip".to_string(),
                    file_type: "zip".to_string(),
                    recommended: true,
                    size_hint: "~11 MB".to_string(),
                },
            ],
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

/// Checks upstream official feeds for newer versions and injects them at the top of the catalog.
pub async fn refresh_catalog_from_upstream(catalog: &mut [CatalogTool]) -> Vec<String> {
    let mut updated_tools = Vec::new();
    let client = match reqwest::Client::builder()
        .user_agent("DevDock/1.0 (+https://devdock.dev)")
        .timeout(Duration::from_secs(8))
        .build()
    {
        Ok(c) => c,
        Err(_) => return updated_tools,
    };

    // 1. Node.js official dist/index.json
    if let Ok(resp) = client.get("https://nodejs.org/dist/index.json").send().await {
        if let Ok(entries) = resp.json::<Vec<serde_json::Value>>().await {
            if let Some(lts) = entries.iter().find(|e| e["lts"].is_string()) {
                if let Some(ver_raw) = lts["version"].as_str() {
                    let ver = ver_raw.trim_start_matches('v').to_string();
                    let lts_name = lts["lts"].as_str().unwrap_or("LTS");
                    if let Some(tool) = catalog.iter_mut().find(|t| t.id == "node") {
                        if !tool.releases.iter().any(|r| r.version == ver) {
                            tool.releases.insert(
                                0,
                                RuntimeRelease {
                                    version: ver.clone(),
                                    label: format!("{} (LTS {})", ver, lts_name),
                                    download_url: format!(
                                        "https://nodejs.org/dist/v{}/node-v{}-win-x64.zip",
                                        ver, ver
                                    ),
                                    file_type: "zip".to_string(),
                                    recommended: true,
                                    size_hint: "~30 MB".to_string(),
                                },
                            );
                            updated_tools.push(format!("Node.js {}", ver));
                        }
                    }
                }
            }
        }
    }

    // 2. Mailpit GitHub Releases API
    if let Ok(resp) = client
        .get("https://api.github.com/repos/axllent/mailpit/releases/latest")
        .send()
        .await
    {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(tag) = val["tag_name"].as_str() {
                let ver = tag.trim_start_matches('v').to_string();
                if let Some(tool) = catalog.iter_mut().find(|t| t.id == "mailpit") {
                    if !tool.releases.iter().any(|r| r.version == ver) {
                        tool.releases.insert(
                            0,
                            RuntimeRelease {
                                version: ver.clone(),
                                label: format!("{} (Latest)", ver),
                                download_url: format!(
                                    "https://github.com/axllent/mailpit/releases/download/{}/mailpit-windows-amd64.zip",
                                    tag
                                ),
                                file_type: "zip".to_string(),
                                recommended: true,
                                size_hint: "~9 MB".to_string(),
                            },
                        );
                        updated_tools.push(format!("Mailpit {}", ver));
                    }
                }
            }
        }
    }

    // 3. Composer official versions JSON
    if let Ok(resp) = client.get("https://getcomposer.org/versions").send().await {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(stable) = val["stable"].as_array().and_then(|a| a.first()) {
                if let (Some(ver), Some(path)) = (stable["version"].as_str(), stable["path"].as_str()) {
                    if let Some(tool) = catalog.iter_mut().find(|t| t.id == "composer") {
                        if !tool.releases.iter().any(|r| r.version == ver) {
                            tool.releases.insert(
                                0,
                                RuntimeRelease {
                                    version: ver.to_string(),
                                    label: format!("{} (Latest Stable)", ver),
                                    download_url: format!("https://getcomposer.org{}", path),
                                    file_type: "phar".to_string(),
                                    recommended: true,
                                    size_hint: "~3.0 MB".to_string(),
                                },
                            );
                            updated_tools.push(format!("Composer {}", ver));
                        }
                    }
                }
            }
        }
    }

    // 4. PHP Windows official releases.json
    if let Ok(resp) = client
        .get("https://windows.php.net/downloads/releases/releases.json")
        .send()
        .await
    {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(obj) = val.as_object() {
                let mut new_php: Vec<RuntimeRelease> = Vec::new();
                for (_minor, info) in obj {
                    if let Some(ver) = info["version"].as_str() {
                        // Prefer nts-vs17-x64 or nts-vs16-x64
                        let key = ["nts-vs17-x64", "nts-vs16-x64"]
                            .iter()
                            .find(|k| info.get(**k).is_some());
                        if let Some(k) = key {
                            if let Some(zip_path) = info[*k]["zip"]["path"].as_str() {
                                new_php.push(RuntimeRelease {
                                    version: ver.to_string(),
                                    label: format!("{} (Latest Official)", ver),
                                    download_url: format!(
                                        "https://windows.php.net/downloads/releases/{}",
                                        zip_path
                                    ),
                                    file_type: "zip".to_string(),
                                    recommended: ver.starts_with("8.4"),
                                    size_hint: "~32 MB".to_string(),
                                });
                            }
                        }
                    }
                }
                if !new_php.is_empty() {
                    if let Some(tool) = catalog.iter_mut().find(|t| t.id == "php") {
                        for rel in new_php {
                            if !tool.releases.iter().any(|r| r.version == rel.version) {
                                updated_tools.push(format!("PHP {}", rel.version));
                                tool.releases.push(rel);
                            }
                        }
                        tool.releases
                            .sort_by(|a, b| compare_versions_desc(&a.version, &b.version));
                    }
                }
            }
        }
    }

    // 5. Python standalone releases (astral-sh/python-build-standalone)
    if let Ok(resp) = client
        .get("https://api.github.com/repos/astral-sh/python-build-standalone/releases/latest")
        .send()
        .await
    {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(assets) = val["assets"].as_array() {
                let mut found_py: Vec<RuntimeRelease> = Vec::new();
                for asset in assets {
                    let Some(name) = asset["name"].as_str() else {
                        continue;
                    };
                    let Some(url) = asset["browser_download_url"].as_str() else {
                        continue;
                    };
                    if name.starts_with("cpython-3.")
                        && name.ends_with("-x86_64-pc-windows-msvc-install_only.tar.gz")
                    {
                        if let Some(ver) = name
                            .strip_prefix("cpython-")
                            .and_then(|s| s.split('+').next())
                        {
                            let mb = asset["size"].as_u64().unwrap_or(47_000_000) / 1_048_576;
                            found_py.push(RuntimeRelease {
                                version: ver.to_string(),
                                label: format!("{} (Standalone + pip)", ver),
                                download_url: url.to_string(),
                                file_type: "tar.gz".to_string(),
                                recommended: ver.starts_with("3.13."),
                                size_hint: format!("~{} MB", mb),
                            });
                        }
                    }
                }
                if !found_py.is_empty() {
                    if let Some(tool) = catalog.iter_mut().find(|t| t.id == "python") {
                        for rel in found_py {
                            if !tool.releases.iter().any(|r| r.version == rel.version) {
                                updated_tools.push(format!("Python {}", rel.version));
                                tool.releases.push(rel);
                            }
                        }
                        tool.releases
                            .sort_by(|a, b| compare_versions_desc(&a.version, &b.version));
                    }
                }
            }
        }
    }

    updated_tools
}
