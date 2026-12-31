//! Video/audio ingestion + local transcription pipeline.
//!
//! Turns a YouTube URL, any other `yt-dlp`-supported URL, or a local media
//! file into a plain-text transcript that the rest of Grafium (summarization,
//! fact-checking, or just saving the transcript as a page) can consume.
//!
//! Three concerns are kept deliberately separate, mirroring `ai::traits`'
//! provider-agnostic design:
//!   * [`captions`] — scrape a transcript that already exists (YouTube
//!     creator captions or auto-captions) via `yt-dlp`, with no
//!     transcription step at all. Always available (only needs the
//!     `yt-dlp` binary); by far the cheapest path when it's available, so
//!     [`fetch_transcript`] always tries this first.
//!   * [`ingest`] — normalize *any* source (remote URL or local file) into a
//!     16kHz mono WAV on disk. Always available; only shells out to the
//!     already-installed `yt-dlp`/`ffmpeg` binaries, no heavy Rust deps.
//!   * [`transcribe`] — turn that WAV into text via a local Whisper or Cohere model.
//!     Gated behind the `media` Cargo feature since it pulls in a C++ build
//!     of whisper.cpp that most consumers of this crate (e.g. the Android
//!     build) don't need. Used as the fallback when no captions exist.
//!
//! [`notes`] then turns whichever [`types::Transcript`] came out of that
//! into a markdown page, tagged with [`types::TranscriptSource`] so a
//! reader (or a future re-fetch) knows how much to trust it.

pub mod captions;
pub mod config;
pub mod ingest;
pub mod notes;
mod tooling;
#[cfg(feature = "media")]
pub mod transcribe;
pub mod types;

#[cfg(feature = "media")]
pub type ManagedTranscriber =
    std::sync::Arc<dyn model_runtime::transcription::Transcriber + Send + Sync>;

#[cfg(feature = "media")]
pub fn managed_transcriber(
    config: &MediaConfig,
    data_dir: &std::path::Path,
) -> crate::error::Result<ManagedTranscriber> {
    use model_runtime::{
        manager::{MemoryCredentials, ModelManager},
        providers::NetworkConfig,
        settings::{BackendSettings, RuntimeSettings, SettingsPolicy},
    };
    let manager = ModelManager::new(
        crate::model_library::default_models_dir(data_dir),
        SettingsPolicy::default(),
        NetworkConfig::new(std::time::Duration::from_secs(120))?,
        std::sync::Arc::new(MemoryCredentials::default()),
    );
    manager.configure(RuntimeSettings {
        enabled: config.enabled,
        transcription: Some(BackendSettings::Whisper {
            model: config.whisper.model_ref.model.clone(),
            models_dir: config.models_dir.clone(),
            language: config.whisper.language.clone(),
        }),
        ..Default::default()
    })?;
    Ok(manager.transcription()?)
}

/// Languages Cohere Transcribe understands; everything else stays on Whisper.
#[cfg(feature = "media")]
const COHERE_LANGUAGES: [&str; 14] = [
    "ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh",
];

/// Picks the faster Cohere model for the languages it supports and Whisper for
/// the rest. Only applies while the model choice is left on automatic.
#[cfg(feature = "media")]
pub struct LanguageRouter {
    whisper: std::path::PathBuf,
    cohere: std::path::PathBuf,
    language: Option<String>,
}

#[cfg(feature = "media")]
impl LanguageRouter {
    /// `None` unless the choice is automatic and both kinds of model are present.
    pub fn from_config(config: &MediaConfig, data_dir: &std::path::Path) -> Option<Self> {
        if config.whisper.model_ref.model.is_some() {
            return None;
        }
        let models_dir = config
            .models_dir
            .clone()
            .unwrap_or_else(|| crate::model_library::default_models_dir(data_dir));
        let (cohere, whisper): (Vec<_>, Vec<_>) =
            model_runtime::models::scan_models_dir(&models_dir)
                .ok()?
                .into_iter()
                .filter(|m| m.kind == model_runtime::models::ModelKind::Whisper)
                .map(|m| m.path)
                .partition(|path| SpeechEngine::for_model(path) == SpeechEngine::Cohere);
        Some(Self {
            whisper: whisper.into_iter().next()?,
            // The smallest is the Nano model, the fast one.
            cohere: cohere
                .into_iter()
                .min_by_key(|path| std::fs::metadata(path).map_or(u64::MAX, |m| m.len()))?,
            language: config.whisper.language.clone(),
        })
    }

    /// `sample` is a short 16 kHz mono WAV of the recording; Whisper listens to
    /// it unless the language is already configured.
    pub fn transcriber_for(
        &self,
        sample: &std::path::Path,
    ) -> crate::error::Result<ManagedTranscriber> {
        use model_runtime::native::transcribe::WorkerTranscriber;
        use model_runtime::transcription::Transcriber as _;
        let language = match &self.language {
            Some(language) => Some(language.clone()),
            None => {
                WorkerTranscriber::new(&self.whisper, None)
                    .transcribe(sample)?
                    .language
            }
        };
        let model = match language.as_deref() {
            Some(code) if cohere_supports(code) => &self.cohere,
            _ => &self.whisper,
        };
        Ok(std::sync::Arc::new(WorkerTranscriber::new(
            model,
            language.as_deref(),
        )))
    }
}

#[cfg(feature = "media")]
fn cohere_supports(language: &str) -> bool {
    let code = language.split(['-', '_']).next().unwrap_or_default();
    COHERE_LANGUAGES.contains(&code.to_lowercase().as_str())
}

#[cfg(all(test, feature = "media"))]
mod routing_tests {
    use super::*;

    #[test]
    fn only_supported_languages_go_to_cohere() {
        assert!(cohere_supports("en"));
        assert!(cohere_supports("en-US"));
        assert!(!cohere_supports("ru"));
        assert!(!cohere_supports("auto"));
    }

    #[test]
    fn routing_needs_both_models_and_an_automatic_choice() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = MediaConfig {
            models_dir: Some(dir.path().to_path_buf()),
            ..Default::default()
        };
        std::fs::write(dir.path().join("ggml-base.bin"), b"x").unwrap();
        assert!(LanguageRouter::from_config(&config, dir.path()).is_none());
        std::fs::write(dir.path().join("cohere-transcribe-2.0-nano-Q8_0.gguf"), b"x").unwrap();
        assert!(LanguageRouter::from_config(&config, dir.path()).is_some());
        config.whisper.model_ref.model = Some("ggml-base.bin".into());
        assert!(LanguageRouter::from_config(&config, dir.path()).is_none());
    }
}

pub use captions::{fetch_captions, fetch_captions_with_progress, fetch_metadata, VideoMetadata};
pub use config::{MediaConfig, WhisperSettings};
pub use ingest::{fetch_audio, fetch_audio_with_progress, MediaSource};
pub use notes::transcript_to_markdown;
#[cfg(feature = "media")]
pub use transcribe::{
    SpeechEngine, TranscribeProgress, Transcriber, WhisperBackend, WhisperTranscriber, WorkerTranscriber,
};
pub use types::{Transcript, TranscriptSegment, TranscriptSource};

use crate::error::Result;
use std::path::Path;

/// Fetches a transcript for `url`, trying the cheapest option first:
///   1. Creator-uploaded YouTube captions.
///   2. YouTube's auto-generated captions.
///   3. (only when built with the `media` feature) Downloading audio and
///      running it through `transcriber` locally.
///
/// Returns `Ok(None)` — not an error — when no captions exist and this
/// build doesn't have local Whisper transcription compiled in, so the
/// caller can show a clear "no transcript available in this build" message
/// rather than a raw error.
#[cfg(not(feature = "media"))]
pub fn fetch_transcript(
    url: &str,
    workdir: &Path,
    lang: &str,
) -> Result<Option<(Transcript, TranscriptSource)>> {
    captions::fetch_captions(url, workdir, lang)
}

#[cfg(not(feature = "media"))]
pub fn fetch_transcript_with_progress(
    url: &str,
    workdir: &Path,
    lang: &str,
    on_progress: &mut dyn FnMut(&str),
) -> Result<Option<(Transcript, TranscriptSource)>> {
    captions::fetch_captions_with_progress(url, workdir, lang, on_progress)
}

/// Same as the non-`media` version, but falls back to local Whisper
/// transcription (via `transcriber`) when no captions exist, so this
/// always returns `Some` for any reachable, non-empty audio/video source.
#[cfg(feature = "media")]
pub fn fetch_transcript(
    url: &str,
    workdir: &Path,
    lang: &str,
    transcriber: &dyn Transcriber,
) -> Result<(Transcript, TranscriptSource)> {
    fetch_transcript_with_progress(url, workdir, lang, transcriber, &mut |_| {})
}

/// Same as [`fetch_transcript`], but reports each stage (checking captions,
/// downloading audio, transcribing) through `on_progress` so a caller can
/// surface live status instead of a silent multi-second/minute wait.
#[cfg(feature = "media")]
pub fn fetch_transcript_with_progress(
    input: &str,
    workdir: &Path,
    lang: &str,
    transcriber: &dyn Transcriber,
    on_progress: &mut dyn FnMut(&str),
) -> Result<(Transcript, TranscriptSource)> {
    let source = MediaSource::parse(input);
    if matches!(source, MediaSource::Url(_)) {
        if let Some(result) =
            captions::fetch_captions_with_progress(input, workdir, lang, on_progress)?
        {
            return Ok(result);
        }
        on_progress("No captions available — falling back to local transcription.");
    } else {
        on_progress("Reading local media file...");
    }
    let wav_path = ingest::fetch_audio_with_progress(&source, workdir, on_progress)?;
    // Route whisper.cpp's own periodic percent updates through the
    // caller's plain-text progress channel so the UI can show
    // "Transcribing 3:24 of audio with Whisper… 42%" rather than a
    // single-message "…(this can take a while)…" followed by minutes
    // of silence.
    let transcript = transcriber.transcribe_with_progress(&wav_path, &mut |progress| {
        on_progress(&progress.message);
    })?;
    on_progress("Transcription complete.");
    let _ = std::fs::remove_file(&wav_path);
    let source = match transcriber.engine() {
        SpeechEngine::Whisper => TranscriptSource::Whisper,
        SpeechEngine::Cohere => TranscriptSource::Cohere,
    };
    Ok((transcript, source))
}
