//! Messages for the separate speech worker executable (`crates/speech-worker`).
//!
//! It runs models whisper.cpp cannot, in its own program because each engine
//! brings its own GGML build and they must not share a process.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::transcription::Transcript;

pub const EXECUTABLE_NAME: &str = if cfg!(windows) {
    "grafium-speech-worker.exe"
} else {
    "grafium-speech-worker"
};

/// Which engine can run a speech model file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechEngine {
    Whisper,
    Cohere,
}

impl SpeechEngine {
    pub fn for_file_name(file_name: &str) -> Self {
        if file_name.to_lowercase().contains("cohere-transcribe") {
            Self::Cohere
        } else {
            Self::Whisper
        }
    }

    pub fn for_model(path: &Path) -> Self {
        Self::for_file_name(&path.file_name().unwrap_or_default().to_string_lossy())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechRequest {
    pub model_path: PathBuf,
    pub language: Option<String>,
    pub wav_path: PathBuf,
    pub threads: i32,
}

/// Same wire form as the matching `native::worker::WorkerRequest` variants.
#[derive(Debug, Serialize, Deserialize)]
pub enum SpeechWorkerRequest {
    Speech(SpeechRequest),
    Shutdown,
}

/// Same wire form as the matching `native::worker::WorkerOutput` variant.
#[derive(Debug, Serialize, Deserialize)]
pub enum SpeechWorkerOutput {
    Speech(Transcript),
}

/// Looks beside the application, in the Linux package's private directory, then
/// where a development build leaves it.
pub fn find_executable(application: &Path) -> Option<PathBuf> {
    let directory = application.parent()?;
    [
        directory.join(EXECUTABLE_NAME),
        directory.join("../lib/Grafium").join(EXECUTABLE_NAME),
        directory.join("bundled-libs").join(EXECUTABLE_NAME),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_follows_the_model_file_name() {
        for (name, engine) in [
            ("cohere-transcribe-2.0-nano-Q8_0.gguf", SpeechEngine::Cohere),
            ("Cohere-Transcribe-2.0-Q4_K_M.gguf", SpeechEngine::Cohere),
            ("ggml-large-v3-turbo.bin", SpeechEngine::Whisper),
            ("whisper-large-v3-q5_0.gguf", SpeechEngine::Whisper),
        ] {
            assert_eq!(SpeechEngine::for_file_name(name), engine, "{name}");
        }
    }

    #[test]
    fn executable_is_found_beside_the_app_or_in_the_package_directory() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("bin/grafium");
        std::fs::create_dir_all(root.path().join("bin")).unwrap();
        std::fs::create_dir_all(root.path().join("lib/Grafium")).unwrap();
        assert_eq!(find_executable(&app), None);
        std::fs::write(root.path().join("lib/Grafium").join(EXECUTABLE_NAME), b"").unwrap();
        assert!(find_executable(&app).is_some());
        let beside = root.path().join("bin").join(EXECUTABLE_NAME);
        std::fs::write(&beside, b"").unwrap();
        assert_eq!(find_executable(&app), Some(beside));
    }
}
