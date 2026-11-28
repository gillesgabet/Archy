use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use super::state::AppState;

#[derive(Debug, Deserialize)]
pub struct InputRequest {
    pub key: String,
}

/// Liste des clés de raccourcis déclarées (jamais de combinaison en clair).
pub async fn list_shortcuts(State(state): State<AppState>) -> Json<Value> {
    let shortcuts: Vec<Value> = state
        .whitelist
        .all()
        .into_iter()
        .map(|s| json!({ "id": s.id, "profile": s.profile, "action": s.action.name() }))
        .collect();
    Json(json!({ "shortcuts": shortcuts }))
}

/// Exécute un raccourci de la liste blanche. Toute clé non déclarée → 403 + journalisation.
pub async fn post_input(
    State(state): State<AppState>,
    Json(request): Json<InputRequest>,
) -> Response {
    let Some(shortcut) = state.whitelist.get(&request.key) else {
        tracing::warn!(key = %request.key, "raccourci non déclaré dans la liste blanche, rejeté");
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "shortcut not allowed", "key": request.key })),
        )
            .into_response();
    };
    let action = shortcut.action;
    let executor = state.executor.clone();
    let key = request.key.clone();
    let result = tokio::task::spawn_blocking(move || executor.execute(&action)).await;
    match result {
        Ok(Ok(())) => {
            tracing::info!(key = %key, action = action.name(), "raccourci exécuté");
            (
                StatusCode::OK,
                Json(json!({ "status": "ok", "key": key, "action": action.name() })),
            )
                .into_response()
        }
        Ok(Err(e)) => {
            tracing::warn!(key = %key, error = %e, "échec d'exécution du raccourci");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": e.to_string(), "key": key })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": e.to_string(), "key": key })),
        )
            .into_response(),
    }
}
