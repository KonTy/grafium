//! Offline loudness analysis for graph media (sidecar file) and Library media
//! (app-data index), plus an explicit, opt-in rewrite of a graph file.
//! Playback never calls these; it only reads the stored result.

use crate::loudness::{self, Loudness, TARGET_LUFS};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Stored {
    #[serde(flatten)]
    loudness: Loudness,
    size: u64,
    modified_ns: u128,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoudnessInfo {
    #[serde(flatten)]
    loudness: Loudness,
    gain_db: f64,
    target_lufs: f64,
}

impl LoudnessInfo {
    fn new(loudness: Loudness) -> Self {
        Self {
            gain_db: loudness.gain_db(TARGET_LUFS),
            loudness,
            target_lufs: TARGET_LUFS,
        }
    }
}

fn stamp(path: &Path) -> Result<(u64, u128), String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    Ok((meta.len(), modified))
}

fn sidecar_path(media: &Path) -> PathBuf {
    let mut name = media.file_name().unwrap_or_default().to_os_string();
    name.push(".loudness.json");
    media.with_file_name(name)
}

fn read_sidecar(media: &Path) -> Option<Loudness> {
    let stored: Stored = serde_json::from_str(&fs::read_to_string(sidecar_path(media)).ok()?).ok()?;
    let (size, modified_ns) = stamp(media).ok()?;
    (stored.size == size && stored.modified_ns == modified_ns).then_some(stored.loudness)
}

fn write_sidecar(media: &Path, loudness: &Loudness) -> Result<(), String> {
    let (size, modified_ns) = stamp(media)?;
    let stored = Stored { loudness: loudness.clone(), size, modified_ns };
    let target = sidecar_path(media);
    let temp = target.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_vec(&stored).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    fs::rename(&temp, &target).map_err(|e| e.to_string())
}

fn analyze_file(media: &Path) -> Result<Loudness, String> {
    let file = fs::File::open(media).map_err(|e| e.to_string())?;
    let extension = media.extension().and_then(|e| e.to_str());
    loudness::measure(Box::new(file), extension)
}

fn graph_media(state: &State<AppState>, path: &str, graph_path: &str) -> Result<PathBuf, String> {
    let graph = state.graph.lock().map_err(|e| e.to_string())?;
    let expected = Path::new(graph_path).canonicalize().map_err(|e| e.to_string())?;
    if graph.root_dir.canonicalize().map_err(|e| e.to_string())? != expected {
        return Err("The active graph changed; media was not analyzed".into());
    }
    super::assets::graph_asset_path_in(&graph.root_dir, path)
}

#[tauri::command(rename_all = "camelCase")]
pub fn loudness_asset_status(
    state: State<AppState>,
    path: String,
    graph_path: String,
) -> Result<Option<LoudnessInfo>, String> {
    let media = graph_media(&state, &path, &graph_path)?;
    Ok(read_sidecar(&media).map(LoudnessInfo::new))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn loudness_analyze_asset(
    state: State<'_, AppState>,
    path: String,
    graph_path: String,
) -> Result<LoudnessInfo, String> {
    let media = graph_media(&state, &path, &graph_path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let measured = analyze_file(&media)?;
        write_sidecar(&media, &measured)?;
        Ok(LoudnessInfo::new(measured))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Re-encodes the file in place to the target loudness. Lossy and irreversible,
/// so the UI asks for confirmation before calling it.
#[tauri::command(rename_all = "camelCase")]
pub async fn loudness_apply_asset(
    state: State<'_, AppState>,
    path: String,
    graph_path: String,
) -> Result<LoudnessInfo, String> {
    let media = graph_media(&state, &path, &graph_path)?;
    tauri::async_runtime::spawn_blocking(move || {
        let current = match read_sidecar(&media) {
            Some(found) => found,
            None => analyze_file(&media)?,
        };
        let gain = current.gain_db(TARGET_LUFS);
        if gain.abs() >= 0.1 {
            rewrite_with_gain(&media, gain)?;
        }
        let measured = analyze_file(&media)?;
        write_sidecar(&media, &measured)?;
        Ok(LoudnessInfo::new(measured))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn rewrite_with_gain(media: &Path, gain_db: f64) -> Result<(), String> {
    let extension = media.extension().and_then(|e| e.to_str()).unwrap_or("mp3");
    let temp = media.with_file_name(format!(
        ".{}.normalizing.{extension}",
        media.file_stem().and_then(|s| s.to_str()).unwrap_or("media")
    ));
    let output = std::process::Command::new("ffmpeg")
        .args(["-nostdin", "-y", "-v", "error", "-i"])
        .arg(media)
        .args(["-map", "0", "-c:v", "copy", "-c:s", "copy", "-af"])
        .arg(format!("volume={gain_db:.2}dB,alimiter=limit=0.89"))
        .arg(&temp)
        .output()
        .map_err(|e| format!("ffmpeg is required to rewrite media and could not be started: {e}"))?;
    if !output.status.success() {
        let _ = fs::remove_file(&temp);
        return Err(format!(
            "ffmpeg failed; the original file was not changed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    if fs::metadata(&temp).map(|m| m.len()).unwrap_or(0) == 0 {
        let _ = fs::remove_file(&temp);
        return Err("ffmpeg produced an empty file; the original was not changed".into());
    }
    fs::rename(&temp, media).map_err(|e| {
        let _ = fs::remove_file(&temp);
        e.to_string()
    })
}

// ─── Library media (read-only sources; result kept in app data) ──────────────

fn library_index(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("library-loudness.json"))
}

fn load_index(path: &Path) -> std::collections::BTreeMap<String, Stored> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

#[cfg(not(target_os = "android"))]
fn library_file(app: &AppHandle, book_id: &str, track_id: &str) -> Result<(fs::File, String), String> {
    let directory = super::private_reader::directory(app)?;
    app.state::<crate::private_reader::ReaderState>()
        .media_file(directory, book_id, track_id)
}

#[cfg(target_os = "android")]
fn library_file(_: &AppHandle, _: &str, _: &str) -> Result<(fs::File, String), String> {
    Err("Loudness analysis of Library sources is not available on Android yet".into())
}

#[tauri::command(rename_all = "camelCase")]
pub async fn loudness_library_status(
    app: AppHandle,
    book_id: String,
    track_id: String,
) -> Result<Option<LoudnessInfo>, String> {
    let index = library_index(&app)?;
    let key = format!("{book_id}/{track_id}");
    Ok(load_index(&index).get(&key).map(|s| LoudnessInfo::new(s.loudness.clone())))
}

#[tauri::command(rename_all = "camelCase")]
pub async fn loudness_analyze_library(
    app: AppHandle,
    book_id: String,
    track_id: String,
) -> Result<LoudnessInfo, String> {
    let index = library_index(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (file, name) = library_file(&app, &book_id, &track_id)?;
        let meta = file.metadata().map_err(|e| e.to_string())?;
        let extension = Path::new(&name).extension().and_then(|e| e.to_str()).map(str::to_owned);
        let measured = loudness::measure(Box::new(file), extension.as_deref())?;
        let modified_ns = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        let mut entries = load_index(&index);
        entries.insert(
            format!("{book_id}/{track_id}"),
            Stored { loudness: measured.clone(), size: meta.len(), modified_ns },
        );
        let temp = index.with_extension("json.tmp");
        fs::write(&temp, serde_json::to_vec(&entries).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        fs::rename(&temp, &index).map_err(|e| e.to_string())?;
        Ok(LoudnessInfo::new(measured))
    })
    .await
    .map_err(|e| e.to_string())?
}
