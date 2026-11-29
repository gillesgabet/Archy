//! Adaptateurs externes (météo, agenda, tâches, IA) : un trait commun, une source par fichier.
//! Aucune logique métier dans les adaptateurs. 0 dépendance : HTTP via `crate::http`.

pub mod agenda;
pub mod assistant;
pub mod tasks;
pub mod weather;

use std::fmt;
use std::sync::Arc;

use crate::config::IntegrationsConfig;

pub use agenda::{AgendaEvent, AgendaProvider, IcsAgendaProvider};
pub use assistant::{AssistantProvider, HttpAssistant, StubAssistant};
pub use tasks::{Task, TasksProvider, TomlTasksProvider};
pub use weather::{OpenMeteoProvider, StaticWeatherProvider, WeatherProvider, WeatherReport};

#[derive(Debug, Clone, PartialEq)]
pub enum IntegrationError {
    NotConfigured,
    Unavailable(String, String),
    InvalidResponse(String, String),
    Io { path: String, source: String },
}

impl fmt::Display for IntegrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IntegrationError::NotConfigured => write!(
                f,
                "intégration désactivée ou non configurée (clé API absente de l'environnement ?)"
            ),
            IntegrationError::Unavailable(a, b) => write!(f, "intégration '{a}' indisponible: {b}"),
            IntegrationError::InvalidResponse(a, b) => write!(f, "réponse invalide de '{a}': {b}"),
            IntegrationError::Io { path, source } => write!(f, "lecture de {path}: {source}"),
        }
    }
}

impl std::error::Error for IntegrationError {}

/// Registre des intégrations actives, construit depuis `[integrations]`.
#[derive(Clone, Default)]
pub struct Integrations {
    pub weather: Option<Arc<dyn WeatherProvider>>,
    pub agenda: Option<Arc<dyn AgendaProvider>>,
    pub tasks: Option<Arc<dyn TasksProvider>>,
    pub assistant: Option<Arc<dyn AssistantProvider>>,
}

pub fn build_integrations(config: &IntegrationsConfig) -> Integrations {
    Integrations {
        weather: weather::build_weather(&config.weather),
        agenda: agenda::build_agenda(&config.agenda),
        tasks: tasks::build_tasks(&config.tasks),
        assistant: assistant::build_assistant(&config.assistant),
    }
}
