//! Gestionnaires de requêtes HTTP (signature `fn(&Request, &AppState) -> Response`).

use crate::http::{Request, Response};
use crate::json::{arr, n, obj, parse, s, Value};

use super::state::AppState;

fn err(status: u16, message: &str) -> Response {
    Response::json(status, &obj(vec![("error", s(message))]))
}

/// Métriques courantes de chaque sonde active : `GET /api/metrics`.
pub fn metrics(_req: &Request, state: &AppState) -> Response {
    let metrics = state.metrics.read().map(|m| m.clone()).unwrap_or_default();
    let mut probes: Vec<crate::collector::Metric> = metrics.into_values().collect();
    probes.sort_by(|a, b| a.probe.cmp(&b.probe));
    Response::json(
        200,
        &obj(vec![(
            "probes",
            arr(probes.iter().map(|m| m.to_json()).collect()),
        )]),
    )
}

/// Historique en mémoire (ring buffer ~24 h) : `GET /api/metrics/history?probe=cpu`.
pub fn history(req: &Request, state: &AppState) -> Response {
    let Ok(history) = state.history.lock() else {
        return err(500, "history unavailable");
    };
    match req.query_param("probe") {
        Some(probe) => Response::json(
            200,
            &obj(vec![
                ("probe", s(probe)),
                (
                    "points",
                    arr(history.get(probe).iter().map(|m| m.to_json()).collect()),
                ),
            ]),
        ),
        None => {
            let mut entries = Vec::new();
            for probe in history.probes() {
                entries.push((
                    probe.clone(),
                    arr(history.get(&probe).iter().map(|m| m.to_json()).collect()),
                ));
            }
            Response::json(200, &Value::Object(entries))
        }
    }
}

/// Liste des clés de raccourcis déclarées : `GET /api/input`.
pub fn list_shortcuts(_req: &Request, state: &AppState) -> Response {
    Response::json(200, &state.whitelist.to_json())
}

/// Exécute un raccourci de la liste blanche : `POST /api/input {"key": "..."}`.
/// Toute clé non déclarée → 403 + journalisation.
pub fn post_input(req: &Request, state: &AppState) -> Response {
    let body = match std::str::from_utf8(&req.body) {
        Ok(b) => b,
        Err(_) => return err(400, "body non utf-8"),
    };
    let parsed = match parse(body) {
        Ok(v) => v,
        Err(_) => return err(400, "JSON invalide"),
    };
    let Some(key) = parsed.get("key").and_then(Value::as_str) else {
        return err(400, "champ 'key' requis");
    };
    let Some(shortcut) = state.whitelist.get(key) else {
        crate::log_warn!("key={key} raccourci non déclaré dans la liste blanche, rejeté");
        return err(403, "shortcut not allowed");
    };
    let action = shortcut.action;
    match state.executor.execute(&action) {
        Ok(()) => {
            crate::log_info!("key={key} action={} raccourci exécuté", action.name());
            Response::json(
                200,
                &obj(vec![
                    ("status", s("ok")),
                    ("key", s(key)),
                    ("action", s(action.name())),
                ]),
            )
        }
        Err(e) => {
            crate::log_warn!("key={key} error={e} échec d'exécution du raccourci");
            err(500, &e.to_string())
        }
    }
}

/// Alertes déclenchées : `GET /api/alerts`.
pub fn get_alerts(_req: &Request, state: &AppState) -> Response {
    let Ok(alerts) = state.alerts.lock() else {
        return err(500, "alerts unavailable");
    };
    Response::json(
        200,
        &obj(vec![(
            "triggered",
            arr(alerts.triggered.iter().map(|a| a.to_json()).collect()),
        )]),
    )
}

/// Météo courante : `GET /api/weather`.
pub fn get_weather(_req: &Request, state: &AppState) -> Response {
    let Some(weather) = &state.integrations.weather else {
        return err(503, "weather disabled");
    };
    match weather.current() {
        Ok(report) => Response::json(200, &report.to_json()),
        Err(e) => {
            crate::log_warn!("error={e} weather: échec");
            err(502, &e.to_string())
        }
    }
}

/// Prochains événements : `GET /api/agenda?days=N` (défaut 7, borné à 3650).
pub fn get_agenda(req: &Request, state: &AppState) -> Response {
    let Some(agenda) = &state.integrations.agenda else {
        return err(503, "agenda disabled");
    };
    let days = req
        .query_param("days")
        .and_then(|d| d.parse::<u32>().ok())
        .unwrap_or(7)
        .clamp(1, 3650);
    match agenda.next_events(days) {
        Ok(events) => Response::json(
            200,
            &obj(vec![
                ("days", n(days as f64)),
                ("events", arr(events.iter().map(|e| e.to_json()).collect())),
            ]),
        ),
        Err(e) => {
            crate::log_warn!("error={e} agenda: échec");
            err(502, &e.to_string())
        }
    }
}

/// Tâches : `GET /api/tasks`.
pub fn get_tasks(_req: &Request, state: &AppState) -> Response {
    let Some(tasks) = &state.integrations.tasks else {
        return err(503, "tasks disabled");
    };
    match tasks.list() {
        Ok(list) => Response::json(
            200,
            &obj(vec![(
                "tasks",
                arr(list.iter().map(|t| t.to_json()).collect()),
            )]),
        ),
        Err(e) => {
            crate::log_warn!("error={e} tasks: échec");
            err(502, &e.to_string())
        }
    }
}

/// Relais assistant IA : `POST /api/assist {"prompt": "..."}`.
/// Le contenu du prompt n'est jamais journalisé.
pub fn post_assist(req: &Request, state: &AppState) -> Response {
    let max = state.config.integrations.assistant.max_prompt_chars;
    let body = match std::str::from_utf8(&req.body) {
        Ok(b) => b,
        Err(_) => return err(400, "body non utf-8"),
    };
    let parsed = match parse(body) {
        Ok(v) => v,
        Err(_) => return err(400, "JSON invalide"),
    };
    let Some(prompt) = parsed.get("prompt").and_then(Value::as_str) else {
        return err(400, "champ 'prompt' requis");
    };
    let len = prompt.chars().count();
    if prompt.trim().is_empty() {
        return err(400, "prompt vide");
    }
    if len > max {
        crate::log_warn!("len={len} max={max} assist: prompt trop long, rejeté");
        return err(400, "prompt trop long");
    }
    let Some(assistant) = &state.integrations.assistant else {
        return err(503, "assistant disabled");
    };
    match assistant.ask(prompt) {
        Ok(reply) => {
            crate::log_info!(
                "provider={} len={len} assist: réponse reçue",
                assistant.name()
            );
            Response::json(
                200,
                &obj(vec![
                    ("provider", s(assistant.name())),
                    ("reply", s(&reply)),
                ]),
            )
        }
        Err(e) => {
            crate::log_warn!("error={e} assist: échec");
            err(502, &e.to_string())
        }
    }
}
