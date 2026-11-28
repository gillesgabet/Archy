use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

use crate::collector::{HistoryBuffer, Metric, Probe};
use crate::config::Config;
use crate::input::{InputExecutor, Whitelist};
use crate::integrations::{build_integrations, Integrations};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertEvent {
    pub id: String,
    pub metric: String,
    pub value: f64,
    pub gt: f64,
    pub triggered_at: u64,
}

#[derive(Debug, Default)]
pub struct AlertsState {
    pub triggered: VecDeque<AlertEvent>,
    pub breaching: HashMap<String, Instant>,
    pub fired: HashSet<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub probes: Arc<Vec<Arc<dyn Probe>>>,
    pub metrics: Arc<RwLock<HashMap<String, Metric>>>,
    pub history: Arc<Mutex<HistoryBuffer>>,
    pub alerts: Arc<Mutex<AlertsState>>,
    pub whitelist: Arc<Whitelist>,
    pub executor: Arc<dyn InputExecutor>,
    pub integrations: Integrations,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self::with_executor(config, crate::input::default_executor())
    }

    pub fn with_executor(config: Config, executor: Box<dyn InputExecutor>) -> Self {
        let probes = crate::collector::build_probes(&config.modules);
        let interval = config.collector.interval_secs.max(1);
        let cap = (config.collector.ring_buffer_hours * 3600 / interval) as usize;
        AppState {
            whitelist: Arc::new(Whitelist::from_config(&config.input.shortcuts)),
            history: Arc::new(Mutex::new(HistoryBuffer::new(cap))),
            metrics: Arc::new(RwLock::new(HashMap::new())),
            alerts: Arc::new(Mutex::new(AlertsState::default())),
            probes: Arc::new(probes),
            integrations: build_integrations(&config.integrations),
            config: Arc::new(config),
            executor: Arc::from(executor),
        }
    }

    /// Un cycle de collecte : chaque sonde est interrogée hors du runtime async.
    pub async fn collect_once(&self) {
        let mut set = tokio::task::JoinSet::new();
        for probe in self.probes.iter() {
            let probe = Arc::clone(probe);
            set.spawn_blocking(move || probe.poll());
        }
        let mut results: Vec<Metric> = Vec::new();
        while let Some(res) = set.join_next().await {
            if let Ok(metric) = res {
                results.push(metric);
            }
        }
        results.sort_by(|a, b| a.probe.cmp(&b.probe));
        let mut metrics = self.metrics.write().await;
        if let Ok(mut history) = self.history.lock() {
            for metric in results {
                history.push(metric.clone());
                metrics.insert(metric.probe.clone(), metric);
            }
        }
    }
}
