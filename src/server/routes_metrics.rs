use axum::{
    extract::{Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::collector::Metric;

use super::state::AppState;

/// Métriques courantes de chaque sonde active.
pub async fn metrics(State(state): State<AppState>) -> Json<Value> {
    let metrics = state.metrics.read().await;
    let mut probes: Vec<Metric> = metrics.values().cloned().collect();
    probes.sort_by(|a, b| a.probe.cmp(&b.probe));
    Json(json!({ "probes": probes }))
}

#[derive(Debug, Deserialize)]
pub struct HistoryQuery {
    pub probe: Option<String>,
}

/// Historique en mémoire (ring buffer ~24 h), par sonde ou pour toutes les sondes.
pub async fn history(
    State(state): State<AppState>,
    Query(query): Query<HistoryQuery>,
) -> Json<Value> {
    let Ok(history) = state.history.lock() else {
        return Json(json!({ "error": "history unavailable" }));
    };
    match query.probe {
        Some(probe) => Json(json!({
            "probe": probe,
            "points": history.get(&probe),
        })),
        None => {
            let mut all = serde_json::Map::new();
            for probe in history.probes() {
                all.insert(probe.clone(), json!(history.get(&probe)));
            }
            Json(Value::Object(all))
        }
    }
}
