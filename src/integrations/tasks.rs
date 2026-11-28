use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::config::TasksCfg;

use super::{BoxFuture, IntegrationError};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub title: String,
    #[serde(default)]
    pub done: bool,
    pub due: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TasksFile {
    #[serde(default)]
    tasks: Vec<Task>,
}

pub trait TasksProvider: Send + Sync {
    fn list(&self) -> BoxFuture<'_, Result<Vec<Task>, IntegrationError>>;
}

/// Tâches locales : fichier TOML relu à chaque requête (lecture seule).
pub struct TomlTasksProvider {
    path: PathBuf,
}

impl TomlTasksProvider {
    pub fn new(path: PathBuf) -> Self {
        TomlTasksProvider { path }
    }
}

impl TasksProvider for TomlTasksProvider {
    fn list(&self) -> BoxFuture<'_, Result<Vec<Task>, IntegrationError>> {
        let path = self.path.clone();
        Box::pin(async move {
            let content =
                tokio::fs::read_to_string(&path)
                    .await
                    .map_err(|source| IntegrationError::Io {
                        path: path.display().to_string(),
                        source,
                    })?;
            let parsed: TasksFile = toml::from_str(&content).map_err(|e| {
                IntegrationError::InvalidResponse(path.display().to_string(), e.to_string())
            })?;
            Ok(parsed.tasks)
        })
    }
}

pub fn build_tasks(cfg: &TasksCfg) -> Option<Arc<dyn TasksProvider>> {
    if !cfg.enabled {
        return None;
    }
    cfg.path
        .as_ref()
        .map(|p| Arc::new(TomlTasksProvider::new(PathBuf::from(p))) as Arc<dyn TasksProvider>)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
[[tasks]]
title = "Courses"
done = false
due = "2026-11-30"

[[tasks]]
title = "Appeler le plombier"
done = true
"#;

    #[test]
    fn parse_tasks_toml() {
        let parsed: TasksFile = toml::from_str(SAMPLE).expect("parse OK");
        assert_eq!(parsed.tasks.len(), 2);
        assert_eq!(parsed.tasks[0].title, "Courses");
        assert!(!parsed.tasks[0].done);
        assert_eq!(parsed.tasks[0].due.as_deref(), Some("2026-11-30"));
        assert!(parsed.tasks[1].done);
        assert!(parsed.tasks[1].due.is_none());
    }

    #[tokio::test]
    async fn tasks_provider_lit_un_fichier() {
        let dir = std::env::temp_dir().join(format!("archy-tasks-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = dir.join("tasks.toml");
        tokio::fs::write(&path, SAMPLE).await.unwrap();
        let provider = TomlTasksProvider::new(path);
        let tasks = provider.list().await.expect("lecture OK");
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].title, "Courses");
    }
}
