//! Structures de configuration (POCO, sans serde) — remplies depuis `crate::toml`.

#[derive(Debug, Clone)]
pub struct Config {
    pub server: ServerConfig,
    pub collector: CollectorConfig,
    pub modules: ModulesConfig,
    pub input: InputConfig,
    pub alerts: Vec<AlertConfig>,
    pub integrations: IntegrationsConfig,
}

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub listen_ip: String,
    pub port: u16,
    pub token: String,
    pub web_dir: String,
}

#[derive(Debug, Clone)]
pub struct CollectorConfig {
    pub interval_secs: u64,
    pub ring_buffer_hours: u64,
}

#[derive(Debug, Clone)]
pub struct ModulesConfig {
    pub cpu: bool,
    pub ram: bool,
    pub gpu: bool,
    pub disk: bool,
    pub temperature: bool,
    pub network: bool,
    pub battery: bool,
    pub process: bool,
}

impl Default for ModulesConfig {
    fn default() -> Self {
        ModulesConfig {
            cpu: true,
            ram: true,
            gpu: true,
            disk: true,
            temperature: true,
            network: true,
            battery: true,
            process: true,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct InputConfig {
    pub shortcuts: Vec<ShortcutConfig>,
}

#[derive(Debug, Clone)]
pub struct ShortcutConfig {
    pub id: String,
    pub profile: String,
    pub action: String,
}

#[derive(Debug, Clone)]
pub struct AlertConfig {
    pub metric: String,
    pub gt: f64,
    pub for_secs: u64,
    pub notify: bool,
    pub shortcut: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct IntegrationsConfig {
    pub weather: WeatherCfg,
    pub agenda: AgendaCfg,
    pub tasks: TasksCfg,
    pub assistant: AssistantCfg,
}

#[derive(Debug, Clone)]
pub struct WeatherCfg {
    pub enabled: bool,
    pub provider: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

impl Default for WeatherCfg {
    fn default() -> Self {
        WeatherCfg {
            enabled: false,
            provider: "open-meteo".to_string(),
            latitude: None,
            longitude: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AgendaCfg {
    pub enabled: bool,
    pub ics_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TasksCfg {
    pub enabled: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AssistantCfg {
    pub enabled: bool,
    pub provider: String,
    pub endpoint: Option<String>,
    pub model: Option<String>,
    /// Nom de la variable d'environnement contenant la clé API (jamais la clé elle-même).
    pub api_key_env: Option<String>,
    pub max_prompt_chars: usize,
    pub timeout_secs: u64,
}

impl Default for AssistantCfg {
    fn default() -> Self {
        AssistantCfg {
            enabled: false,
            provider: "stub".to_string(),
            endpoint: None,
            model: None,
            api_key_env: None,
            max_prompt_chars: 2000,
            timeout_secs: 30,
        }
    }
}
