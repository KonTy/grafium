//! Saved Chat connections are independent of indexing and other AI defaults.

use crate::{
    ai::{
        providers::openai_compatible::OpenAiCompatibleLlm,
        traits::{BoxFuture, ChatMessage, CompletionOptions, LlmProvider},
    },
    error::{CoreError, Result},
};
pub use model_runtime::providers::openai_compatible::OpenAiModel;
use model_runtime::providers::NetworkConfig;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, time::Duration};

pub const LIBRARY_MODEL_REQUIRED: &str = "Library questions need a chat model on this computer, so book and transcript text never leaves it. Choose one in Settings > AI.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatModelSelection {
    pub connection_id: String,
    pub model_id: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatConnection {
    pub id: String,
    pub name: String,
    pub base_url: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub models: Vec<OpenAiModel>,
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatModelSettings {
    pub connections: Vec<ChatConnection>,
    pub default_model: Option<ChatModelSelection>,
}

impl ChatConnection {
    pub fn transport(&self, model: &str) -> Result<OpenAiCompatibleLlm> {
        // Cold model starts may take many minutes. Stop still cancels the HTTP
        // future; this is not a retry or a fallback to another provider.
        Ok(OpenAiCompatibleLlm::with_network(
            &self.base_url,
            model,
            self.api_key.clone().filter(|key| !key.is_empty()),
            NetworkConfig::new(Duration::from_secs(1200))?,
        )?)
    }

    pub async fn discover(&self) -> Result<Vec<OpenAiModel>> {
        Ok(self.transport("")?.discover_models().await?)
    }
}

impl ChatModelSettings {
    pub fn validate(&self) -> Result<()> {
        let mut connections = HashSet::new();
        for connection in &self.connections {
            if connection.id.trim().is_empty()
                || connection.name.trim().is_empty()
                || !connections.insert(&connection.id)
            {
                return Err(CoreError::Other(
                    "Connections need unique IDs and a name.".into(),
                ));
            }
            connection.transport("")?;
            let mut ids = HashSet::new();
            for model in &connection.models {
                if model.id.trim().is_empty()
                    || !ids.insert(&model.id)
                    || model.max_input_tokens == Some(0)
                    || model.max_output_tokens == Some(0)
                {
                    return Err(CoreError::Other(
                        "Each connection needs unique, valid model IDs.".into(),
                    ));
                }
            }
        }
        if let Some(selection) = &self.default_model {
            self.selected(selection, "settings-validation")?;
        }
        Ok(())
    }

    pub fn selected(
        &self,
        selection: &ChatModelSelection,
        session: &str,
    ) -> Result<SelectedChatModel> {
        let connection = self
            .connections
            .iter()
            .find(|c| c.id == selection.connection_id)
            .ok_or_else(|| {
                CoreError::Other(
                    "This chat's connection was removed. Choose a model in the prompt.".into(),
                )
            })?;
        let model = connection
            .models
            .iter()
            .find(|m| m.id == selection.model_id)
            .ok_or_else(|| {
                CoreError::Other(
                    "This chat's model is no longer enabled. Choose a model in the prompt.".into(),
                )
            })?;
        Ok(SelectedChatModel {
            provider: connection.transport(&model.id)?.with_session(session)?,
            model: model.clone(),
            on_device: is_on_device_endpoint(&connection.base_url),
        })
    }
}

pub fn is_on_device_endpoint(value: &str) -> bool {
    url::Url::parse(value)
        .ok()
        .is_some_and(|url| match url.host() {
            Some(url::Host::Domain("localhost")) => true,
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        })
}

pub struct SelectedChatModel {
    provider: OpenAiCompatibleLlm,
    model: OpenAiModel,
    on_device: bool,
}

impl SelectedChatModel {
    pub fn on_device(&self) -> bool {
        self.on_device
    }

    pub async fn release(&self) -> Result<()> {
        if self.model.owned_by.as_deref() != Some("spark-model-gateway") {
            return Err(CoreError::Other(
                "This endpoint does not advertise Spark reservations.".into(),
            ));
        }
        Ok(self.provider.release_session().await?)
    }

    fn options(&self, options: &CompletionOptions) -> CompletionOptions {
        let mut options = options.clone();
        if let Some(limit) = self.model.max_output_tokens {
            options.max_tokens = Some(options.max_tokens.unwrap_or(limit).min(limit));
        }
        options
    }
}

impl LlmProvider for SelectedChatModel {
    fn name(&self) -> &str {
        "openai-compatible"
    }
    fn context_window(&self) -> Option<usize> {
        Some(self.model.max_input_tokens.unwrap_or(4096))
    }
    fn health_check<'a>(&'a self) -> BoxFuture<'a, Result<bool>> {
        self.provider.health_check()
    }

    fn complete<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a CompletionOptions,
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            self.provider
                .complete(messages, &self.options(options))
                .await
        })
    }

    fn complete_stream<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a CompletionOptions,
        on_token: &'a mut (dyn FnMut(&str) + Send),
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            self.provider
                .complete_stream(messages, &self.options(options), on_token)
                .await
        })
    }
}
