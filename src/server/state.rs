use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use crate::collector::{HistoryBuffer, Metric, Probe};
use crate::config::Config;
use crate::input::{InputExecutor, Whitelist};
use crate::integrations::{build_integrations, Integrations};
use crate::json::{n, obj, s, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct AlertEvent {
    pub id: String,
    pub metric: String,
    pub value: f64,
    pub gt: f64,
    pub triggered_at: u64,
}

impl AlertEvent {
    pub fn to_json(&self) -> Value {
        obj(vec![
            ("id", s(&self.id)),
            ("metric", s(&self.metric)),
            ("value", n(self.value)),
            ("gt", n(self.gt)),
            ("triggered_at", n(self.triggered_at as f64)),
        ])
    }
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

    /// Un cycle de collecte (bloquant : appelé depuis le thread de collecte dédié).
    pub fn collect_once(&self) {
        let mut results: Vec<Metric> = self.probes.iter().map(|p| p.poll()).collect();
        results.sort_by(|a, b| a.probe.cmp(&b.probe));
        if let Ok(mut metrics) = self.metrics.write() {
            if let Ok(mut history) = self.history.lock() {
                for metric in results {
                    history.push(metric.clone());
                    metrics.insert(metric.probe.clone(), metric);
                }
            }
        }
    }
}
