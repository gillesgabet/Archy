use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub collector: CollectorConfig,
    pub modules: ModulesConfig,
    pub input: InputConfig,
    #[serde(default)]
    pub alerts: Vec<AlertConfig>,
    #[serde(default)]
    pub integrations: IntegrationsConfig,
}

/// Section `[integrations]` : chaque source est désactivée par défaut.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct IntegrationsConfig {
    #[serde(default)]
    pub weather: WeatherCfg,
    #[serde(default)]
    pub agenda: AgendaCfg,
    #[serde(default)]
    pub tasks: TasksCfg,
    #[serde(default)]
    pub assistant: AssistantCfg,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WeatherCfg {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_weather_provider")]
    pub provider: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
}

impl Default for WeatherCfg {
    fn default() -> Self {
        WeatherCfg {
            enabled: false,
            provider: default_weather_provider(),
            latitude: None,
            longitude: None,
        }
    }
}

fn default_weather_provider() -> String {
    "open-meteo".to_string()
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AgendaCfg {
    #[serde(default)]
    pub enabled: bool,
    pub ics_path: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TasksCfg {
    #[serde(default)]
    pub enabled: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssistantCfg {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_assistant_provider")]
    pub provider: String,
    pub endpoint: Option<String>,
    pub model: Option<String>,
    /// Nom de la variable d'environnement contenant la clé API (jamais la clé elle-même).
    pub api_key_env: Option<String>,
    #[serde(default = "default_max_prompt_chars")]
    pub max_prompt_chars: usize,
    #[serde(default = "default_assistant_timeout")]
    pub timeout_secs: u64,
}

impl Default for AssistantCfg {
    fn default() -> Self {
        AssistantCfg {
            enabled: false,
            provider: default_assistant_provider(),
            endpoint: None,
            model: None,
            api_key_env: None,
            max_prompt_chars: default_max_prompt_chars(),
            timeout_secs: default_assistant_timeout(),
        }
    }
}

fn default_assistant_provider() -> String {
    "stub".to_string()
}

fn default_max_prompt_chars() -> usize {
    2000
}

fn default_assistant_timeout() -> u64 {
    30
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    pub listen_ip: String,
    pub port: u16,
    pub token: String,
    #[serde(default = "default_web_dir")]
    pub web_dir: String,
}

fn default_web_dir() -> String {
    "web".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct CollectorConfig {
    pub interval_secs: u64,
    #[serde(default = "default_ring_buffer_hours")]
    pub ring_buffer_hours: u64,
}

fn default_ring_buffer_hours() -> u64 {
    24
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModulesConfig {
    #[serde(default = "default_true")]
    pub cpu: bool,
    #[serde(default = "default_true")]
    pub ram: bool,
    #[serde(default = "default_true")]
    pub gpu: bool,
    #[serde(default = "default_true")]
    pub disk: bool,
    #[serde(default = "default_true")]
    pub temperature: bool,
    #[serde(default = "default_true")]
    pub network: bool,
    #[serde(default = "default_true")]
    pub battery: bool,
    #[serde(default = "default_true")]
    pub process: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct InputConfig {
    #[serde(default)]
    pub shortcuts: Vec<ShortcutConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShortcutConfig {
    pub id: String,
    pub profile: String,
    pub action: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AlertConfig {
    pub metric: String,
    pub gt: f64,
    pub for_secs: u64,
    #[serde(default)]
    pub notify: bool,
    pub shortcut: Option<String>,
}
