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
use std::{collections::HashSet, sync::Arc, time::Duration};

pub const LIBRARY_MODEL_REQUIRED: &str = "Library questions need a chat model on this computer, so book and transcript text never leaves it. Choose one in Settings > AI.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum ChatModelSelection {
    Endpoint {
        connection_id: String,
        model_id: String,
    },
    Embedded {
        local_model_path: std::path::PathBuf,
    },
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
    pub default_loaded_connection_id: Option<String>,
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
        Ok(self.catalog_transport()?.discover_models().await?)
    }

    pub fn catalog_transport(&self) -> Result<OpenAiCompatibleLlm> {
        Ok(OpenAiCompatibleLlm::with_network(
            &self.base_url,
            "",
            self.api_key.clone().filter(|key| !key.is_empty()),
            NetworkConfig::new(Duration::from_secs(10))?,
        )?)
    }

    pub async fn loaded_model(&self) -> Result<ChatModelSelection> {
        let status = self.catalog_transport()?.spark_status().await?;
        let id = status
            .model
            .filter(|id| !id.trim().is_empty())
            .filter(|_| status.status == "ready")
            .ok_or_else(|| {
                CoreError::Other(
                    "No Spark model is ready. Choose a model explicitly to load one.".into(),
                )
            })?;
        if !self.models.iter().any(|model| model.id == id) {
            return Err(CoreError::Other("The loaded Spark model is not enabled. Find all models in Settings, then enable it.".into()));
        }
        Ok(ChatModelSelection::Endpoint {
            connection_id: self.id.clone(),
            model_id: id,
        })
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
            if matches!(selection, ChatModelSelection::Endpoint { .. }) {
                self.selected(selection, "settings-validation")?;
            }
            if let ChatModelSelection::Embedded { local_model_path } = selection {
                if !local_model_path.is_absolute() {
                    return Err(CoreError::Other(
                        "Choose an absolute local model path.".into(),
                    ));
                }
            }
        }
        if self.default_model.is_some() && self.default_loaded_connection_id.is_some() {
            return Err(CoreError::Other(
                "Choose either a fixed model or a loaded-model default.".into(),
            ));
        }
        if let Some(id) = &self.default_loaded_connection_id {
            if !self.connections.iter().any(|connection| {
                connection.id == *id
                    && connection
                        .models
                        .iter()
                        .any(|model| model.owned_by.as_deref() == Some("spark-model-gateway"))
            }) {
                return Err(CoreError::Other(
                    "Choose a saved Spark connection for the loaded-model default.".into(),
                ));
            }
        }
        Ok(())
    }

    pub fn selected(
        &self,
        selection: &ChatModelSelection,
        session: &str,
    ) -> Result<SelectedChatModel> {
        let ChatModelSelection::Endpoint {
            connection_id,
            model_id,
        } = selection
        else {
            return Err(CoreError::Other(
                "Embedded models are resolved by the local model owner.".into(),
            ));
        };
        let connection = self
            .connections
            .iter()
            .find(|c| c.id == *connection_id)
            .ok_or_else(|| {
                CoreError::Other(
                    "This chat's connection was removed. Choose a model in the prompt.".into(),
                )
            })?;
        let model = connection
            .models
            .iter()
            .find(|m| m.id == *model_id)
            .ok_or_else(|| {
                CoreError::Other(
                    "This chat's model is no longer enabled. Choose a model in the prompt.".into(),
                )
            })?;
        let provider = Arc::new(connection.transport(&model.id)?.with_session(session)?);
        Ok(SelectedChatModel {
            reservation: (model.owned_by.as_deref() == Some("spark-model-gateway"))
                .then(|| provider.clone()),
            provider: provider.clone(),
            model: model.clone(),
            on_device: is_on_device_endpoint(&connection.base_url),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn loaded_default_requires_a_ready_enabled_model_without_inference() {
        for (status, id, succeeds) in [
            ("ready", Some("enabled"), true),
            ("loading", Some("enabled"), false),
            ("stopped", None, false),
            ("ready", Some("disabled"), false),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let body = serde_json::json!({ "status": status, "model": id }).to_string();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let size = socket.read(&mut request).await.unwrap();
                let request = std::str::from_utf8(&request[..size]).unwrap();
                assert!(request.starts_with("GET /v1/spark/status HTTP/1.1"));
                socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            });
            let connection = ChatConnection {
                id: "spark".into(),
                name: "Synthetic".into(),
                base_url: format!("http://{address}/v1"),
                api_key: None,
                models: vec![OpenAiModel {
                    id: "enabled".into(),
                    name: None,
                    owned_by: Some("spark-model-gateway".into()),
                    max_input_tokens: None,
                    max_output_tokens: None,
                }],
            };
            let result = connection.loaded_model().await;
            if succeeds {
                assert_eq!(
                    result.unwrap(),
                    ChatModelSelection::Endpoint {
                        connection_id: "spark".into(),
                        model_id: "enabled".into()
                    }
                );
            } else {
                assert!(result.is_err());
            }
            server.await.unwrap();
        }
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
    provider: Arc<dyn LlmProvider>,
    reservation: Option<Arc<OpenAiCompatibleLlm>>,
    model: OpenAiModel,
    on_device: bool,
}

impl SelectedChatModel {
    #[cfg(feature = "llm-local")]
    pub fn embedded(
        path: &std::path::Path,
        settings: &crate::ai::config::LocalLlmSettings,
    ) -> Result<Self> {
        let provider = crate::ai::providers::local_llm::LocalLlm::load(
            path,
            settings.context_size,
            settings.gpu_layers,
        )?;
        Ok(Self {
            model: OpenAiModel {
                id: path.display().to_string(),
                name: None,
                owned_by: None,
                max_input_tokens: provider.context_window(),
                max_output_tokens: None,
            },
            provider: Arc::new(provider),
            reservation: None,
            on_device: true,
        })
    }

    pub fn on_device(&self) -> bool {
        self.on_device
    }

    pub async fn release(&self) -> Result<()> {
        let provider = self.reservation.as_ref().ok_or_else(|| {
            CoreError::Other("This model does not use Spark reservations.".into())
        })?;
        Ok(provider.release_session().await?)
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
    fn complete_stream_events<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a CompletionOptions,
        on_delta: &'a mut (dyn FnMut(crate::ai::traits::CompletionDelta<'_>) + Send),
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            self.provider
                .complete_stream_events(messages, &self.options(options), on_delta)
                .await
        })
    }

    fn name(&self) -> &str {
        self.provider.name()
    }
    fn context_window(&self) -> Option<usize> {
        Some(self.model.max_input_tokens.unwrap_or(4096))
    }
    fn health_check<'a>(&'a self) -> BoxFuture<'a, Result<bool>> {
        self.provider.health_check()
    }
    fn concurrency(&self) -> crate::ai::traits::Concurrency {
        self.provider.concurrency()
    }
    fn native_model_path(&self) -> Option<&std::path::Path> {
        self.provider.native_model_path()
    }
    fn supports_thinking(&self) -> bool {
        self.provider.supports_thinking()
    }
    fn count_prompt_tokens<'a>(
        &'a self,
        messages: &'a [ChatMessage],
        options: &'a CompletionOptions,
    ) -> BoxFuture<'a, Result<Option<usize>>> {
        self.provider.count_prompt_tokens(messages, options)
    }
    fn accelerator_status(&self) -> Option<crate::ai::traits::AcceleratorStatus> {
        self.provider.accelerator_status()
    }
    fn backend_summary(&self) -> Option<String> {
        self.provider.backend_summary()
    }
    fn abort_in_flight(&self) {
        self.provider.abort_in_flight()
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
