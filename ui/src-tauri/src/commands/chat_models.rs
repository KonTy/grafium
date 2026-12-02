//! Connection catalogs and Chat defaults; never reconfigures the Knowledge engine.

use grafium_core::ai::chat_models::{
    ChatConnection, ChatModelSelection, ChatModelSettings, OpenAiModel, SelectedChatModel,
};
use tauri::{AppHandle, Manager};

#[cfg(all(test, target_os = "linux"))]
#[path = "chat_models_native_tests.rs"]
mod native_tests;

fn settings_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    super::app_config_dir(app).map(|path| path.join("chat-models/settings.json"))
}

pub fn load_settings(app: &AppHandle) -> Result<ChatModelSettings, String> {
    match std::fs::read(settings_path(app)?) {
        Ok(bytes) => {
            let mut settings: ChatModelSettings = serde_json::from_slice(&bytes)
                .map_err(|error| format!("Could not read Chat models: {error}"))?;
            // Keep the disk's fixed default readable by an older running app.
            // This app uses only the loaded policy; the next save normalizes it.
            if settings.default_loaded_connection_id.is_some() {
                settings.default_model = None;
            }
            Ok(settings)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(ChatModelSettings::default())
        }
        Err(error) => Err(format!("Could not read Chat models: {error}")),
    }
}

pub fn session_id(conversation_id: &str) -> String {
    format!("grafium-{conversation_id}")
}

pub fn resolve_model(
    app: &AppHandle,
    selection: Option<&ChatModelSelection>,
    conversation_id: Option<&str>,
) -> Result<Option<SelectedChatModel>, String> {
    selection
        .map(|selection| {
            let id = conversation_id
                .filter(|id| !id.trim().is_empty())
                .ok_or("A conversation is required for model selection.")?;
            match selection {
                ChatModelSelection::Endpoint { .. } => load_settings(app)?
                    .selected(selection, &session_id(id))
                    .map_err(|error| error.to_string()),
                ChatModelSelection::Embedded { local_model_path } => {
                    #[cfg(not(target_os = "android"))]
                    {
                        let state = app.state::<super::knowledge::KnowledgeState>();
                        let engine = state.engine.try_read().map_err(|error| error.to_string())?;
                        let settings = engine
                            .as_ref()
                            .and_then(|engine| engine.config().local.as_ref())
                            .map(|local| local.local_llm.clone())
                            .unwrap_or_default();
                        SelectedChatModel::embedded(local_model_path, &settings)
                            .map_err(|error| error.to_string())
                    }
                    #[cfg(target_os = "android")]
                    {
                        Err("Embedded desktop models are unavailable on this device.".into())
                    }
                }
            }
        })
        .transpose()
}

#[tauri::command]
pub async fn loaded_chat_model(
    app: AppHandle,
    connection_id: String,
) -> Result<ChatModelSelection, String> {
    let settings = load_settings(&app)?;
    let connection = settings
        .connections
        .iter()
        .find(|connection| connection.id == connection_id)
        .ok_or("Save this Spark connection before using its loaded model.")?;
    if !connection
        .models
        .iter()
        .any(|model| model.owned_by.as_deref() == Some("spark-model-gateway"))
    {
        return Err("This connection does not advertise Spark status.".into());
    }
    connection
        .loaded_model()
        .await
        .map_err(|error| error.to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalChatModel {
    local_model_path: String,
    name: String,
    size_bytes: u64,
}

#[tauri::command]
pub async fn chat_local_models(app: AppHandle) -> Result<Vec<LocalChatModel>, String> {
    #[cfg(target_os = "android")]
    {
        let _ = app;
        Ok(Vec::new())
    }
    #[cfg(not(target_os = "android"))]
    {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|error| error.to_string())?;
        let mut directories = vec![grafium_core::model_library::default_models_dir(&root)];
        {
            let state = app.state::<super::knowledge::KnowledgeState>();
            let engine = state.engine.try_read().map_err(|error| error.to_string())?;
            if let Some(directory) = engine
                .as_ref()
                .and_then(|engine| engine.config().local.as_ref())
                .and_then(|local| local.models_dir.as_ref())
            {
                if !directories.contains(directory) {
                    directories.push(directory.clone());
                }
            }
        }
        tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            for directory in directories {
                for model in grafium_core::model_library::scan_models_dir(&directory)
                    .map_err(|error| error.to_string())?
                {
                    if model.kind == grafium_core::model_library::ModelKind::Llm {
                        let path = directory
                            .join(&model.file_name)
                            .canonicalize()
                            .map_err(|error| error.to_string())?;
                        if !found.iter().any(|model: &LocalChatModel| {
                            model.local_model_path == path.display().to_string()
                        }) {
                            found.push(LocalChatModel {
                                local_model_path: path.display().to_string(),
                                name: model.file_name,
                                size_bytes: model.size_bytes,
                            });
                        }
                    }
                }
            }
            Ok(found)
        })
        .await
        .map_err(|error| error.to_string())?
    }
}

#[tauri::command]
pub fn chat_model_settings(app: AppHandle) -> Result<ChatModelSettings, String> {
    load_settings(&app)
}

#[tauri::command]
pub fn save_chat_model_settings(app: AppHandle, settings: ChatModelSettings) -> Result<(), String> {
    settings.validate().map_err(|error| error.to_string())?;
    let path = settings_path(&app)?;
    let directory = path
        .parent()
        .ok_or("Chat model settings have no parent directory")?;
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
            .map_err(|error| error.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(&settings).map_err(|error| error.to_string())?;
    grafium_core::fsutil::atomic_write(&path, &bytes).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn discover_chat_models(connection: ChatConnection) -> Result<Vec<OpenAiModel>, String> {
    connection
        .discover()
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command(rename_all = "camelCase")]
pub async fn release_chat_model(
    app: AppHandle,
    selection: ChatModelSelection,
    conversation_id: String,
) -> Result<(), String> {
    let model = load_settings(&app)?
        .selected(&selection, &session_id(&conversation_id))
        .map_err(|error| error.to_string())?;
    model.release().await.map_err(|error| error.to_string())
}
