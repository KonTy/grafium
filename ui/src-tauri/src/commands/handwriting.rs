//! Offline handwriting -> text for ink drawings.
//!
//! The recogniser lives in `grafium-handwriting`; this file only finds the
//! model folder, reads the image asset and reports progress.

use super::assets::graph_asset_path_in;
use crate::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{Emitter, Manager, State};

const MODEL_DIR: &str = "handwriting-model";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HandwritingStatus {
    pub available: bool,
    pub model_name: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HandwritingResult {
    pub lines: Vec<grafium_handwriting::RecognizedLine>,
    pub text: String,
}

#[derive(Serialize, Clone)]
struct Progress {
    done: usize,
    total: usize,
}

/// Folder with the model: one the user or the platform extracted into the app
/// data folder wins over the one shipped inside the app resources.
fn model_dir(app: &tauri::AppHandle, models_dir: Option<&str>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    // The "On machine" models folder from Settings, then its default location.
    if let Some(dir) = models_dir.map(str::trim).filter(|d| !d.is_empty()) {
        candidates.push(PathBuf::from(dir).join(MODEL_DIR));
    }
    if let Ok(dir) = app.path().app_data_dir() {
        candidates.push(grafium_core::model_library::default_models_dir(&dir).join(MODEL_DIR));
    }
    if let Ok(dir) = app.path().app_data_dir() {
        candidates.push(dir.join(MODEL_DIR));
        // Android reports the app's data root; the unpacked model is in its `files` folder.
        candidates.push(dir.join("files").join(MODEL_DIR));
    }
    // Local deploys keep the model beside the executable.
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        candidates.push(dir.join(MODEL_DIR));
    }
    if let Ok(dir) = app.path().resource_dir() {
        candidates.push(dir.join(MODEL_DIR));
        candidates.push(dir.join("resources").join(MODEL_DIR));
    }
    candidates
        .into_iter()
        .find(|dir| dir.join(grafium_handwriting::manifest::FILE).is_file())
}

#[tauri::command(rename_all = "camelCase")]
pub fn handwriting_status(app: tauri::AppHandle, models_dir: Option<String>) -> HandwritingStatus {
    let manifest = model_dir(&app, models_dir.as_deref()).and_then(|dir| grafium_handwriting::Manifest::read(&dir).ok());
    HandwritingStatus {
        available: manifest.is_some(),
        model_name: manifest.map(|m| m.name),
    }
}

/// Read the handwriting in a graph image. Runs on a blocking thread and emits
/// `handwriting-progress` events; the caller shows the text for review.
#[tauri::command(rename_all = "camelCase")]
pub async fn recognize_handwriting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
    models_dir: Option<String>,
) -> Result<HandwritingResult, String> {
    let root = {
        let graph = state.graph.lock().map_err(|e| e.to_string())?;
        graph.root_dir.clone()
    };
    let file = graph_asset_path_in(&root, &path)?;
    let dir = model_dir(&app, models_dir.as_deref())
        .ok_or_else(|| "The handwriting model is not installed. Put the handwriting-model folder in your local models folder (Settings > AI).".to_string())?;

    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&file).map_err(|e| format!("Could not read the drawing: {e}"))?;
        let page = grafium_handwriting::GrayImage::from_png(&bytes).map_err(|e| e.to_string())?;
        let (_, mut recognizer) = grafium_handwriting::load(&dir).map_err(|e| e.to_string())?;
        let lines = grafium_handwriting::recognize_page(recognizer.as_mut(), &page, |done, total| {
            let _ = app.emit("handwriting-progress", Progress { done, total });
        })
        .map_err(|e| e.to_string())?;
        let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        Ok(HandwritingResult { lines, text })
    })
    .await
    .map_err(|e| e.to_string())?
}
