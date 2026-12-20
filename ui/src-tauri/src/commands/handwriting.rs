//! Offline handwriting -> text for ink drawings.
//!
//! The recogniser lives in `grafium-handwriting`; this file only finds the
//! model folder, reads the image asset and reports progress.

use super::assets::graph_asset_path_in;
use crate::AppState;
use base64::Engine as _;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{Emitter, Manager, State};

const MODEL_DIR: &str = "handwriting-model";

/// Folder inside the graph that stores personal handwriting training samples,
/// instant word corrections, and (optionally) a synced personal TrOCR model.
/// Lives under `knowledge/` so Grafium's USB and WebDAV sync carry it automatically.
fn training_dir(graph_root: &Path) -> PathBuf {
    graph_root.join("knowledge").join("handwriting")
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HandwritingStatus {
    pub available: bool,
    pub model_name: Option<String>,
    pub personal_model: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct HandwritingResult {
    pub lines: Vec<grafium_handwriting::RecognizedLine>,
    pub text: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SaveCorrectionResult {
    pub saved_lines: usize,
    pub stats: grafium_handwriting::training::TrainingStats,
}

#[derive(Serialize, Clone)]
struct Progress {
    done: usize,
    total: usize,
}

/// Folder with the model: a personal model synced inside the current graph wins
/// first, then the user's Settings models folder, app data, and bundled resources.
fn model_dir(
    app: &tauri::AppHandle,
    graph_root: Option<&Path>,
    models_dir: Option<&str>,
) -> Option<(PathBuf, bool)> {
    if let Some(root) = graph_root {
        let personal = training_dir(root).join("model");
        if personal.join(grafium_handwriting::manifest::FILE).is_file() {
            return Some((personal, true));
        }
    }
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
        .map(|d| (d, false))
}

#[tauri::command(rename_all = "camelCase")]
pub fn handwriting_status(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    models_dir: Option<String>,
) -> HandwritingStatus {
    let root = state.graph.lock().ok().map(|g| g.root_dir.clone());
    let found = model_dir(&app, root.as_deref(), models_dir.as_deref());
    let personal_model = found.as_ref().is_some_and(|(_, p)| *p);
    let manifest = found.and_then(|(dir, _)| grafium_handwriting::Manifest::read(&dir).ok());
    HandwritingStatus {
        available: manifest.is_some(),
        model_name: manifest.map(|m| m.name),
        personal_model,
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
    let (dir, _) = model_dir(&app, Some(&root), models_dir.as_deref())
        .ok_or_else(|| "The handwriting model is not installed. Put the handwriting-model folder in your local models folder (Settings > AI).".to_string())?;
    let train_dir = training_dir(&root);

    tauri::async_runtime::spawn_blocking(move || {
        let bytes = std::fs::read(&file).map_err(|e| format!("Could not read the drawing: {e}"))?;
        let page = grafium_handwriting::GrayImage::from_png(&bytes).map_err(|e| e.to_string())?;
        let (_, mut recognizer) = grafium_handwriting::load(&dir).map_err(|e| e.to_string())?;
        let mut lines = grafium_handwriting::recognize_page(recognizer.as_mut(), &page, |done, total| {
            let _ = app.emit("handwriting-progress", Progress { done, total });
        })
        .map_err(|e| e.to_string())?;
        for line in &mut lines {
            line.text = grafium_handwriting::training::apply_personal_corrections(&train_dir, &line.text);
        }
        let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        Ok(HandwritingResult { lines, text })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "camelCase")]
pub fn handwriting_training_stats(
    state: State<'_, AppState>,
) -> Result<grafium_handwriting::training::TrainingStats, String> {
    let root = {
        let graph = state.graph.lock().map_err(|e| e.to_string())?;
        graph.root_dir.clone()
    };
    Ok(grafium_handwriting::training::stats(&training_dir(&root)))
}

#[tauri::command(rename_all = "camelCase")]
pub fn save_handwriting_calibration(
    state: State<'_, AppState>,
    png_base64: String,
    strokes_json: Option<String>,
    text: String,
) -> Result<grafium_handwriting::training::TrainingStats, String> {
    let root = {
        let graph = state.graph.lock().map_err(|e| e.to_string())?;
        graph.root_dir.clone()
    };
    let clean_b64 = png_base64
        .split_once("base64,")
        .map(|(_, b)| b)
        .unwrap_or(&png_base64);
    let png_bytes = base64::engine::general_purpose::STANDARD
        .decode(clean_b64.trim())
        .map_err(|e| format!("Invalid calibration PNG: {e}"))?;
    grafium_handwriting::training::save_calibration_sample(
        &training_dir(&root),
        &png_bytes,
        strokes_json.as_deref(),
        &text,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command(rename_all = "camelCase")]
pub fn save_handwriting_correction(
    state: State<'_, AppState>,
    path: String,
    original_lines: Vec<String>,
    corrected_text: String,
) -> Result<SaveCorrectionResult, String> {
    let root = {
        let graph = state.graph.lock().map_err(|e| e.to_string())?;
        graph.root_dir.clone()
    };
    let file = graph_asset_path_in(&root, &path)?;
    let bytes = std::fs::read(&file).map_err(|e| format!("Could not read the drawing: {e}"))?;
    let (saved_lines, stats) = grafium_handwriting::training::save_page_corrections(
        &training_dir(&root),
        &bytes,
        &original_lines,
        &corrected_text,
    )
    .map_err(|e| e.to_string())?;
    Ok(SaveCorrectionResult { saved_lines, stats })
}
