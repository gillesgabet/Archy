use axum::{extract::State, Json};
use serde_json::{json, Value};

use super::state::AppState;

/// Alertes déclenchées (seuils configurables dépassés pendant `for_secs`).
pub async fn get_alerts(State(state): State<AppState>) -> Json<Value> {
    let Ok(alerts) = state.alerts.lock() else {
        return Json(json!({ "error": "alerts unavailable" }));
    };
    let triggered: Vec<&super::state::AlertEvent> = alerts.triggered.iter().collect();
    Json(json!({ "triggered": triggered }))
}
