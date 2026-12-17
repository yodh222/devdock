use crate::catalog::{CatalogTool, default_catalog};
use crate::config::{AppConfig, load_config};
use std::collections::HashMap;
use std::process::Child;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

pub struct RunningProcess {
    pub pid: u32,
    pub started_at: Instant,
    pub child: Option<Child>,
}

pub struct AppState {
    pub config: Arc<RwLock<AppConfig>>,
    pub catalog: Arc<RwLock<Vec<CatalogTool>>>,
    pub processes: Arc<RwLock<HashMap<String, RunningProcess>>>,
    pub active_downloads: Arc<RwLock<HashMap<String, bool>>>,
}

impl AppState {
    pub fn new() -> Self {
        let cfg = load_config();
        Self {
            config: Arc::new(RwLock::new(cfg)),
            catalog: Arc::new(RwLock::new(default_catalog())),
            processes: Arc::new(RwLock::new(HashMap::new())),
            active_downloads: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}
