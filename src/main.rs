use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use archy::config::Config;
use archy::server::{self, state::AppState};

fn main() {
    archy::log::init_from_env();

    let config_path = parse_config_path();
    let config = match Config::load(&config_path) {
        Ok(config) => config,
        Err(e) => {
            archy::log_error!(
                "path={} error={e} configuration invalide, démarrage refusé",
                config_path.display()
            );
            std::process::exit(2);
        }
    };
    archy::log_info!(
        "path={} listen={}:{} configuration chargée",
        config_path.display(),
        config.server.listen_ip,
        config.server.port
    );

    let state = AppState::new(config);
    let shutdown = Arc::new(AtomicBool::new(false));
    if let Err(e) = server::run(state, shutdown) {
        archy::log_error!("error={e} arrêt du serveur");
        std::process::exit(1);
    }
}

fn parse_config_path() -> PathBuf {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" {
            if let Some(path) = args.next() {
                return PathBuf::from(path);
            }
        }
    }
    if let Ok(path) = std::env::var("ARCHY_CONFIG") {
        return PathBuf::from(path);
    }
    PathBuf::from("config/default.toml")
}
