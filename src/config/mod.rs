pub mod schema;

use std::collections::HashSet;
use std::fmt;
use std::net::IpAddr;
use std::path::Path;
use std::str::FromStr;

use crate::input::shortcut::Action;
use crate::toml::{self, Toml};

pub use schema::{
    AgendaCfg, AlertConfig, AssistantCfg, CollectorConfig, Config, InputConfig, IntegrationsConfig,
    ModulesConfig, ServerConfig, ShortcutConfig, TasksCfg, WeatherCfg,
};

#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    Io {
        path: String,
        source: String,
    },
    Toml(String),
    MissingField(String),
    BadType {
        field: String,
        attendu: String,
    },
    ListenIp(String),
    Port(u16),
    EmptyToken,
    Interval(u64),
    RingBufferHours(u64),
    UnknownAction {
        id: String,
        action: String,
    },
    DuplicateOrEmptyId(String),
    EmptyProfile(String),
    EmptyAlertMetric,
    AlertForSecs {
        metric: String,
    },
    AlertGtNotFinite(String),
    AlertUnknownShortcut {
        metric: String,
        shortcut: String,
    },
    UnknownProvider {
        integration: String,
        provider: String,
    },
    MissingParam {
        integration: String,
        param: String,
    },
    InvalidParam {
        integration: String,
        param: String,
        reason: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io { path, source } => {
                write!(f, "lecture du fichier de configuration {path}: {source}")
            }
            ConfigError::Toml(m) => write!(f, "TOML invalide: {m}"),
            ConfigError::MissingField(m) => write!(f, "champ requis manquant: {m}"),
            ConfigError::BadType { field, attendu } => {
                write!(f, "champ '{field}': type attendu {attendu}")
            }
            ConfigError::ListenIp(ip) => write!(
                f,
                "IP d'écoute invalide ou wildcard interdite (0.0.0.0 / ::): {ip}"
            ),
            ConfigError::Port(p) => write!(f, "port invalide: {p}"),
            ConfigError::EmptyToken => write!(f, "jeton d'authentification vide"),
            ConfigError::Interval(v) => write!(f, "interval_secs doit être >= 1 (valeur: {v})"),
            ConfigError::RingBufferHours(v) => {
                write!(f, "ring_buffer_hours doit être >= 1 (valeur: {v})")
            }
            ConfigError::UnknownAction { id, action } => {
                write!(f, "raccourci '{id}': action inconnue '{action}'")
            }
            ConfigError::DuplicateOrEmptyId(id) => {
                write!(f, "raccourci '{id}': id vide ou doublon")
            }
            ConfigError::EmptyProfile(id) => write!(f, "raccourci '{id}': profil vide"),
            ConfigError::EmptyAlertMetric => write!(f, "alerte: metric vide"),
            ConfigError::AlertForSecs { metric } => {
                write!(f, "alerte sur '{metric}': for_secs doit être >= 1")
            }
            ConfigError::AlertGtNotFinite(m) => write!(f, "alerte sur '{m}': seuil gt non fini"),
            ConfigError::AlertUnknownShortcut { metric, shortcut } => {
                write!(f, "alerte sur '{metric}': raccourci '{shortcut}' non déclaré dans [input.shortcuts]")
            }
            ConfigError::UnknownProvider {
                integration,
                provider,
            } => {
                write!(
                    f,
                    "intégration '{integration}': fournisseur inconnu '{provider}'"
                )
            }
            ConfigError::MissingParam { integration, param } => {
                write!(
                    f,
                    "intégration '{integration}': paramètre '{param}' requis quand enabled=true"
                )
            }
            ConfigError::InvalidParam {
                integration,
                param,
                reason,
            } => {
                write!(
                    f,
                    "intégration '{integration}': paramètre '{param}' invalide ({reason})"
                )
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let content = std::fs::read_to_string(path).map_err(|e| ConfigError::Io {
            path: path.display().to_string(),
            source: e.to_string(),
        })?;
        content.parse()
    }
}

impl FromStr for Config {
    type Err = ConfigError;

    fn from_str(content: &str) -> Result<Self, ConfigError> {
        let root = toml::parse(content).map_err(|e| ConfigError::Toml(e.to_string()))?;
        let config = from_toml(&root)?;
        validate(&config)?;
        Ok(config)
    }
}

fn req_str(root: &Toml, path: &str) -> Result<String, ConfigError> {
    root.get(path)
        .and_then(Toml::as_str)
        .map(str::to_string)
        .ok_or_else(|| ConfigError::MissingField(path.to_string()))
}

fn opt_str(root: &Toml, path: &str) -> Option<String> {
    root.get(path).and_then(Toml::as_str).map(str::to_string)
}

fn req_int(root: &Toml, path: &str) -> Result<i64, ConfigError> {
    root.get(path)
        .and_then(Toml::as_int)
        .ok_or_else(|| ConfigError::MissingField(path.to_string()))
}

fn req_u64(root: &Toml, path: &str) -> Result<u64, ConfigError> {
    let v = req_int(root, path)?;
    u64::try_from(v).map_err(|_| ConfigError::BadType {
        field: path.to_string(),
        attendu: "entier positif".to_string(),
    })
}

fn bool_or(root: &Toml, path: &str, default: bool) -> Result<bool, ConfigError> {
    match root.get(path) {
        Some(t) => t.as_bool().ok_or_else(|| ConfigError::BadType {
            field: path.to_string(),
            attendu: "booléen".to_string(),
        }),
        None => Ok(default),
    }
}

fn from_toml(root: &Toml) -> Result<Config, ConfigError> {
    let server = ServerConfig {
        listen_ip: req_str(root, "server.listen_ip")?,
        port: u16::try_from(req_int(root, "server.port")?).map_err(|_| ConfigError::BadType {
            field: "server.port".to_string(),
            attendu: "entier 1-65535".to_string(),
        })?,
        token: req_str(root, "server.token")?,
        web_dir: opt_str(root, "server.web_dir").unwrap_or_else(|| "web".to_string()),
    };
    let collector = CollectorConfig {
        interval_secs: req_u64(root, "collector.interval_secs")?,
        ring_buffer_hours: match root.get("collector.ring_buffer_hours") {
            Some(t) => u64::try_from(t.as_int().ok_or_else(|| ConfigError::BadType {
                field: "collector.ring_buffer_hours".to_string(),
                attendu: "entier positif".to_string(),
            })?)
            .map_err(|_| ConfigError::BadType {
                field: "collector.ring_buffer_hours".to_string(),
                attendu: "entier positif".to_string(),
            })?,
            None => 24,
        },
    };
    let modules = ModulesConfig {
        cpu: bool_or(root, "modules.cpu", true)?,
        ram: bool_or(root, "modules.ram", true)?,
        gpu: bool_or(root, "modules.gpu", true)?,
        disk: bool_or(root, "modules.disk", true)?,
        temperature: bool_or(root, "modules.temperature", true)?,
        network: bool_or(root, "modules.network", true)?,
        battery: bool_or(root, "modules.battery", true)?,
        process: bool_or(root, "modules.process", true)?,
    };
    let mut shortcuts = Vec::new();
    if let Some(Toml::Array(items)) = root.get("input.shortcuts") {
        for item in items {
            shortcuts.push(ShortcutConfig {
                id: item
                    .get("id")
                    .and_then(Toml::as_str)
                    .ok_or_else(|| ConfigError::MissingField("input.shortcuts[].id".to_string()))?
                    .to_string(),
                profile: item
                    .get("profile")
                    .and_then(Toml::as_str)
                    .ok_or_else(|| {
                        ConfigError::MissingField("input.shortcuts[].profile".to_string())
                    })?
                    .to_string(),
                action: item
                    .get("action")
                    .and_then(Toml::as_str)
                    .ok_or_else(|| {
                        ConfigError::MissingField("input.shortcuts[].action".to_string())
                    })?
                    .to_string(),
            });
        }
    }
    let mut alerts = Vec::new();
    if let Some(Toml::Array(items)) = root.get("alerts") {
        for item in items {
            alerts.push(AlertConfig {
                metric: item
                    .get("metric")
                    .and_then(Toml::as_str)
                    .ok_or_else(|| ConfigError::MissingField("alerts[].metric".to_string()))?
                    .to_string(),
                gt: item
                    .get("gt")
                    .and_then(Toml::as_float)
                    .ok_or_else(|| ConfigError::MissingField("alerts[].gt".to_string()))?,
                for_secs: u64::try_from(
                    item.get("for_secs").and_then(Toml::as_int).ok_or_else(|| {
                        ConfigError::MissingField("alerts[].for_secs".to_string())
                    })?,
                )
                .map_err(|_| ConfigError::BadType {
                    field: "alerts[].for_secs".to_string(),
                    attendu: "entier positif".to_string(),
                })?,
                notify: item.get("notify").and_then(Toml::as_bool).unwrap_or(false),
                shortcut: item
                    .get("shortcut")
                    .and_then(Toml::as_str)
                    .map(str::to_string),
            });
        }
    }
    let weather = {
        let w = root.get("integrations.weather");
        WeatherCfg {
            enabled: w
                .map(|t| bool_or(t, "enabled", false))
                .transpose()?
                .unwrap_or(false),
            provider: w
                .and_then(|t| opt_str(t, "provider"))
                .unwrap_or_else(|| "open-meteo".to_string()),
            latitude: w.and_then(|t| t.get("latitude")).and_then(Toml::as_float),
            longitude: w.and_then(|t| t.get("longitude")).and_then(Toml::as_float),
        }
    };
    let agenda = {
        let a = root.get("integrations.agenda");
        AgendaCfg {
            enabled: a
                .map(|t| bool_or(t, "enabled", false))
                .transpose()?
                .unwrap_or(false),
            ics_path: a.and_then(|t| opt_str(t, "ics_path")),
        }
    };
    let tasks = {
        let t = root.get("integrations.tasks");
        TasksCfg {
            enabled: t
                .map(|x| bool_or(x, "enabled", false))
                .transpose()?
                .unwrap_or(false),
            path: t.and_then(|x| opt_str(x, "path")),
        }
    };
    let assistant = {
        let a = root.get("integrations.assistant");
        AssistantCfg {
            enabled: a
                .map(|t| bool_or(t, "enabled", false))
                .transpose()?
                .unwrap_or(false),
            provider: a
                .and_then(|t| opt_str(t, "provider"))
                .unwrap_or_else(|| "stub".to_string()),
            endpoint: a.and_then(|t| opt_str(t, "endpoint")),
            model: a.and_then(|t| opt_str(t, "model")),
            api_key_env: a.and_then(|t| opt_str(t, "api_key_env")),
            max_prompt_chars: a
                .and_then(|t| t.get("max_prompt_chars"))
                .and_then(Toml::as_int)
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or(2000),
            timeout_secs: a
                .and_then(|t| t.get("timeout_secs"))
                .and_then(Toml::as_int)
                .and_then(|v| u64::try_from(v).ok())
                .unwrap_or(30),
        }
    };
    Ok(Config {
        server,
        collector,
        modules,
        input: InputConfig { shortcuts },
        alerts,
        integrations: IntegrationsConfig {
            weather,
            agenda,
            tasks,
            assistant,
        },
    })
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

fn validate_integrations(config: &IntegrationsConfig) -> Result<(), ConfigError> {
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
        let config = Config::from_str(BASE).expect("valide");
        assert!(!config.integrations.weather.enabled);
        assert!(!config.integrations.assistant.enabled);
    }

    #[test]
    fn default_toml_du_depot_est_valide() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config/default.toml");
        let config = Config::load(Path::new(path)).expect("config/default.toml doit être valide");
        assert_eq!(config.input.shortcuts.len(), 19);
        assert!(config.integrations.weather.enabled);
    }
}
