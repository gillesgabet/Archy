use std::path::PathBuf;

use archy::config::Config;
use archy::server::{self, state::AppState};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config_path = parse_config_path();
    let config = match Config::load(&config_path) {
        Ok(config) => config,
        Err(e) => {
            tracing::error!(path = %config_path.display(), error = %e, "configuration invalide, démarrage refusé");
            std::process::exit(2);
        }
    };
    tracing::info!(
        path = %config_path.display(),
        listen = %format!("{}:{}", config.server.listen_ip, config.server.port),
        "configuration chargée"
    );

    let state = AppState::new(config);
    server::run(state).await.map_err(anyhow::Error::from)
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
