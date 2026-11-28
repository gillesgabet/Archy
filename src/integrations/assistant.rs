use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;

use crate::config::AssistantCfg;

use super::{BoxFuture, IntegrationError};

pub trait AssistantProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn ask<'a>(&'a self, prompt: &'a str) -> BoxFuture<'a, Result<String, IntegrationError>>;
}

/// Assistant local de démo/test : renvoie le prompt tronqué (aucun appel réseau).
pub struct StubAssistant;

impl AssistantProvider for StubAssistant {
    fn name(&self) -> &'static str {
        "stub"
    }

    fn ask<'a>(&'a self, prompt: &'a str) -> BoxFuture<'a, Result<String, IntegrationError>> {
        let reply = format!(
            "[assistant stub] {}",
            prompt.chars().take(500).collect::<String>()
        );
        Box::pin(async move { Ok(reply) })
    }
}

#[derive(Debug, Deserialize)]
struct ChatReply {
    choices: Vec<ChatChoice>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct ChatMessage {
    content: String,
}

/// Parse une réponse "chat completions" (fonction pure, testable hors réseau).
pub fn parse_chat_reply(body: &str) -> Result<String, IntegrationError> {
    let parsed: ChatReply = serde_json::from_str(body)
        .map_err(|e| IntegrationError::InvalidResponse("assistant".to_string(), e.to_string()))?;
    parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .ok_or_else(|| {
            IntegrationError::InvalidResponse("assistant".to_string(), "choices vide".to_string())
        })
}

/// Relais vers une API « chat completions » compatible OpenAI.
/// La clé est lue dans une variable d'environnement (jamais dans le TOML ni les logs).
pub struct HttpAssistant {
    client: reqwest::Client,
    endpoint: String,
    model: String,
    api_key: Option<String>,
}

impl HttpAssistant {
    pub fn new(endpoint: &str, model: &str, api_key_env: &str, timeout: Duration) -> Self {
        let api_key = std::env::var(api_key_env)
            .ok()
            .filter(|k| !k.trim().is_empty());
        if api_key.is_none() {
            tracing::warn!(
                env = api_key_env,
                "clé API assistant absente de l'environnement"
            );
        }
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        HttpAssistant {
            client,
            endpoint: endpoint.to_string(),
            model: model.to_string(),
            api_key,
        }
    }
}

impl AssistantProvider for HttpAssistant {
    fn name(&self) -> &'static str {
        "openai-compatible"
    }

    fn ask<'a>(&'a self, prompt: &'a str) -> BoxFuture<'a, Result<String, IntegrationError>> {
        Box::pin(async move {
            let Some(key) = &self.api_key else {
                return Err(IntegrationError::NotConfigured);
            };
            let body = serde_json::json!({
                "model": self.model,
                "messages": [{ "role": "user", "content": prompt }],
                "max_tokens": 512,
            });
            let response = self
                .client
                .post(&self.endpoint)
                .bearer_auth(key)
                .json(&body)
                .send()
                .await
                .map_err(|e| IntegrationError::Unavailable(self.name().to_string(), e.to_string()))?
                .error_for_status()
                .map_err(|e| {
                    IntegrationError::Unavailable(self.name().to_string(), e.to_string())
                })?;
            let text = response.text().await.map_err(|e| {
                IntegrationError::Unavailable(self.name().to_string(), e.to_string())
            })?;
            parse_chat_reply(&text)
        })
    }
}

pub fn build_assistant(cfg: &AssistantCfg) -> Option<Arc<dyn AssistantProvider>> {
    if !cfg.enabled {
        return None;
    }
    match cfg.provider.as_str() {
        "stub" => Some(Arc::new(StubAssistant)),
        "openai-compatible" => {
            let endpoint = cfg.endpoint.as_deref()?;
            let model = cfg.model.as_deref().unwrap_or("mistral-small-latest");
            let api_key_env = cfg.api_key_env.as_deref().unwrap_or("ARCHY_ASSIST_API_KEY");
            Some(Arc::new(HttpAssistant::new(
                endpoint,
                model,
                api_key_env,
                Duration::from_secs(cfg.timeout_secs),
            )) as Arc<dyn AssistantProvider>)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stub_assistant_renvoie_le_prompt() {
        let reply = StubAssistant.ask("bonjour").await.expect("réponse");
        assert!(reply.contains("bonjour"));
        assert!(reply.contains("stub"));
    }

    #[test]
    fn parse_chat_reply_valide() {
        let body = r#"{"choices":[{"message":{"content":"Salut !"}}]}"#;
        assert_eq!(parse_chat_reply(body).unwrap(), "Salut !");
    }

    #[test]
    fn parse_chat_reply_choices_vide() {
        assert!(matches!(
            parse_chat_reply(r#"{"choices":[]}"#),
            Err(IntegrationError::InvalidResponse(_, _))
        ));
        assert!(matches!(
            parse_chat_reply("nope"),
            Err(IntegrationError::InvalidResponse(_, _))
        ));
    }

    #[tokio::test]
    async fn http_assistant_sans_cle_est_non_configure() {
        let assistant = HttpAssistant::new(
            "https://example.invalid/v1/chat",
            "model",
            "ARCHY_TEST_MISSING_KEY",
            Duration::from_secs(1),
        );
        assert!(matches!(
            assistant.ask("test").await,
            Err(IntegrationError::NotConfigured)
        ));
    }
}
