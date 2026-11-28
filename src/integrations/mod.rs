//! Adaptateurs externes (météo, agenda, tâches, IA) : un trait commun, une source par fichier.
//! Aucune logique métier dans les adaptateurs.

pub mod agenda;
pub mod assistant;
pub mod tasks;
pub mod weather;

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use thiserror::Error;

use crate::config::IntegrationsConfig;

pub use agenda::{AgendaEvent, AgendaProvider, IcsAgendaProvider};
pub use assistant::{AssistantProvider, HttpAssistant, StubAssistant};
pub use tasks::{Task, TasksProvider, TomlTasksProvider};
pub use weather::{OpenMeteoProvider, StaticWeatherProvider, WeatherProvider, WeatherReport};

/// Future boxée Send, pour des traits dyn-compatibles sans dépendance externe.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Error)]
pub enum IntegrationError {
    #[error("intégration désactivée ou non configurée (clé API absente de l'environnement ?)")]
    NotConfigured,
    #[error("intégration '{0}' indisponible: {1}")]
    Unavailable(String, String),
    #[error("réponse invalide de '{0}': {1}")]
    InvalidResponse(String, String),
    #[error("lecture de {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
}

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
