//! Serveur HTTP (axum) : `/api/metrics`, `/api/input`, `/api/alerts` et fichiers statiques de `web/`.

pub mod alerts;
pub mod auth;
pub mod routes_alerts;
pub mod routes_input;
pub mod routes_integrations;
pub mod routes_metrics;
pub mod state;
pub mod static_files;

use std::net::SocketAddr;
use std::time::Duration;

use axum::{routing::get, Router};

use self::state::AppState;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(static_files::serve_static))
        .route("/index.html", get(static_files::serve_static))
        .route("/app.js", get(static_files::serve_static))
        .route("/style.css", get(static_files::serve_static))
        .route("/api/metrics", get(routes_metrics::metrics))
        .route("/api/metrics/history", get(routes_metrics::history))
        .route(
            "/api/input",
            get(routes_input::list_shortcuts).post(routes_input::post_input),
        )
        .route("/api/alerts", get(routes_alerts::get_alerts))
        .route("/api/weather", get(routes_integrations::get_weather))
        .route("/api/agenda", get(routes_integrations::get_agenda))
        .route("/api/tasks", get(routes_integrations::get_tasks))
        .route(
            "/api/assist",
            axum::routing::post(routes_integrations::post_assist),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ))
        .with_state(state)
}

async fn run_collector(state: AppState) {
    let interval = Duration::from_secs(state.config.collector.interval_secs.max(1));
    loop {
        state.collect_once().await;
        tokio::time::sleep(interval).await;
    }
}

pub async fn run(state: AppState) -> std::io::Result<()> {
    let ip: std::net::IpAddr =
        state.config.server.listen_ip.parse().map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "listen_ip invalide")
        })?;
    let addr = SocketAddr::new(ip, state.config.server.port);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "serveur HTTP démarré (authentification par jeton obligatoire)");
    tokio::spawn(run_collector(state.clone()));
    tokio::spawn(alerts::run_alerts(state.clone()));
    axum::serve(listener, router(state)).await
}
