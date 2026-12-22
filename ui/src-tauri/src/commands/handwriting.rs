//! Offline handwriting -> text for ink drawings.
//!
//! The recogniser lives in `grafium-handwriting`; this file only finds the
//! model folder, reads the image asset and reports progress.

use super::assets::graph_asset_path_in;
use crate::AppState;
use base64::Engine as _;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{Emitter, Manager, State};

const MODEL_DIR: &str = "handwriting-model";

/// Id of the newest recognition request; older ones stop at their next chunk.
static RECOGNITION: AtomicU64 = AtomicU64::new(0);
/// Only one model is in memory at a time: two would exhaust a tablet.
static RECOGNIZER_LOCK: Mutex<()> = Mutex::new(());
/// Serializes changes to the training folder.
static TRAINING_LOCK: Mutex<()> = Mutex::new(());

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

/// Installed model folders in order of preference: a personal model synced inside
/// the current graph, then the user's Settings models folder, app data, and
/// bundled resources. The flag marks the personal model.
fn model_dirs(
    app: &tauri::AppHandle,
    graph_root: Option<&Path>,
    models_dir: Option<&str>,
) -> Vec<(PathBuf, bool)> {
    let mut candidates = Vec::new();
    if let Some(root) = graph_root {
        candidates.push((training_dir(root).join("model"), true));
    }
    let mut shared = |dir: PathBuf| candidates.push((dir, false));
    // The "On machine" models folder from Settings, then its default location.
    if let Some(dir) = models_dir.map(str::trim).filter(|d| !d.is_empty()) {
        shared(PathBuf::from(dir).join(MODEL_DIR));
    }
    if let Ok(dir) = app.path().app_data_dir() {
        shared(grafium_core::model_library::default_models_dir(&dir).join(MODEL_DIR));
        shared(dir.join(MODEL_DIR));
        // Android reports the app's data root; the unpacked model is in its `files` folder.
        shared(dir.join("files").join(MODEL_DIR));
    }
    // Local deploys keep the model beside the executable.
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        shared(dir.join(MODEL_DIR));
    }
    if let Ok(dir) = app.path().resource_dir() {
        shared(dir.join(MODEL_DIR));
        shared(dir.join("resources").join(MODEL_DIR));
    }
    candidates.retain(|(dir, _)| dir.join(grafium_handwriting::manifest::FILE).is_file());
    candidates
}

/// Load the first model that works, so a personal model that is still syncing
/// does not disable recognition.
fn load_first(dirs: &[(PathBuf, bool)]) -> Result<Box<dyn grafium_handwriting::LineRecognizer>, String> {
    let mut failure = "The handwriting model is not installed. Put the handwriting-model folder in your local models folder (Settings > AI).".to_string();
    for (index, (dir, _)) in dirs.iter().enumerate() {
        match grafium_handwriting::load(dir) {
            Ok((_, recognizer)) => return Ok(recognizer),
            Err(e) => {
                eprintln!("handwriting: could not load {}: {e}", dir.display());
                if index == 0 {
                    failure = e.to_string();
                }
            }
        }
    }
    Err(failure)
}

fn graph_root(state: &State<'_, AppState>) -> Result<PathBuf, String> {
    Ok(state.graph.lock().map_err(|e| e.to_string())?.root_dir.clone())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

#[tauri::command(rename_all = "camelCase")]
pub fn handwriting_status(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    models_dir: Option<String>,
) -> HandwritingStatus {
    let root = graph_root(&state).ok();
    let found = model_dirs(&app, root.as_deref(), models_dir.as_deref())
        .into_iter()
        .find_map(|(dir, personal)| Some((grafium_handwriting::Manifest::read(&dir).ok()?, personal)));
    HandwritingStatus {
        available: found.is_some(),
        personal_model: found.as_ref().is_some_and(|(_, personal)| *personal),
        model_name: found.map(|(manifest, _)| manifest.name),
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
    let root = graph_root(&state)?;
    let file = graph_asset_path_in(&root, &path)?;
    let dirs = model_dirs(&app, Some(&root), models_dir.as_deref());
    let run = RECOGNITION.fetch_add(1, Ordering::SeqCst) + 1;
    let current = move || RECOGNITION.load(Ordering::SeqCst) == run;

    blocking(move || {
        let _lock = RECOGNIZER_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if !current() {
            return Err("Handwriting recognition was cancelled.".to_string());
        }
        let bytes = std::fs::read(&file).map_err(|e| format!("Could not read the drawing: {e}"))?;
        let page = grafium_handwriting::GrayImage::from_png(&bytes).map_err(|e| e.to_string())?;
        let mut recognizer = load_first(&dirs)?;
        let mut lines = grafium_handwriting::recognize_page(recognizer.as_mut(), &page, |done, total| {
            let keep_going = current();
            if keep_going {
                let _ = app.emit("handwriting-progress", Progress { done, total });
            }
            keep_going
        })
        .map_err(|e| e.to_string())?;
        match grafium_handwriting::training::PersonalCorrections::load(&training_dir(&root)) {
            Ok(corrections) => {
                for line in &mut lines {
                    line.text = corrections.apply(&line.text);
                }
            }
            Err(e) => eprintln!("handwriting: learned words were not applied: {e}"),
        }
        let text = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        Ok(HandwritingResult { lines, text })
    })
    .await
}

/// Stop the running recognition at its next chunk.
#[tauri::command]
pub fn cancel_handwriting() {
    RECOGNITION.fetch_add(1, Ordering::SeqCst);
}

#[tauri::command(rename_all = "camelCase")]
pub async fn handwriting_training_stats(
    state: State<'_, AppState>,
) -> Result<grafium_handwriting::training::TrainingStats, String> {
    let dir = training_dir(&graph_root(&state)?);
    blocking(move || Ok(grafium_handwriting::training::stats(&dir))).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn save_handwriting_calibration(
    state: State<'_, AppState>,
    png_base64: String,
    strokes_json: Option<String>,
    text: String,
) -> Result<grafium_handwriting::training::TrainingStats, String> {
    let dir = training_dir(&graph_root(&state)?);
    blocking(move || {
        let encoded = png_base64.split_once("base64,").map_or(png_base64.as_str(), |(_, b)| b);
        let png = base64::engine::general_purpose::STANDARD
            .decode(encoded.trim())
            .map_err(|e| format!("Invalid calibration PNG: {e}"))?;
        let _lock = TRAINING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        grafium_handwriting::training::save_calibration_sample(&dir, &png, strokes_json.as_deref(), &text)
            .map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn save_handwriting_correction(
    state: State<'_, AppState>,
    path: String,
    original_lines: Vec<String>,
    corrected_text: String,
) -> Result<SaveCorrectionResult, String> {
    let root = graph_root(&state)?;
    let file = graph_asset_path_in(&root, &path)?;
    blocking(move || {
        let bytes = std::fs::read(&file).map_err(|e| format!("Could not read the drawing: {e}"))?;
        let _lock = TRAINING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (saved_lines, stats) = grafium_handwriting::training::save_page_corrections(
            &training_dir(&root),
            &bytes,
            &original_lines,
            &corrected_text,
        )
        .map_err(|e| e.to_string())?;
        Ok(SaveCorrectionResult { saved_lines, stats })
    })
    .await
}
