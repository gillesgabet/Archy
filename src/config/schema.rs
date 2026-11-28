use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    pub server: ServerConfig,
    pub collector: CollectorConfig,
    pub modules: ModulesConfig,
    pub input: InputConfig,
    #[serde(default)]
    pub alerts: Vec<AlertConfig>,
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
