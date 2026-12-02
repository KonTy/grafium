//! Choosing which chat model serves one request, without changing Settings.
//!
//! Every AI feature (chat, writing analysis, authorship analysis) lists the same
//! options and resolves a choice the same way, so a model picked here behaves
//! identically wherever it is offered.

use serde::{Deserialize, Serialize};

use super::config::{AiConfig, AiMode, ProviderType};
use super::runtime_config;
use crate::error::{CoreError, Result};
use model_runtime::settings::RuntimeSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelChoiceKind {
    /// A model file run inside Grafium.
    Embedded,
    /// A model served by the connected Ollama / OpenAI-compatible / cloud endpoint.
    Server,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelChoice {
    pub kind: ModelChoiceKind,
    /// A model file name for `Embedded`, the served model id for `Server`.
    pub model: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelOption {
    pub choice: ModelChoice,
    pub label: String,
    /// Size or endpoint, shown beside the label.
    pub detail: String,
    /// True for the model Settings currently selects.
    pub active: bool,
}

/// The configuration that would serve `choice`, leaving `config` untouched.
pub fn config_with_choice(config: &AiConfig, choice: &ModelChoice) -> Result<AiConfig> {
    let mut next = config.clone();
    match choice.kind {
        ModelChoiceKind::Embedded => {
            let mut local = next.local.clone().unwrap_or_default();
            local.provider = ProviderType::HuggingFace;
            local.local_llm.model_ref.model = Some(choice.model.clone());
            next.local = Some(local);
            next.mode = AiMode::Local;
        }
        ModelChoiceKind::Server => match next.mode {
            AiMode::Cloud | AiMode::Hybrid => {
                let cloud = next
                    .cloud
                    .as_mut()
                    .ok_or_else(|| CoreError::Other("No server is configured.".into()))?;
                cloud.llm_model = choice.model.clone();
            }
            AiMode::Local => {
                let local = next
                    .local
                    .as_mut()
                    .filter(|l| {
                        matches!(
                            l.provider,
                            ProviderType::Ollama | ProviderType::OpenAiCompatible
                        )
                    })
                    .ok_or_else(|| CoreError::Other("No server is configured.".into()))?;
                local.llm_model = choice.model.clone();
            }
        },
    }
    Ok(next)
}

/// Chat-only runtime settings for `choice`, plus the credentials they refer to.
pub(crate) fn chat_runtime(
    config: &AiConfig,
    choice: &ModelChoice,
) -> Result<(RuntimeSettings, model_runtime::manager::MemoryCredentials)> {
    let (mut settings, credentials) =
        runtime_config::configuration(&config_with_choice(config, choice)?)?;
    settings.embeddings = None;
    settings.transcription = None;
    if settings.chat.is_none() {
        return Err(CoreError::Other("That model is not available.".into()));
    }
    Ok((settings, credentials))
}

/// Model ids served by the configured endpoint (`/v1/models`, or Ollama's `/api/tags`).
pub async fn list_server_models(config: &AiConfig) -> Vec<String> {
    let (base, key, ollama) = match config.mode {
        AiMode::Cloud | AiMode::Hybrid => match &config.cloud {
            Some(c) => (
                c.llm_base_url.clone().unwrap_or_default(),
                c.llm_api_key.clone(),
                c.llm_provider == ProviderType::Ollama,
            ),
            None => return Vec::new(),
        },
        AiMode::Local => match &config.local {
            Some(l)
                if matches!(
                    l.provider,
                    ProviderType::Ollama | ProviderType::OpenAiCompatible
                ) =>
            {
                (
                    l.base_url.clone(),
                    l.api_key.clone(),
                    l.provider == ProviderType::Ollama,
                )
            }
            _ => return Vec::new(),
        },
    };
    let base = base.trim_end_matches('/');
    if base.is_empty() {
        return Vec::new();
    }
    let url = if ollama {
        format!("{base}/api/tags")
    } else if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    };
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(4))
        .build()
    else {
        return Vec::new();
    };
    let mut request = client.get(url);
    if let Some(key) = key.filter(|k| !k.is_empty()) {
        request = request.bearer_auth(key);
    }
    let Ok(response) = request.send().await else {
        return Vec::new();
    };
    let Ok(body) = response.json::<serde_json::Value>().await else {
        return Vec::new();
    };
    let items = body
        .get(if ollama { "models" } else { "data" })
        .and_then(|v| v.as_array());
    let mut names: Vec<String> = items
        .into_iter()
        .flatten()
        .filter_map(|item| {
            item.get(if ollama { "name" } else { "id" })
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_server() -> AiConfig {
        let mut config = AiConfig::default();
        let local = config.local.as_mut().unwrap();
        local.provider = ProviderType::OpenAiCompatible;
        local.base_url = "http://spark:8000/v1".into();
        local.llm_model = "qwen".into();
        config
    }

    #[test]
    fn server_choice_swaps_only_the_served_model() {
        let choice = ModelChoice {
            kind: ModelChoiceKind::Server,
            model: "llama".into(),
        };
        let next = config_with_choice(&local_server(), &choice).unwrap();
        assert_eq!(next.local.as_ref().unwrap().llm_model, "llama");
        assert_eq!(next.local.unwrap().base_url, "http://spark:8000/v1");
    }

    #[test]
    fn embedded_choice_selects_the_file_in_local_mode() {
        let choice = ModelChoice {
            kind: ModelChoiceKind::Embedded,
            model: "a.gguf".into(),
        };
        let next = config_with_choice(&local_server(), &choice).unwrap();
        let local = next.local.unwrap();
        assert_eq!(local.provider, ProviderType::HuggingFace);
        assert_eq!(local.local_llm.model_ref.model.as_deref(), Some("a.gguf"));
    }

    #[test]
    fn server_choice_without_a_server_is_rejected() {
        let mut config = AiConfig::default();
        config.local.as_mut().unwrap().provider = ProviderType::HuggingFace;
        let choice = ModelChoice {
            kind: ModelChoiceKind::Server,
            model: "x".into(),
        };
        assert!(config_with_choice(&config, &choice).is_err());
    }
}
