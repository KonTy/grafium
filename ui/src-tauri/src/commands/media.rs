use crate::commands::jobs::{JobHandle, JobLink, JobsState, MEDIA_IMPORT_JOB_KIND};
use crate::commands::knowledge::KnowledgeState;
use crate::{current_graph_snapshot, open_graph_snapshot, AppState};
use grafium_core::media::{fetch_metadata, transcript_to_markdown, MediaConfig};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use tauri::{Manager, State};
use tokio::sync::{Semaphore, SemaphorePermit};

// ─── One import at a time ────────────────────────────────────────────────────

/// Media imports run one after another, in the order they were started.
///
/// Each import downloads or decodes audio with ffmpeg and transcribes it with
/// Whisper on the same native model worker Chat uses. Several at once only
/// made every one of them (and Chat) slower, multiplied memory use, and could
/// push the model worker over its limits; queued imports wait instead.
static IMPORT_LANE: Semaphore = Semaphore::const_new(1);
/// Imports holding the lane, so background Library transcription can wait.
static IMPORTS_RUNNING: AtomicUsize = AtomicUsize::new(0);
const WAITING_FOR_IMPORT: &str = "Queued: waiting for the earlier media import to finish";

/// Whether a media import is transcribing right now.
#[cfg(not(target_os = "android"))]
pub fn media_import_running() -> bool {
    IMPORTS_RUNNING.load(Ordering::SeqCst) > 0
}

/// Held for the whole import; marks the lane busy until dropped.
struct ImportTurn {
    _permit: SemaphorePermit<'static>,
}

impl ImportTurn {
    fn new(permit: SemaphorePermit<'static>) -> Self {
        IMPORTS_RUNNING.fetch_add(1, Ordering::SeqCst);
        Self { _permit: permit }
    }
}

impl Drop for ImportTurn {
    fn drop(&mut self) {
        IMPORTS_RUNNING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Wait for this import's turn. `None` when the job was cancelled first; a
/// cancelled import leaves the queue at once.
async fn wait_for_import_turn(handle: &JobHandle) -> Option<ImportTurn> {
    let permit = match IMPORT_LANE.try_acquire() {
        Ok(permit) => permit,
        Err(_) => {
            handle.progress(0, 0, WAITING_FOR_IMPORT);
            tokio::select! {
                // `acquire` is first come, first served.
                permit = IMPORT_LANE.acquire() => permit.ok()?,
                () = until_cancelled(handle) => return None,
            }
        }
    };
    Some(ImportTurn::new(permit))
}

async fn until_cancelled(handle: &JobHandle) {
    while !handle.is_cancelled() {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
}

#[cfg(not(target_os = "android"))]
use grafium_core::media::{Transcript, TranscriptSource};

// ─── Configuration ───────────────────────────────────────────────────────────

/// Flat shape the Settings UI actually posts, mirroring `AiConfigPayload`'s
/// pattern in `commands::knowledge` — a `LocalModelRef` is `#[serde(flatten)]`
/// on-disk but the UI just sends/receives a plain optional string.
#[derive(Debug, Serialize, Deserialize)]
pub struct MediaConfigPayload {
    pub enabled: bool,
    pub models_dir: Option<String>,
    pub whisper_model_path: Option<String>,
    pub language: Option<String>,
}

fn media_data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("media");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn load_media_config(app: &tauri::AppHandle) -> Result<MediaConfig, String> {
    let config_path = media_data_dir(app)?.join("media_config.json");
    if config_path.exists() {
        let raw = std::fs::read_to_string(&config_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    } else {
        Ok(MediaConfig::default())
    }
}

const WHISPER_REPO: &str = "ggerganov/whisper.cpp";
const COHERE_REPO: &str = "handy-computer/cohere-transcribe-2.0-nano-gguf";

/// Speech models Grafium can fetch itself: (Hugging Face repository, file name,
/// label). Only these fixed files are ever downloaded, never a caller-supplied
/// URL.
const SPEECH_DOWNLOADS: &[(&str, &str, &str)] = &[
    (
        WHISPER_REPO,
        "ggml-base.en.bin",
        "Whisper Base (English, ~150 MB, fastest)",
    ),
    (
        WHISPER_REPO,
        "ggml-small.bin",
        "Whisper Small (multilingual, ~490 MB)",
    ),
    (
        WHISPER_REPO,
        "ggml-large-v3-turbo.bin",
        "Whisper Large v3 Turbo (multilingual, ~1.6 GB, best Whisper)",
    ),
    (
        COHERE_REPO,
        "cohere-transcribe-2.0-nano-Q8_0.gguf",
        "Cohere Transcribe 2 Nano (14 languages, ~530 MB, runs on the processor)",
    ),
];

#[derive(Serialize)]
pub struct SpeechDownloadOption {
    pub file_name: String,
    pub label: String,
}

#[derive(serde::Serialize)]
pub struct OcrToolsStatus {
    pub missing: Vec<String>,
}

#[tauri::command]
pub fn ocr_tools_status() -> OcrToolsStatus {
    OcrToolsStatus {
        missing: grafium_core::import::books::missing_pdf_ocr_tools()
            .into_iter()
            .map(String::from)
            .collect(),
    }
}

#[tauri::command]
pub fn media_speech_downloads() -> Vec<SpeechDownloadOption> {
    SPEECH_DOWNLOADS
        .iter()
        .map(|(_, file_name, label)| SpeechDownloadOption {
            file_name: (*file_name).into(),
            label: (*label).into(),
        })
        .collect()
}

/// Downloads a speech model from Hugging Face into the models folder as a
/// background job. The file is staged as `.part` and only renamed into place
/// once the full size arrived, so an interrupted download never looks like a
/// usable model.
#[tauri::command(rename_all = "camelCase")]
pub async fn media_download_speech_model(
    app: tauri::AppHandle,
    jobs: State<'_, JobsState>,
    file_name: String,
    models_dir: Option<String>,
) -> Result<String, String> {
    let Some((repo, ..)) = SPEECH_DOWNLOADS
        .iter()
        .find(|(_, name, _)| *name == file_name)
    else {
        return Err("Unknown speech model".into());
    };
    let dir = match models_dir.filter(|s| !s.trim().is_empty()) {
        Some(dir) => PathBuf::from(dir),
        None => grafium_core::model_library::default_models_dir(
            &app.path().app_data_dir().map_err(|e| e.to_string())?,
        ),
    };
    let handle = jobs.registry.start(
        app.clone(),
        "speech_model_download",
        format!("Download speech model ({file_name})"),
        true,
    )?;
    let job_id = handle.id().to_string();
    tauri::async_runtime::spawn(async move {
        match download_speech_model(&handle, &dir, repo, &file_name).await {
            Ok(path) => handle.succeeded_with_details(
                format!("Saved {}", path.display()),
                None,
                None::<String>,
            ),
            Err(err) if err == "cancelled" => handle.cancelled(),
            Err(err) => handle.failed_with_details("Speech model download failed", Some(err)),
        }
    });
    Ok(job_id)
}

async fn download_speech_model(
    handle: &JobHandle,
    dir: &Path,
    repo: &str,
    file_name: &str,
) -> Result<PathBuf, String> {
    use tokio::io::AsyncWriteExt;
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("Cannot create the models folder {}: {e}", dir.display()))?;
    let target = dir.join(file_name);
    if target.exists() {
        return Ok(target);
    }
    let partial = dir.join(format!("{file_name}.part"));
    let url = format!("https://huggingface.co/{repo}/resolve/main/{file_name}");
    let mut response = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Could not reach huggingface.co: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("Hugging Face answered {} for {url}", response.status()));
    }
    let total = response.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&partial)
        .await
        .map_err(|e| format!("Cannot write {}: {e}", partial.display()))?;
    let mut done = 0u64;
    let mut last_report = 0u64;
    let result: Result<(), String> = async {
        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            if handle.is_cancelled() {
                return Err("cancelled".into());
            }
            file.write_all(&chunk).await.map_err(|e| e.to_string())?;
            done += chunk.len() as u64;
            if done - last_report >= 4 * 1024 * 1024 {
                last_report = done;
                handle.progress(
                    (done / 1024) as usize,
                    (total / 1024) as usize,
                    format!("Downloading {file_name}: {} / {} MB", done >> 20, total >> 20),
                );
            }
        }
        file.sync_all().await.map_err(|e| e.to_string())?;
        if total != 0 && done != total {
            return Err("The download ended early; try again.".into());
        }
        Ok(())
    }
    .await;
    drop(file);
    if let Err(err) = result {
        let _ = std::fs::remove_file(&partial);
        return Err(err);
    }
    std::fs::rename(&partial, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

/// Reads the persisted media/transcription settings, or defaults (Whisper
/// fallback enabled, auto-picked model) if none have been saved yet.
#[tauri::command]
pub async fn media_get_config(app: tauri::AppHandle) -> Result<MediaConfig, String> {
    load_media_config(&app)
}

/// Persists media/transcription settings. Takes effect on the *next*
/// import — a Whisper model already loaded and cached in this process
/// keeps running with whatever settings it was loaded with.
#[tauri::command]
pub async fn media_set_config(
    app: tauri::AppHandle,
    payload: MediaConfigPayload,
) -> Result<(), String> {
    let config = MediaConfig {
        enabled: payload.enabled,
        models_dir: payload
            .models_dir
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from),
        whisper: grafium_core::media::WhisperSettings {
            model_ref: grafium_core::model_library::LocalModelRef {
                model: payload.whisper_model_path.filter(|s| !s.trim().is_empty()),
            },
            language: payload.language.filter(|s| !s.trim().is_empty()),
        },
    };

    let config_path = media_data_dir(&app)?.join("media_config.json");
    let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    std::fs::write(&config_path, json).map_err(|e| e.to_string())?;
    Ok(())
}

// ─── Transcription ───────────────────────────────────────────────────────────

/// The shared manager owns model resolution, lazy loading and resident reuse.
#[cfg(not(target_os = "android"))]
fn worker_transcriber(
    config: &MediaConfig,
    data_dir: &std::path::Path,
) -> Result<grafium_core::media::ManagedTranscriber, String> {
    grafium_core::media::managed_transcriber(config, data_dir).map_err(|error| error.to_string())
}

/// Long enough to judge a model, short enough to wait for.
#[cfg(not(target_os = "android"))]
const TRIAL_MS: i64 = 5 * 60 * 1000;

#[derive(Serialize)]
pub struct SpeechTrial {
    pub text: String,
    /// Time spent transcribing, including loading the model if it was not in use.
    pub seconds: f64,
    pub audio_seconds: f64,
}

/// Transcribes the start of a local file with one model, without saving
/// anything, so Settings can show how different models handle the same audio.
#[cfg(not(target_os = "android"))]
#[tauri::command(rename_all = "camelCase")]
pub async fn media_try_speech_model(
    app: tauri::AppHandle,
    path: String,
    model: String,
    models_dir: Option<String>,
    language: Option<String>,
) -> Result<SpeechTrial, String> {
    use super::library_index::{extract_audio_slice, wav_data_bytes};

    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let config = MediaConfig {
        enabled: true,
        models_dir: models_dir
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from),
        whisper: grafium_core::media::WhisperSettings {
            model_ref: grafium_core::model_library::LocalModelRef { model: Some(model) },
            language: language.filter(|s| !s.trim().is_empty()),
        },
    };
    let _turn = ImportTurn::new(IMPORT_LANE.acquire().await.map_err(|e| e.to_string())?);
    tauri::async_runtime::spawn_blocking(move || {
        let transcriber = worker_transcriber(&config, &data_dir)?;
        let workdir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let wav = workdir.path().join("trial.wav");
        extract_audio_slice(Path::new(&path), &wav, 0, TRIAL_MS)?;
        let audio_bytes = wav_data_bytes(&wav).unwrap_or(0);
        if audio_bytes == 0 {
            return Err("This file has no audio.".to_string());
        }
        let started = std::time::Instant::now();
        let transcript = transcriber
            .transcribe_with_progress(&wav, &mut |_| {})
            .map_err(|e| e.to_string())?;
        Ok(SpeechTrial {
            text: transcript.full_text,
            seconds: started.elapsed().as_secs_f64(),
            // 16 kHz mono 16-bit samples.
            audio_seconds: audio_bytes as f64 / 32_000.0,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(target_os = "android")]
#[tauri::command(rename_all = "camelCase")]
pub async fn media_try_speech_model() -> Result<SpeechTrial, String> {
    Err("Local transcription is currently available in Grafium's desktop builds.".into())
}

/// Fetches a transcript for `url`: captions first (cheap, no transcription
/// needed), falling back to local Whisper transcription when this build has
/// the `media` feature compiled in and it's enabled in Settings. Runs
/// entirely synchronously/blocking — callers must invoke this from inside
/// `spawn_blocking`, since it shells out to `yt-dlp`/`ffmpeg` and (in the
/// fallback case) runs CPU-heavy whisper.cpp inference.
///
/// `on_progress` is called with a human-readable status line (e.g.
/// "Downloading audio via yt-dlp...") at each stage, so the caller can
/// forward it straight to the shared Jobs registry.
#[cfg(not(target_os = "android"))]
fn fetch_transcript_blocking(
    url: &str,
    workdir: &std::path::Path,
    lang: &str,
    media_config: &MediaConfig,
    data_dir: &std::path::Path,
    on_progress: &mut dyn FnMut(&str),
) -> Result<(Transcript, TranscriptSource), String> {
    if !media_config.enabled {
        if is_local_media(url) {
            return Err(
                "Local media needs local transcription. Enable it in Settings → AI / Knowledge Engine, then try again."
                    .to_string(),
            );
        }
        return grafium_core::media::fetch_captions_with_progress(url, workdir, lang, on_progress)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| {
                "No captions are available for this video. Local transcription is \
                 disabled — turn it on in Settings \u{2192} AI / Knowledge Engine to transcribe \
                 videos that don't already have captions."
                    .to_string()
            });
    }

    // Runs whisper in the isolated worker: nothing about the model is loaded
    // in this process, so a fault inside whisper.cpp ends the worker instead of
    // the app. The "running on CPU, here is why" notice still reaches the user
    // — the child sends it as its first progress message.
    let transcriber = worker_transcriber(media_config, data_dir)?;
    grafium_core::media::fetch_transcript_with_progress(
        url,
        workdir,
        lang,
        &transcriber,
        on_progress,
    )
    .map_err(|e| e.to_string())
}

#[cfg(target_os = "android")]
fn fetch_transcript_blocking(
    url: &str,
    workdir: &std::path::Path,
    lang: &str,
    _media_config: &MediaConfig,
    _data_dir: &std::path::Path,
    on_progress: &mut dyn FnMut(&str),
) -> Result<
    (
        grafium_core::media::Transcript,
        grafium_core::media::TranscriptSource,
    ),
    String,
> {
    if is_local_media(url) {
        return Err(
            "Local media transcription is currently available in Grafium's desktop builds."
                .to_string(),
        );
    }
    grafium_core::media::fetch_captions_with_progress(url, workdir, lang, on_progress)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| {
            "No captions are available for this video, and local transcription isn't enabled in \
             this build."
                .to_string()
        })
}

/// Imports a video/audio URL, either as a new page or appended to the end
/// of today's journal, containing its transcript.
///
/// Tries captions that YouTube (or another `yt-dlp`-supported site) already
/// has — creator-uploaded first, then auto-generated. When none exist and
/// this build has local Whisper transcription compiled in (see the `media`
/// Cargo feature docs on `grafium_core::media`) and it's enabled in
/// Settings, downloads the audio and transcribes it locally instead.
///
/// After transcription, best-effort asks the configured LLM (if any) for a
/// one-line title-answer, a prose summary, and topic hashtags — rendered
/// in a "## Summary" section before the transcript so the reader gets the
/// gist immediately and can delete the raw transcript once verified.
/// Summarization failures never abort the import; the transcript itself is
/// the important part.
#[tauri::command(rename_all = "camelCase")]
pub async fn media_import_video(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    knowledge_state: State<'_, KnowledgeState>,
    jobs: State<'_, JobsState>,
    url: String,
    page_title: Option<String>,
    lang: Option<String>,
    target: Option<String>,
) -> Result<String, String> {
    let handle = jobs
        .registry
        .start(app.clone(), MEDIA_IMPORT_JOB_KIND, "Import media", true)?;
    let job_id = handle.id().to_string();
    let url = url.trim().to_string();
    if url.is_empty() {
        handle.failed("Media import URL is empty");
        return Ok(job_id);
    }

    let insert_into_journal = target.as_deref() == Some("journal");
    let lang = lang.unwrap_or_else(|| "en".to_string());
    let workdir = std::env::temp_dir();
    let media_config = match load_media_config(&app) {
        Ok(config) => config,
        Err(err) => {
            handle.failed_with_details("Could not start media import", Some(err));
            return Ok(job_id);
        }
    };
    // Shared root for the "leave Models Directory blank" default — the same
    // folder the embedded LLM (AI Settings) falls back to, so a user who
    // drops files into one shared models folder doesn't have to guess which
    // feature-specific subfolder each setting secretly expects.
    let models_root = match app.path().app_data_dir() {
        Ok(dir) => dir,
        Err(err) => {
            handle.failed_with_details("Could not start media import", Some(err.to_string()));
            return Ok(job_id);
        }
    };
    let snapshot = match current_graph_snapshot(&app, &state.graph) {
        Ok(snapshot) => snapshot,
        Err(err) => {
            handle.failed_with_details("Could not inspect current graph", Some(err));
            return Ok(job_id);
        }
    };

    let engine = knowledge_state.engine.clone();
    tauri::async_runtime::spawn(async move {
        let Some(_turn) = wait_for_import_turn(&handle).await else {
            handle.cancelled();
            return;
        };
        handle.progress(0, 0, "Fetching media info...");

        let progress_handle = handle.clone();
        let url_for_blocking = url.clone();
        let lang_for_blocking = lang.clone();
        let workdir_for_blocking = workdir.clone();
        let blocking_result = tauri::async_runtime::spawn_blocking(move || {
            let mut emit_progress =
                |message: &str| progress_handle.progress(0, 0, message.to_string());
            emit_progress("Fetching media info...");
            let metadata = if is_local_media(&url_for_blocking) {
                Default::default()
            } else {
                fetch_metadata(&url_for_blocking).unwrap_or_default()
            };
            let transcript_result = fetch_transcript_blocking(
                &url_for_blocking,
                &workdir_for_blocking,
                &lang_for_blocking,
                &media_config,
                &models_root,
                &mut emit_progress,
            );
            (metadata, transcript_result)
        })
        .await;

        let (metadata, transcript_result) = match blocking_result {
            Ok(result) => result,
            Err(err) => {
                handle.failed(format!("Import task failed: {err}"));
                return;
            }
        };
        if handle.is_cancelled() {
            handle.cancelled();
            return;
        }

        let (transcript, source) = match transcript_result {
            Ok(result) => result,
            Err(err) => {
                let headline = if err.contains("models folder") || err.contains("model found in") {
                    "Transcription needs a speech model"
                } else {
                    "Could not import media"
                };
                handle.failed_with_details(headline, Some(err));
                return;
            }
        };

        let title = page_title
            .filter(|t| !t.trim().is_empty())
            .or_else(|| metadata.title.clone())
            .or_else(|| local_media_title(&url))
            .unwrap_or_else(|| url.clone());

        let summary = {
            let guard = engine.read().await;
            match guard.as_ref() {
                Some(engine) if engine.is_llm_ready() => {
                    handle.progress(0, 0, "Summarizing transcript...");
                    let mut emit_summary_progress =
                        |message: &str| handle.progress(0, 0, message.to_string());
                    match engine
                        .summarize_text(&title, &transcript.full_text, &mut emit_summary_progress)
                        .await
                    {
                        Ok(summary) => Some(summary),
                        Err(error) => {
                            handle.progress(0, 0, format!("Could not generate a summary: {error}"));
                            None
                        }
                    }
                }
                _ => None,
            }
        };
        if handle.is_cancelled() {
            handle.cancelled();
            return;
        }

        handle.progress(0, 0, "Writing imported media page...");
        let content =
            transcript_to_markdown(&url, &metadata, &transcript, source, summary.as_ref());
        let graph = match open_graph_snapshot(&snapshot) {
            Ok(graph) => graph,
            Err(err) => {
                handle.failed_with_details("Could not open current graph", Some(err));
                return;
            }
        };
        let page_result = if insert_into_journal {
            graph
                .get_or_create_today_journal()
                .and_then(|page| graph.append_content_to_page(&page.id, &content))
        } else {
            graph.create_page_with_content(&imported_media_title(&title), false, &content)
        };

        match page_result {
            Ok(page) => {
                let message = if insert_into_journal {
                    format!("Added media to {}", page.title)
                } else {
                    format!("Imported media as {}", page.title)
                };
                let details = media_job_details(
                    &url,
                    metadata.title.as_deref(),
                    source.label(),
                    transcript.segments.len(),
                    transcript.full_text.len(),
                    summary.is_some(),
                    insert_into_journal,
                );
                handle.succeeded_with_details(
                    message,
                    Some(JobLink {
                        page_id: page.id.clone(),
                        page_title: Some(page.title.clone()),
                        label: if insert_into_journal {
                            "journal".to_string()
                        } else {
                            page.title
                        },
                    }),
                    Some(details),
                );
            }
            Err(err) => {
                handle.failed_with_details(
                    "Could not write imported media page",
                    Some(err.to_string()),
                );
            }
        }
    });

    Ok(job_id)
}

fn media_job_details(
    url: &str,
    title: Option<&str>,
    transcript_source: &str,
    segment_count: usize,
    text_len: usize,
    summarized: bool,
    insert_into_journal: bool,
) -> String {
    let mut out = format!(
        "Source: {url}\nTarget: {}\nTranscript source: {transcript_source}\nTranscript segments: {segment_count}\nTranscript characters: {text_len}\nSummary: {}",
        if insert_into_journal {
            "today's journal"
        } else {
            "new page"
        },
        if summarized { "generated" } else { "not generated" }
    );
    if let Some(title) = title {
        out.push_str("\nMedia title: ");
        out.push_str(title);
    }
    out
}

/// The folder every media import is filed under.
///
/// Imports arrive unsorted — the title comes from whatever the site published,
/// so a fresh import is rarely where you would have put it. Sending them all
/// to one place turns that into an inbox you can work through, instead of
/// scattering half-named pages across the graph. Nothing else writes here.
pub const IMPORTED_MEDIA_FOLDER: &str = "ImportedMedia";

fn local_media_title(input: &str) -> Option<String> {
    if input.starts_with("http://") || input.starts_with("https://") {
        return None;
    }
    Path::new(input)
        .file_stem()
        .and_then(|name| name.to_str())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

fn is_local_media(input: &str) -> bool {
    !input.starts_with("http://") && !input.starts_with("https://")
}

/// Build the page title for an imported video.
///
/// `/` is the namespace separator, so a published title containing one would
/// otherwise file itself into a folder nobody asked for — a video called
/// "A/B testing" landing in an `A/` namespace, and a URL fallback exploding
/// into a whole tree. Flattening first keeps the import to a single page
/// directly inside the folder, which is the point of having the folder.
fn imported_media_title(derived: &str) -> String {
    let flattened = derived
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    // A title that was nothing but separators leaves the folder itself, which
    // `create_page_with_content` would take as a page called "ImportedMedia".
    // Fall back so the import still lands somewhere findable.
    if flattened.is_empty() {
        return format!("{IMPORTED_MEDIA_FOLDER}/Untitled import");
    }
    format!("{IMPORTED_MEDIA_FOLDER}/{flattened}")
}

#[cfg(test)]
mod imported_media_title_tests {
    use super::{imported_media_title, is_local_media, local_media_title};

    #[test]
    fn an_ordinary_title_goes_straight_into_the_folder() {
        assert_eq!(
            imported_media_title("How engines work"),
            "ImportedMedia/How engines work"
        );
    }

    #[test]
    fn a_slash_in_the_title_does_not_become_a_folder() {
        // Before this, "A/B testing" filed itself under a bogus `A` namespace.
        assert_eq!(
            imported_media_title("A/B testing"),
            "ImportedMedia/A-B testing"
        );
    }

    #[test]
    fn a_backslash_is_flattened_too() {
        assert_eq!(
            imported_media_title("AC\\DC live"),
            "ImportedMedia/AC-DC live"
        );
    }

    #[test]
    fn a_url_fallback_stays_one_page() {
        let title = imported_media_title("https://youtube.com/watch?v=abc");
        assert_eq!(title, "ImportedMedia/https:-youtube.com-watch?v=abc");
        // One folder deep: the folder itself, then the page.
        assert_eq!(title.matches('/').count(), 1);
    }

    #[test]
    fn empty_segments_collapse_rather_than_nest() {
        assert_eq!(
            imported_media_title("season 2 //  episode 3"),
            "ImportedMedia/season 2-episode 3"
        );
    }

    #[test]
    fn a_title_of_only_separators_still_lands_somewhere() {
        assert_eq!(imported_media_title("///"), "ImportedMedia/Untitled import");
        assert_eq!(imported_media_title(""), "ImportedMedia/Untitled import");
    }

    #[test]
    fn local_file_title_uses_only_the_file_name() {
        assert_eq!(
            local_media_title(
                "/run/media/blin/6TWDBACKUP/old_backup/4 Easy STROBE EFFECTS You SHOULD Know! [3R8PL_eH8s0].webm"
            ),
            Some("4 Easy STROBE EFFECTS You SHOULD Know! [3R8PL_eH8s0]".to_string())
        );
        assert_eq!(local_media_title("https://example.com/video.webm"), None);
        assert!(is_local_media("/run/media/example.webm"));
        assert!(!is_local_media("https://example.com/video.webm"));
    }
}
