pub mod schema;

use std::collections::HashSet;
use std::net::IpAddr;
use std::path::Path;

use thiserror::Error;

use crate::input::shortcut::Action;

pub use schema::{
    AgendaCfg, AlertConfig, AssistantCfg, CollectorConfig, Config, InputConfig, IntegrationsConfig,
    ModulesConfig, ServerConfig, ShortcutConfig, TasksCfg, WeatherCfg,
};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("lecture du fichier de configuration {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("TOML invalide: {0}")]
    Toml(#[from] toml::de::Error),
    #[error("IP d'écoute invalide ou wildcard interdite (0.0.0.0 / ::): {0}")]
    ListenIp(String),
    #[error("port invalide: {0}")]
    Port(u16),
    #[error("jeton d'authentification vide")]
    EmptyToken,
    #[error("interval_secs doit être >= 1 (valeur: {0})")]
    Interval(u64),
    #[error("ring_buffer_hours doit être >= 1 (valeur: {0})")]
    RingBufferHours(u64),
    #[error("raccourci '{id}': action inconnue '{action}'")]
    UnknownAction { id: String, action: String },
    #[error("raccourci '{0}': id vide ou doublon")]
    DuplicateOrEmptyId(String),
    #[error("raccourci '{0}': profil vide")]
    EmptyProfile(String),
    #[error("alerte: metric vide")]
    EmptyAlertMetric,
    #[error("alerte sur '{metric}': for_secs doit être >= 1")]
    AlertForSecs { metric: String },
    #[error("alerte sur '{0}': seuil gt non fini")]
    AlertGtNotFinite(String),
    #[error("alerte sur '{metric}': raccourci '{shortcut}' non déclaré dans [input.shortcuts]")]
    AlertUnknownShortcut { metric: String, shortcut: String },
    #[error("intégration '{integration}': fournisseur inconnu '{provider}'")]
    UnknownProvider {
        integration: String,
        provider: String,
    },
    #[error("intégration '{integration}': paramètre '{param}' requis quand enabled=true")]
    MissingParam { integration: String, param: String },
    #[error("intégration '{integration}': paramètre '{param}' invalide ({reason})")]
    InvalidParam {
        integration: String,
        param: String,
        reason: String,
    },
}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.display().to_string(),
            source,
        })?;
        content.parse()
    }
}

impl std::str::FromStr for Config {
    type Err = ConfigError;

    fn from_str(content: &str) -> Result<Self, ConfigError> {
        let config: Config = toml::from_str(content)?;
        validate(&config)?;
        Ok(config)
    }
}

pub fn validate(config: &Config) -> Result<(), ConfigError> {
    let ip: IpAddr = config
        .server
        .listen_ip
        .parse()
        .map_err(|_| ConfigError::ListenIp(config.server.listen_ip.clone()))?;
    if ip.is_unspecified() {
        return Err(ConfigError::ListenIp(config.server.listen_ip.clone()));
    }
    if config.server.port == 0 {
        return Err(ConfigError::Port(config.server.port));
    }
    if config.server.token.trim().is_empty() {
        return Err(ConfigError::EmptyToken);
    }
    if config.collector.interval_secs < 1 {
        return Err(ConfigError::Interval(config.collector.interval_secs));
    }
    if config.collector.ring_buffer_hours < 1 {
        return Err(ConfigError::RingBufferHours(
            config.collector.ring_buffer_hours,
        ));
    }
    let mut ids = HashSet::new();
    for sc in &config.input.shortcuts {
        if sc.id.trim().is_empty() || !ids.insert(sc.id.clone()) {
            return Err(ConfigError::DuplicateOrEmptyId(sc.id.clone()));
        }
        if sc.profile.trim().is_empty() {
            return Err(ConfigError::EmptyProfile(sc.id.clone()));
        }
        if Action::from_name(&sc.action).is_none() {
            return Err(ConfigError::UnknownAction {
                id: sc.id.clone(),
                action: sc.action.clone(),
            });
        }
    }
    for alert in &config.alerts {
        if alert.metric.trim().is_empty() {
            return Err(ConfigError::EmptyAlertMetric);
        }
        if alert.for_secs < 1 {
            return Err(ConfigError::AlertForSecs {
                metric: alert.metric.clone(),
            });
        }
        if !alert.gt.is_finite() {
            return Err(ConfigError::AlertGtNotFinite(alert.metric.clone()));
        }
        if let Some(shortcut) = &alert.shortcut {
            if !ids.contains(shortcut) {
                return Err(ConfigError::AlertUnknownShortcut {
                    metric: alert.metric.clone(),
                    shortcut: shortcut.clone(),
                });
            }
        }
    }
    validate_integrations(&config.integrations)?;
    Ok(())
}

fn validate_integrations(config: &schema::IntegrationsConfig) -> Result<(), ConfigError> {
    let w = &config.weather;
    if w.enabled {
        match w.provider.as_str() {
            "open-meteo" => {
                let (lat, lon) = match (w.latitude, w.longitude) {
                    (Some(lat), Some(lon)) => (lat, lon),
                    _ => {
                        return Err(ConfigError::MissingParam {
                            integration: "weather".to_string(),
                            param: "latitude/longitude".to_string(),
                        })
                    }
                };
                if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
                    return Err(ConfigError::InvalidParam {
                        integration: "weather".to_string(),
                        param: "latitude/longitude".to_string(),
                        reason: "hors plage".to_string(),
                    });
                }
            }
            "static" => {}
            other => {
                return Err(ConfigError::UnknownProvider {
                    integration: "weather".to_string(),
                    provider: other.to_string(),
                })
            }
        }
    }
    let a = &config.agenda;
    if a.enabled
        && a.ics_path
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        return Err(ConfigError::MissingParam {
            integration: "agenda".to_string(),
            param: "ics_path".to_string(),
        });
    }
    let t = &config.tasks;
    if t.enabled && t.path.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(ConfigError::MissingParam {
            integration: "tasks".to_string(),
            param: "path".to_string(),
        });
    }
    let s = &config.assistant;
    if s.enabled {
        match s.provider.as_str() {
            "stub" => {}
            "openai-compatible" => {
                for (param, value) in [("endpoint", &s.endpoint), ("api_key_env", &s.api_key_env)] {
                    if value.as_deref().map(str::trim).unwrap_or("").is_empty() {
                        return Err(ConfigError::MissingParam {
                            integration: "assistant".to_string(),
                            param: param.to_string(),
                        });
                    }
                }
            }
            other => {
                return Err(ConfigError::UnknownProvider {
                    integration: "assistant".to_string(),
                    provider: other.to_string(),
                })
            }
        }
        if s.max_prompt_chars < 1 {
            return Err(ConfigError::InvalidParam {
                integration: "assistant".to_string(),
                param: "max_prompt_chars".to_string(),
                reason: "doit être >= 1".to_string(),
            });
        }
        if s.timeout_secs < 1 {
            return Err(ConfigError::InvalidParam {
                integration: "assistant".to_string(),
                param: "timeout_secs".to_string(),
                reason: "doit être >= 1".to_string(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    const BASE: &str = r#"
[server]
listen_ip = "192.168.1.10"
port = 8080
token = "jeton-test"

[collector]
interval_secs = 2

[modules]

[input]
[[input.shortcuts]]
id = "media.play_pause"
profile = "media"
action = "media_play_pause"
"#;

    #[test]
    fn config_valide_est_acceptee() {
        assert!(Config::from_str(BASE).is_ok());
    }

    #[test]
    fn ip_wildcard_ipv4_rejetee() {
        let toml = BASE.replace("192.168.1.10", "0.0.0.0");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::ListenIp(_))
        ));
    }

    #[test]
    fn ip_wildcard_ipv6_rejetee() {
        let toml = BASE.replace("192.168.1.10", "::");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::ListenIp(_))
        ));
    }

    #[test]
    fn ip_invalide_rejetee() {
        let toml = BASE.replace("192.168.1.10", "pas-une-ip");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::ListenIp(_))
        ));
    }

    #[test]
    fn jeton_vide_rejete() {
        let toml = BASE.replace("jeton-test", "  ");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::EmptyToken)
        ));
    }

    #[test]
    fn port_zero_rejete() {
        let toml = BASE.replace("port = 8080", "port = 0");
        assert!(matches!(Config::from_str(&toml), Err(ConfigError::Port(0))));
    }

    #[test]
    fn action_inconnue_rejetee() {
        let toml = BASE.replace("media_play_pause", "executer_n_importe_quoi");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::UnknownAction { .. })
        ));
    }

    #[test]
    fn id_doublon_rejete() {
        let extra = r#"
[[input.shortcuts]]
id = "media.play_pause"
profile = "media"
action = "media_next"
"#;
        let toml = format!("{BASE}{extra}");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::DuplicateOrEmptyId(_))
        ));
    }

    #[test]
    fn alerte_avec_raccourci_inconnu_rejetee() {
        let extra = r#"
[[alerts]]
metric = "cpu"
gt = 90.0
for_secs = 300
shortcut = "system.shutdown"
"#;
        let toml = format!("{BASE}{extra}");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::AlertUnknownShortcut { .. })
        ));
    }

    #[test]
    fn integration_fournisseur_inconnu_rejete() {
        let extra = r#"
[integrations]
[integrations.weather]
enabled = true
provider = "magic-weather"
latitude = 48.85
longitude = 2.35
"#;
        let toml = format!("{BASE}{extra}");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::UnknownProvider { .. })
        ));
    }

    #[test]
    fn integration_open_meteo_sans_coordonnees_rejetee() {
        let extra = r#"
[integrations]
[integrations.weather]
enabled = true
provider = "open-meteo"
"#;
        let toml = format!("{BASE}{extra}");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::MissingParam { .. })
        ));
    }

    #[test]
    fn integration_assistant_http_sans_endpoint_rejete() {
        let extra = r#"
[integrations]
[integrations.assistant]
enabled = true
provider = "openai-compatible"
api_key_env = "ARCHY_ASSIST_API_KEY"
"#;
        let toml = format!("{BASE}{extra}");
        assert!(matches!(
            Config::from_str(&toml),
            Err(ConfigError::MissingParam { .. })
        ));
    }

    #[test]
    fn config_sans_integrations_est_valide_tout_desactive() {
        // BASE ne contient pas de section [integrations] : tout est désactivé par défaut.
        let config = Config::from_str(BASE).expect("valide");
        assert!(!config.integrations.weather.enabled);
        assert!(!config.integrations.assistant.enabled);
    }

    #[test]
    fn default_toml_du_depot_est_valide() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config/default.toml");
        let config = Config::load(Path::new(path)).expect("config/default.toml doit être valide");
        assert!(!config.input.shortcuts.is_empty());
    }
}
