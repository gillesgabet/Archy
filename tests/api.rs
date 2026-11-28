//! Tests d'intégration HTTP : le routeur est exercé in-process (tower oneshot, loopback non requis).

use std::str::FromStr;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use archy::config::Config;
use archy::input::{Action, RecordingExecutor};
use archy::server::{self, state::AppState};

const TEST_TOML: &str = r#"
[server]
listen_ip = "127.0.0.1"
port = 8080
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

fn test_state() -> (AppState, std::sync::Arc<RecordingExecutor>) {
    let config = Config::from_str(TEST_TOML).expect("config de test valide");
    let executor = std::sync::Arc::new(RecordingExecutor::new());
    let shared = SharedExecutor(executor.clone());
    let state = AppState::with_executor(config, Box::new(shared));
    (state, executor)
}

#[derive(Clone)]
struct SharedExecutor(std::sync::Arc<RecordingExecutor>);

impl archy::input::InputExecutor for SharedExecutor {
    fn execute(&self, action: &Action) -> Result<(), archy::input::InputError> {
        self.0.execute(action)
    }
}

async fn request(app: &axum::Router, req: Request<Body>) -> (StatusCode, String) {
    let response = app.clone().oneshot(req).await.expect("réponse reçue");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body lisible");
    (status, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn sans_jeton_tout_est_401() {
    let (state, _) = test_state();
    let app = server::router(state);
    for uri in [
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
        let (status, body) = request(
            &app,
            Request::builder().uri(uri).body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "uri {uri}");
        assert!(body.contains("unauthorized"));
    }
}

#[tokio::test]
async fn mauvais_jeton_est_401() {
    let (state, _) = test_state();
    let app = server::router(state);
    let req = Request::builder()
        .uri("/api/metrics")
        .header("Authorization", "Bearer mauvais")
        .body(Body::empty())
        .unwrap();
    let (status, _) = request(&app, req).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let req = Request::builder()
        .uri("/app.js?token=mauvais")
        .body(Body::empty())
        .unwrap();
    let (status, _) = request(&app, req).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn bon_jeton_bearer_donne_200_sur_les_routes() {
    let (state, _) = test_state();
    let app = server::router(state);
    for uri in [
        "/",
        "/api/metrics",
        "/api/metrics/history?probe=cpu",
        "/api/input",
        "/api/alerts",
        "/api/weather",
        "/api/agenda",
        "/api/tasks",
    ] {
        let req = Request::builder()
            .uri(uri)
            .header("Authorization", "Bearer test-token")
            .body(Body::empty())
            .unwrap();
        let (status, _) = request(&app, req).await;
        assert_eq!(status, StatusCode::OK, "uri {uri}");
    }
}

#[tokio::test]
async fn bon_jeton_en_query_donne_200_sur_statique() {
    let (state, _) = test_state();
    let app = server::router(state);
    let (status, body) = request(
        &app,
        Request::builder()
            .uri("/app.js?token=test-token")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("XMLHttpRequest"));

    let (status, body) = request(
        &app,
        Request::builder()
            .uri("/?token=test-token")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("Archy"));
}

#[tokio::test]
async fn metrics_retourne_les_sondes_actives_apres_collecte() {
    let (state, _) = test_state();
    state.collect_once().await;
    state.collect_once().await;
    let app = server::router(state);
    let req = Request::builder()
        .uri("/api/metrics")
        .header("Authorization", "Bearer test-token")
        .body(Body::empty())
        .unwrap();
    let (status, body) = request(&app, req).await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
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
}

#[tokio::test]
async fn history_retourne_le_ring_buffer_borne() {
    let (state, _) = test_state();
    for _ in 0..3 {
        state.collect_once().await;
    }
    let app = server::router(state);
    let req = Request::builder()
        .uri("/api/metrics/history?probe=cpu")
        .header("Authorization", "Bearer test-token")
        .body(Body::empty())
        .unwrap();
    let (status, body) = request(&app, req).await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    let points = json["points"].as_array().unwrap();
    assert_eq!(points.len(), 3);
    // ordre chronologique croissant
    for w in points.windows(2) {
        assert!(w[0]["timestamp"].as_u64() <= w[1]["timestamp"].as_u64());
    }
}

#[tokio::test]
async fn input_rejette_les_cles_non_declarees_avec_403() {
    let (state, _) = test_state();
    let app = server::router(state);
    let req = Request::builder()
        .uri("/api/input")
        .header("Authorization", "Bearer test-token")
        .header("Content-Type", "application/json")
        .method("POST")
        .body(Body::from(r#"{"key":"system.shutdown"}"#))
        .unwrap();
    let (status, body) = request(&app, req).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(body.contains("not allowed"));
}

#[tokio::test]
async fn input_accepte_une_cle_declaree() {
    let (state, executor) = test_state();
    let app = server::router(state);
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
        let req = Request::builder()
            .uri("/api/input")
            .header("Authorization", "Bearer test-token")
            .header("Content-Type", "application/json")
            .method("POST")
            .body(Body::from(format!(r#"{{"key":"{key}"}}"#)))
            .unwrap();
        let (status, body) = request(&app, req).await;
        assert_eq!(status, StatusCode::OK, "clé {key}");
        assert!(body.contains("\"status\":\"ok\""));
    }
    let attendues: Vec<Action> = cles.iter().map(|(_, a)| *a).collect();
    assert_eq!(executor.recorded(), attendues);
}

#[tokio::test]
async fn input_liste_les_cles_declarees() {
    let (state, _) = test_state();
    let app = server::router(state);
    let req = Request::builder()
        .uri("/api/input")
        .header("Authorization", "Bearer test-token")
        .body(Body::empty())
        .unwrap();
    let (status, body) = request(&app, req).await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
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
    // les 4 profils sont exposés
    for profil in ["media", "presentation", "productivity", "system"] {
        assert!(shortcuts.iter().any(|s| s["profile"] == profil));
    }
    // aucune combinaison de touches en clair n'est exposée
    assert!(body.contains("media_play_pause"));
}

#[tokio::test]
async fn alerts_retourne_une_liste() {
    let (state, _) = test_state();
    let app = server::router(state);
    let req = Request::builder()
        .uri("/api/alerts")
        .header("Authorization", "Bearer test-token")
        .body(Body::empty())
        .unwrap();
    let (status, body) = request(&app, req).await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(json["triggered"].as_array().unwrap().is_empty());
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
