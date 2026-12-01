//! Connection catalogs and Chat defaults; never reconfigures the Knowledge engine.

use grafium_core::ai::chat_models::{
    ChatConnection, ChatModelSelection, ChatModelSettings, OpenAiModel, SelectedChatModel,
};
use tauri::AppHandle;

#[cfg(all(test, target_os = "linux"))]
#[path = "chat_models_native_tests.rs"]
mod native_tests;

fn settings_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    super::app_config_dir(app).map(|path| path.join("chat-models/settings.json"))
}

pub fn load_settings(app: &AppHandle) -> Result<ChatModelSettings, String> {
    match std::fs::read(settings_path(app)?) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|error| format!("Could not read Chat models: {error}")),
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
            load_settings(app)?
                .selected(selection, &session_id(id))
                .map_err(|error| error.to_string())
        })
        .transpose()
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
