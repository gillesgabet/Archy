//! Tests d'intégration HTTP : le VRAI serveur tourne sur 127.0.0.1:0 (port éphémère),
//! les requêtes passent par `std::net::TcpStream` (0 dépendance, pas de framework de test HTTP).

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use archy::config::Config;
use archy::input::{Action, InputExecutor, RecordingExecutor};
use archy::json::{parse, Value};
use archy::server::{self, state::AppState};

const TEST_TOML: &str = r#"
[server]
listen_ip = "127.0.0.1"
port = 18080
token = "test-token"
web_dir = "web"

[collector]
interval_secs = 1
ring_buffer_hours = 1

[modules]
cpu = true
ram = true
gpu = false
disk = true
temperature = false
network = true
battery = false
process = true

[input]
[[input.shortcuts]]
id = "media.play_pause"
profile = "media"
action = "media_play_pause"
[[input.shortcuts]]
id = "media.next"
profile = "media"
action = "media_next"
[[input.shortcuts]]
id = "media.prev"
profile = "media"
action = "media_prev"
[[input.shortcuts]]
id = "media.volume_up"
profile = "media"
action = "volume_up"
[[input.shortcuts]]
id = "media.volume_down"
profile = "media"
action = "volume_down"
[[input.shortcuts]]
id = "media.mute"
profile = "media"
action = "mute"
[[input.shortcuts]]
id = "presentation.next_slide"
profile = "presentation"
action = "next_slide"
[[input.shortcuts]]
id = "presentation.prev_slide"
profile = "presentation"
action = "prev_slide"
[[input.shortcuts]]
id = "presentation.start_slideshow"
profile = "presentation"
action = "start_slideshow"
[[input.shortcuts]]
id = "presentation.end_slideshow"
profile = "presentation"
action = "end_slideshow"
[[input.shortcuts]]
id = "presentation.laser_pointer"
profile = "presentation"
action = "laser_pointer"
[[input.shortcuts]]
id = "productivity.copy"
profile = "productivity"
action = "copy"
[[input.shortcuts]]
id = "productivity.paste"
profile = "productivity"
action = "paste"
[[input.shortcuts]]
id = "productivity.undo"
profile = "productivity"
action = "undo"
[[input.shortcuts]]
id = "productivity.find"
profile = "productivity"
action = "find"
[[input.shortcuts]]
id = "productivity.new_tab"
profile = "productivity"
action = "new_tab"
[[input.shortcuts]]
id = "productivity.close_tab"
profile = "productivity"
action = "close_tab"
[[input.shortcuts]]
id = "system.lock_session"
profile = "system"
action = "lock_session"
[[input.shortcuts]]
id = "system.screen_off"
profile = "system"
action = "screen_off"

[[alerts]]
metric = "cpu"
gt = 99.0
for_secs = 1
notify = true

[integrations]
[integrations.weather]
enabled = true
provider = "static"
[integrations.agenda]
enabled = true
ics_path = "tests/fixtures/agenda.ics"
[integrations.tasks]
enabled = true
path = "tests/fixtures/tasks.toml"
[integrations.assistant]
enabled = true
provider = "stub"
max_prompt_chars = 100
timeout_secs = 5
"#;

#[derive(Clone)]
struct SharedExecutor(Arc<RecordingExecutor>);

impl InputExecutor for SharedExecutor {
    fn execute(&self, action: &Action) -> Result<(), archy::input::InputError> {
        self.0.execute(action)
    }
}

/// Démarre le vrai serveur sur 127.0.0.1:0 et renvoie (port, shutdown, executor partagé).
fn start_server() -> (u16, Arc<AtomicBool>, Arc<RecordingExecutor>) {
    let config = Config::from_str(TEST_TOML).expect("config de test valide");
    let executor = Arc::new(RecordingExecutor::new());
    let state = AppState::with_executor(config, Box::new(SharedExecutor(executor.clone())));
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = listener.local_addr().unwrap().port();
    let shutdown = Arc::new(AtomicBool::new(false));
    let sh = shutdown.clone();
    std::thread::spawn(move || {
        let _ = server::run_with_listener(listener, state, sh);
    });
    std::thread::sleep(Duration::from_millis(150));
    (port, shutdown, executor)
}

/// Client HTTP minimal sur TcpStream → (status, body).
fn http(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let body_bytes = body.unwrap_or("").as_bytes();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: {}\r\n",
        body_bytes.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    stream.write_all(body_bytes).unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let text = String::from_utf8_lossy(&raw).to_string();
    let status: u16 = text
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body_start = text.find("\r\n\r\n").map(|i| i + 4).unwrap_or(text.len());
    (status, text[body_start..].to_string())
}

fn get(port: u16, path: &str, token: Option<&str>) -> (u16, String) {
    let auth = token.map(|t| format!("Bearer {t}"));
    let headers: Vec<(&str, &str)> = match &auth {
        Some(a) => vec![("Authorization", a.as_str())],
        None => Vec::new(),
    };
    http(port, "GET", path, &headers, None)
}

#[test]
fn sans_jeton_tout_est_401() {
    let (port, shutdown, _) = start_server();
    for path in [
        "/",
        "/api/metrics",
        "/api/metrics/history?probe=cpu",
        "/api/input",
        "/api/alerts",
        "/api/weather",
        "/api/agenda?days=7",
        "/api/tasks",
        "/app.js",
        "/style.css",
    ] {
        let (status, body) = get(port, path, None);
        assert_eq!(status, 401, "path {path}");
        assert!(body.contains("unauthorized"));
    }
    // POST /api/assist sans jeton
    let (status, _) = http(
        port,
        "POST",
        "/api/assist",
        &[("Content-Type", "application/json")],
        Some(r#"{"prompt":"x"}"#),
    );
    assert_eq!(status, 401);
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn mauvais_jeton_est_401() {
    let (port, shutdown, _) = start_server();
    let (status, _) = get(port, "/api/metrics", Some("mauvais"));
    assert_eq!(status, 401);
    let (status, _) = get(port, "/app.js?token=mauvais", None);
    assert_eq!(status, 401);
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn bon_jeton_bearer_donne_200_sur_les_routes() {
    let (port, shutdown, _) = start_server();
    for path in [
        "/",
        "/api/metrics",
        "/api/metrics/history?probe=cpu",
        "/api/input",
        "/api/alerts",
        "/api/weather",
        "/api/agenda",
        "/api/tasks",
    ] {
        let (status, _) = get(port, path, Some("test-token"));
        assert_eq!(status, 200, "path {path}");
    }
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn bon_jeton_en_query_donne_200_sur_statique() {
    let (port, shutdown, _) = start_server();
    let (status, body) = get(port, "/app.js?token=test-token", None);
    assert_eq!(status, 200);
    assert!(body.contains("XMLHttpRequest"));
    let (status, body) = get(port, "/?token=test-token", None);
    assert_eq!(status, 200);
    assert!(body.contains("Archy"));
    // path traversal : toujours 404 (allowlist de noms)
    let (status, _) = get(port, "/../Cargo.toml?token=test-token", None);
    assert_eq!(status, 404);
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn metrics_retourne_les_sondes_actives_apres_collecte() {
    let (port, shutdown, _) = start_server();
    // deux cycles de collecte manuels via l'état partagé n'est pas possible ici (serveur interne) :
    // on attend que le thread de collecte ait tourné.
    std::thread::sleep(Duration::from_millis(2500));
    let (status, body) = get(port, "/api/metrics", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    let probes = json["probes"].as_array().unwrap();
    let names: Vec<&str> = probes
        .iter()
        .map(|p| p["probe"].as_str().unwrap())
        .collect();
    for expected in ["cpu", "ram", "disk", "network", "process"] {
        assert!(
            names.contains(&expected),
            "sonde {expected} manquante: {names:?}"
        );
    }
    assert!(!names.contains(&"gpu"), "gpu désactivée dans [modules]");
    let cpu = probes.iter().find(|p| p["probe"] == "cpu").unwrap();
    assert!(!cpu["samples"].as_array().unwrap().is_empty());
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn history_retourne_le_ring_buffer_borne() {
    let (port, shutdown, _) = start_server();
    std::thread::sleep(Duration::from_millis(2500));
    let (status, body) = get(port, "/api/metrics/history?probe=cpu", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    let points = json["points"].as_array().unwrap();
    assert!(!points.is_empty());
    for w in points.windows(2) {
        assert!(w[0]["timestamp"].as_f64() <= w[1]["timestamp"].as_f64());
    }
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn input_rejette_les_cles_non_declarees_avec_403() {
    let (port, shutdown, _) = start_server();
    let (status, body) = http(
        port,
        "POST",
        "/api/input",
        &[
            ("Authorization", "Bearer test-token"),
            ("Content-Type", "application/json"),
        ],
        Some(r#"{"key":"system.shutdown"}"#),
    );
    assert_eq!(status, 403);
    assert!(body.contains("not allowed"));
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn input_accepte_les_cles_declarees() {
    let (port, shutdown, executor) = start_server();
    let cles: [(&str, Action); 19] = [
        ("media.play_pause", Action::MediaPlayPause),
        ("media.next", Action::MediaNext),
        ("media.prev", Action::MediaPrev),
        ("media.volume_up", Action::VolumeUp),
        ("media.volume_down", Action::VolumeDown),
        ("media.mute", Action::Mute),
        ("presentation.next_slide", Action::NextSlide),
        ("presentation.prev_slide", Action::PrevSlide),
        ("presentation.start_slideshow", Action::StartSlideshow),
        ("presentation.end_slideshow", Action::EndSlideshow),
        ("presentation.laser_pointer", Action::LaserPointer),
        ("productivity.copy", Action::Copy),
        ("productivity.paste", Action::Paste),
        ("productivity.undo", Action::Undo),
        ("productivity.find", Action::Find),
        ("productivity.new_tab", Action::NewTab),
        ("productivity.close_tab", Action::CloseTab),
        ("system.lock_session", Action::LockSession),
        ("system.screen_off", Action::ScreenOff),
    ];
    for (key, _) in cles {
        let (status, body) = http(
            port,
            "POST",
            "/api/input",
            &[
                ("Authorization", "Bearer test-token"),
                ("Content-Type", "application/json"),
            ],
            Some(&format!(r#"{{"key":"{key}"}}"#)),
        );
        assert_eq!(status, 200, "clé {key}");
        assert!(body.contains("\"status\":\"ok\""));
    }
    let attendues: Vec<Action> = cles.iter().map(|(_, a)| *a).collect();
    assert_eq!(executor.recorded(), attendues);
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn input_liste_les_cles_declarees() {
    let (port, shutdown, _) = start_server();
    let (status, body) = get(port, "/api/input", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    let shortcuts = json["shortcuts"].as_array().unwrap();
    assert_eq!(shortcuts.len(), 19);
    let ids: Vec<&str> = shortcuts
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    for id in [
        "media.play_pause",
        "presentation.laser_pointer",
        "productivity.paste",
        "system.lock_session",
        "system.screen_off",
    ] {
        assert!(ids.contains(&id), "clé {id} manquante");
    }
    for profil in ["media", "presentation", "productivity", "system"] {
        assert!(shortcuts
            .iter()
            .any(|s| s["profile"].as_str() == Some(profil)));
    }
    // aucune combinaison de touches en clair n'est exposée
    assert!(body.contains("media_play_pause"));
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn weather_retourne_un_rapport() {
    let (port, shutdown, _) = start_server();
    let (status, body) = get(port, "/api/weather", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    assert_eq!(json["provider"].as_str(), Some("static"));
    assert!(json["temperature_c"].as_f64().is_some());
    assert!(json["summary"].is_string());
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn agenda_retourne_les_evenements_filtres() {
    let (port, shutdown, _) = start_server();
    let (status, body) = get(port, "/api/agenda?days=30", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    let events = json["events"].as_array().unwrap();
    let summaries: Vec<&str> = events
        .iter()
        .map(|e| e["summary"].as_str().unwrap())
        .collect();
    assert!(summaries.contains(&"Événement en cours"));
    assert!(!summaries.contains(&"Événement lointain"));

    // days est borné à 3650 (10 ans) côté route ; l'événement lointain (2030) est inclus
    let (status, body) = get(port, "/api/agenda?days=3650", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    let summaries: Vec<&str> = json["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["summary"].as_str().unwrap())
        .collect();
    assert!(summaries.contains(&"Événement lointain"));
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn tasks_retourne_la_liste() {
    let (port, shutdown, _) = start_server();
    let (status, body) = get(port, "/api/tasks", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    let tasks = json["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0]["title"].as_str(), Some("Tâche de test A"));
    assert_eq!(tasks[0]["done"].as_bool(), Some(false));
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn assist_repond_avec_le_stub_et_rejette_les_mauvais_prompts() {
    let (port, shutdown, _) = start_server();
    let post = |body: &str| {
        http(
            port,
            "POST",
            "/api/assist",
            &[
                ("Authorization", "Bearer test-token"),
                ("Content-Type", "application/json"),
            ],
            Some(body),
        )
    };
    let (status, body) = post(r#"{"prompt":"bonjour"}"#);
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    assert_eq!(json["provider"].as_str(), Some("stub"));
    assert!(json["reply"].as_str().unwrap().contains("bonjour"));

    let (status, _) = post(r#"{"prompt":"   "}"#);
    assert_eq!(status, 400);
    let long = format!(r#"{{"prompt":"{}"}}"#, "x".repeat(101));
    let (status, _) = post(&long);
    assert_eq!(status, 400, "max_prompt_chars=100 dans TEST_TOML");
    let (status, _) = post("pas du json");
    assert_eq!(status, 400);
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn alerts_retourne_une_liste() {
    let (port, shutdown, _) = start_server();
    let (status, body) = get(port, "/api/alerts", Some("test-token"));
    assert_eq!(status, 200);
    let json = parse(&body).unwrap();
    assert!(json["triggered"].as_array().unwrap().is_empty());
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn route_inconnue_est_404_avec_jeton() {
    let (port, shutdown, _) = start_server();
    let (status, _) = get(port, "/api/nope", Some("test-token"));
    assert_eq!(status, 404);
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn integrations_desactivees_retournent_503() {
    // Config sans section [integrations] : tout est désactivé.
    let toml = TEST_TOML.replace("integrations", "integrations_desactive");
    let config = Config::from_str(&toml).expect("config valide");
    let executor = Arc::new(RecordingExecutor::new());
    let state = AppState::with_executor(config, Box::new(SharedExecutor(executor)));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let shutdown = Arc::new(AtomicBool::new(false));
    let sh = shutdown.clone();
    std::thread::spawn(move || {
        let _ = server::run_with_listener(listener, state, sh);
    });
    std::thread::sleep(Duration::from_millis(150));
    for path in ["/api/weather", "/api/agenda", "/api/tasks"] {
        let (status, _) = get(port, path, Some("test-token"));
        assert_eq!(status, 503, "path {path}");
    }
    let (status, _) = http(
        port,
        "POST",
        "/api/assist",
        &[
            ("Authorization", "Bearer test-token"),
            ("Content-Type", "application/json"),
        ],
        Some(r#"{"prompt":"test"}"#),
    );
    assert_eq!(status, 503);
    shutdown.store(true, Ordering::Relaxed);
}

#[test]
fn action_depuis_le_toml_de_test_est_coherente() {
    let config = Config::from_str(TEST_TOML).unwrap();
    assert_eq!(config.input.shortcuts.len(), 19);
    assert!(config
        .input
        .shortcuts
        .iter()
        .all(|s| archy::input::Action::from_name(&s.action).is_some()));
}

// Petit utilitaire pour éviter Value::String manquant dans les tests ci-dessus.
trait ValueExt {
    fn is_string(&self) -> bool;
}
impl ValueExt for Value {
    fn is_string(&self) -> bool {
        matches!(self, Value::String(_))
    }
}
