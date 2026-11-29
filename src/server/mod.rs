//! Serveur HTTP interne (std) : routeur + auth par jeton sur toutes les routes.

pub mod alerts;
pub mod auth;
pub mod routes;
pub mod state;
pub mod static_files;

use std::net::{IpAddr, SocketAddr, TcpListener};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use crate::http::{self, Request, Response};

use self::state::AppState;

/// Routeur : toutes les routes passent par le middleware d'authentification.
pub fn handle(request: &Request, state: &AppState) -> Response {
    if let Some(response) = auth::check_auth(state, request) {
        return response;
    }
    let path = request.path.as_str();
    let method = request.method.as_str();
    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") | ("GET", "/app.js") | ("GET", "/style.css") => {
            static_files::serve_static(request, state)
        }
        ("GET", "/api/metrics") => routes::metrics(request, state),
        ("GET", "/api/metrics/history") => routes::history(request, state),
        ("GET", "/api/input") => routes::list_shortcuts(request, state),
        ("POST", "/api/input") => routes::post_input(request, state),
        ("GET", "/api/alerts") => routes::get_alerts(request, state),
        ("GET", "/api/weather") => routes::get_weather(request, state),
        ("GET", "/api/agenda") => routes::get_agenda(request, state),
        ("GET", "/api/tasks") => routes::get_tasks(request, state),
        ("POST", "/api/assist") => routes::post_assist(request, state),
        _ => Response::json(
            404,
            &crate::json::obj(vec![("error", crate::json::s("not found"))]),
        ),
    }
}

/// Thread de collecte périodique.
fn run_collector(state: AppState, shutdown: Arc<AtomicBool>) {
    let interval = Duration::from_secs(state.config.collector.interval_secs.max(1));
    while !shutdown.load(Ordering::Relaxed) {
        state.collect_once();
        sleep(interval);
    }
}

/// Démarre le serveur (bloquant). `shutdown` permet un arrêt propre (tests).
pub fn run(state: AppState, shutdown: Arc<AtomicBool>) -> std::io::Result<()> {
    let ip = IpAddr::from_str(&state.config.server.listen_ip)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "listen_ip invalide"))?;
    let addr = SocketAddr::new(ip, state.config.server.port);
    let listener = TcpListener::bind(addr)?;
    run_with_listener(listener, state, shutdown)
}

/// Sert sur un listener existant (utile pour les tests sur port éphémère).
pub fn run_with_listener(
    listener: TcpListener,
    state: AppState,
    shutdown: Arc<AtomicBool>,
) -> std::io::Result<()> {
    let addr = listener.local_addr()?;
    crate::log_info!("addr={addr} serveur HTTP démarré (authentification par jeton obligatoire)");
    let collector_shutdown = shutdown.clone();
    let collector_state = state.clone();
    std::thread::spawn(move || run_collector(collector_state, collector_shutdown));
    let alerts_shutdown = shutdown.clone();
    let alerts_state = state.clone();
    std::thread::spawn(move || alerts::run_alerts(alerts_state, alerts_shutdown));
    let handler = Arc::new(move |req: &Request| handle(req, &state));
    http::serve(listener, handler, shutdown);
    Ok(())
}
