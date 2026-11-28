use std::path::Path;

use axum::{
    body::Body,
    extract::State,
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
};

use super::state::AppState;

fn content_type(file: &str) -> &'static str {
    match file {
        "index.html" => "text/html; charset=utf-8",
        "app.js" => "text/javascript; charset=utf-8",
        "style.css" => "text/css; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Sert les fichiers statiques de `web/` via une liste blanche de noms (pas de path traversal).
pub async fn serve_static(State(state): State<AppState>, uri: Uri) -> Response {
    let file = match uri.path() {
        "/" | "/index.html" => "index.html",
        "/app.js" => "app.js",
        "/style.css" => "style.css",
        _ => {
            return (StatusCode::NOT_FOUND, Body::from("not found")).into_response();
        }
    };
    let full = Path::new(&state.config.server.web_dir).join(file);
    match tokio::fs::read(&full).await {
        Ok(bytes) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type(file))],
            bytes,
        )
            .into_response(),
        Err(e) => {
            tracing::warn!(path = %full.display(), error = %e, "fichier statique introuvable");
            (StatusCode::NOT_FOUND, Body::from("not found")).into_response()
        }
    }
}
