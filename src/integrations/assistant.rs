use std::sync::Arc;
use std::time::Duration;

use crate::config::AssistantCfg;
use crate::http;
use crate::json::{arr, n, obj, parse, s, Value};

use super::IntegrationError;

pub trait AssistantProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn ask(&self, prompt: &str) -> Result<String, IntegrationError>;
}

/// Assistant local de démo/test : renvoie le prompt tronqué (aucun appel réseau).
pub struct StubAssistant;

impl AssistantProvider for StubAssistant {
    fn name(&self) -> &'static str {
        "stub"
    }

    fn ask(&self, prompt: &str) -> Result<String, IntegrationError> {
        Ok(format!(
            "[assistant stub] {}",
            prompt.chars().take(500).collect::<String>()
        ))
    }
}

/// Parse une réponse « chat completions » (fonction pure, testable hors réseau).
pub fn parse_chat_reply(body: &str) -> Result<String, IntegrationError> {
    let v = parse(body)
        .map_err(|e| IntegrationError::InvalidResponse("assistant".to_string(), e.to_string()))?;
    let choices = v.get("choices").and_then(Value::as_array).ok_or_else(|| {
        IntegrationError::InvalidResponse(
            "assistant".to_string(),
            "champ 'choices' absent".to_string(),
        )
    })?;
    choices
        .first()
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| {
            IntegrationError::InvalidResponse(
                "assistant".to_string(),
                "choices[0].message.content absent".to_string(),
            )
        })
}

/// Relais vers une API « chat completions » compatible OpenAI, via le client HTTP interne.
/// La clé est lue dans une variable d'environnement (jamais dans le TOML ni les logs).
pub struct HttpAssistant {
    endpoint: String,
    model: String,
    api_key: Option<String>,
    timeout: Duration,
}

impl HttpAssistant {
    pub fn new(endpoint: &str, model: &str, api_key_env: &str, timeout: Duration) -> Self {
        let api_key = std::env::var(api_key_env)
            .ok()
            .filter(|k| !k.trim().is_empty());
        if api_key.is_none() {
            crate::log_warn!("env={api_key_env} clé API assistant absente de l'environnement");
        }
        HttpAssistant {
            endpoint: endpoint.to_string(),
            model: model.to_string(),
            api_key,
            timeout,
        }
    }
}

impl AssistantProvider for HttpAssistant {
    fn name(&self) -> &'static str {
        "openai-compatible"
    }

    fn ask(&self, prompt: &str) -> Result<String, IntegrationError> {
        let Some(key) = &self.api_key else {
            return Err(IntegrationError::NotConfigured);
        };
        let body = obj(vec![
            ("model", s(&self.model)),
            (
                "messages",
                arr(vec![obj(vec![("role", s("user")), ("content", s(prompt))])]),
            ),
            ("max_tokens", n(512.0)),
        ])
        .to_string();
        let response = http::http_request(
            "POST",
            &self.endpoint,
            &[
                ("Content-Type", "application/json"),
                ("Authorization", &format!("Bearer {key}")),
            ],
            Some(&body),
            self.timeout,
        )
        .map_err(|e| IntegrationError::Unavailable(self.name().to_string(), e.to_string()))?;
        parse_chat_reply(&response)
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

    #[test]
    fn stub_assistant_renvoie_le_prompt() {
        let reply = StubAssistant.ask("bonjour").expect("réponse");
        assert!(reply.contains("bonjour"));
        assert!(reply.contains("stub"));
    }

    #[test]
    fn parse_chat_reply_valide() {
        let body = r#"{"choices":[{"message":{"content":"Salut !"}}]}"#;
        assert_eq!(parse_chat_reply(body).unwrap(), "Salut !");
    }

    #[test]
    fn parse_chat_reply_invalide() {
        assert!(matches!(
            parse_chat_reply(r#"{"choices":[]}"#),
            Err(IntegrationError::InvalidResponse(_, _))
        ));
        assert!(matches!(
            parse_chat_reply("nope"),
            Err(IntegrationError::InvalidResponse(_, _))
        ));
    }

    #[test]
    fn http_assistant_sans_cle_est_non_configure() {
        let assistant = HttpAssistant::new(
            "https://example.invalid/v1/chat",
            "model",
            "ARCHY_TEST_MISSING_KEY",
            Duration::from_secs(1),
        );
        assert!(matches!(
            assistant.ask("test"),
            Err(IntegrationError::NotConfigured)
        ));
    }
}
