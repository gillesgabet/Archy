use std::path::PathBuf;
use std::sync::Arc;

use crate::config::TasksCfg;
use crate::json::{b, obj, s, Value};
use crate::toml::{self, Toml};

use super::IntegrationError;

#[derive(Debug, Clone, PartialEq)]
pub struct Task {
    pub title: String,
    pub done: bool,
    pub due: Option<String>,
}

impl Task {
    pub fn to_json(&self) -> Value {
        obj(vec![
            ("title", s(&self.title)),
            ("done", b(self.done)),
            (
                "due",
                self.due.as_ref().map(|d| s(d)).unwrap_or(Value::Null),
            ),
        ])
    }
}

pub trait TasksProvider: Send + Sync {
    fn list(&self) -> Result<Vec<Task>, IntegrationError>;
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

pub fn parse_tasks(content: &str, source: &str) -> Result<Vec<Task>, IntegrationError> {
    let root = toml::parse(content)
        .map_err(|e| IntegrationError::InvalidResponse(source.to_string(), e.to_string()))?;
    let mut tasks = Vec::new();
    if let Some(Toml::Array(items)) = root.get("tasks") {
        for item in items {
            let title = item.get("title").and_then(Toml::as_str).ok_or_else(|| {
                IntegrationError::InvalidResponse(
                    source.to_string(),
                    "tasks[].title absent".to_string(),
                )
            })?;
            tasks.push(Task {
                title: title.to_string(),
                done: item.get("done").and_then(Toml::as_bool).unwrap_or(false),
                due: item.get("due").and_then(Toml::as_str).map(str::to_string),
            });
        }
    }
    Ok(tasks)
}

impl TasksProvider for TomlTasksProvider {
    fn list(&self) -> Result<Vec<Task>, IntegrationError> {
        let content = std::fs::read_to_string(&self.path).map_err(|e| IntegrationError::Io {
            path: self.path.display().to_string(),
            source: e.to_string(),
        })?;
        parse_tasks(&content, &self.path.display().to_string())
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
        let tasks = parse_tasks(SAMPLE, "test").expect("parse OK");
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].title, "Courses");
        assert!(!tasks[0].done);
        assert_eq!(tasks[0].due.as_deref(), Some("2026-11-30"));
        assert!(tasks[1].done);
        assert!(tasks[1].due.is_none());
    }

    #[test]
    fn tasks_provider_lit_un_fichier() {
        let dir = std::env::temp_dir().join(format!("archy-tasks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tasks.toml");
        std::fs::write(&path, SAMPLE).unwrap();
        let provider = TomlTasksProvider::new(path);
        let tasks = provider.list().expect("lecture OK");
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].title, "Courses");
    }
}
