use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;
use serde_json::json;

use super::state::AppState;

fn error_response(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

/// Météo courante : `GET /api/weather`.
pub async fn get_weather(State(state): State<AppState>) -> Response {
    let Some(weather) = &state.integrations.weather else {
        return error_response(StatusCode::SERVICE_UNAVAILABLE, "weather disabled");
    };
    match weather.current().await {
        Ok(report) => Json(report).into_response(),
        Err(e) => {
            tracing::warn!(error = %e, "weather: échec");
            error_response(StatusCode::BAD_GATEWAY, &e.to_string())
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AgendaQuery {
    pub days: Option<u32>,
}

/// Prochains événements : `GET /api/agenda?days=N` (défaut 7, borné à 3650).
pub async fn get_agenda(
    State(state): State<AppState>,
    Query(query): Query<AgendaQuery>,
) -> Response {
    let Some(agenda) = &state.integrations.agenda else {
        return error_response(StatusCode::SERVICE_UNAVAILABLE, "agenda disabled");
    };
    let days = query.days.unwrap_or(7).clamp(1, 3650);
    match agenda.next_events(days).await {
        Ok(events) => Json(json!({ "days": days, "events": events })).into_response(),
        Err(e) => {
            tracing::warn!(error = %e, "agenda: échec");
            error_response(StatusCode::BAD_GATEWAY, &e.to_string())
        }
    }
}

/// Tâches : `GET /api/tasks`.
pub async fn get_tasks(State(state): State<AppState>) -> Response {
    let Some(tasks) = &state.integrations.tasks else {
        return error_response(StatusCode::SERVICE_UNAVAILABLE, "tasks disabled");
    };
    match tasks.list().await {
        Ok(list) => Json(json!({ "tasks": list })).into_response(),
        Err(e) => {
            tracing::warn!(error = %e, "tasks: échec");
            error_response(StatusCode::BAD_GATEWAY, &e.to_string())
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct AssistRequest {
    pub prompt: String,
}

/// Relais assistant IA : `POST /api/assist {"prompt": "..."}`.
/// Le contenu du prompt n'est jamais journalisé.
pub async fn post_assist(
    State(state): State<AppState>,
    Json(request): Json<AssistRequest>,
) -> Response {
    let max = state.config.integrations.assistant.max_prompt_chars;
    let len = request.prompt.chars().count();
    if request.prompt.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "prompt vide");
    }
    if len > max {
        tracing::warn!(len, max, "assist: prompt trop long, rejeté");
        return error_response(StatusCode::BAD_REQUEST, "prompt trop long");
    }
    let Some(assistant) = &state.integrations.assistant else {
        return error_response(StatusCode::SERVICE_UNAVAILABLE, "assistant disabled");
    };
    match assistant.ask(&request.prompt).await {
        Ok(reply) => {
            tracing::info!(provider = assistant.name(), len, "assist: réponse reçue");
            Json(json!({ "provider": assistant.name(), "reply": reply })).into_response()
        }
        Err(e) => {
            tracing::warn!(error = %e, "assist: échec");
            error_response(StatusCode::BAD_GATEWAY, &e.to_string())
        }
    }
}
