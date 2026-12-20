//! Media ingestion: turn a remote URL or local file into a normalized
//! 16kHz mono WAV ready for transcription.
//!
//! Both steps shell out to external tools rather than reimplementing them in
//! Rust — both are the de facto standard for their job and are already
//! present in this environment:
//!   * `yt-dlp` — downloads/extracts audio from YouTube and hundreds of
//!     other sites, handling all their quirks so we don't have to.
//!   * `ffmpeg` — normalizes *any* input (downloaded or local, whatever
//!     container/codec it's in) to the exact PCM format whisper.cpp expects,
//!     so `transcribe` never has to deal with format differences between a
//!     remote video and a local file.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{CoreError, Result};
use crate::media::tooling;

/// Where the source media came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaSource {
    /// A remote URL (YouTube or any site `yt-dlp` supports).
    Url(String),
    /// A file already on disk.
    LocalFile(PathBuf),
}

impl MediaSource {
    /// Classifies `input` as a URL or local path, whichever it looks like.
    pub fn parse(input: &str) -> Self {
        let trimmed = input.trim();
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            MediaSource::Url(trimmed.to_string())
        } else {
            MediaSource::LocalFile(PathBuf::from(trimmed))
        }
    }
}

#[cfg(test)]
mod media_source_tests {
    use super::MediaSource;
    use std::path::PathBuf;

    #[test]
    fn local_paths_with_spaces_stay_local_files() {
        assert_eq!(
            MediaSource::parse("/run/media/blin/6TWDBACKUP/old_backup/4 Easy STROBE EFFECTS.webm"),
            MediaSource::LocalFile(PathBuf::from(
                "/run/media/blin/6TWDBACKUP/old_backup/4 Easy STROBE EFFECTS.webm"
            ))
        );
    }
}

/// Downloads (if remote) and normalizes `source` into a 16kHz mono 16-bit
/// PCM WAV file inside `workdir`, returning its path.
///
/// `workdir` is created if it doesn't exist and is safe to reuse across
/// multiple calls — each call gets a unique filename so concurrent/repeated
/// ingestions never collide.
pub fn fetch_audio(source: &MediaSource, workdir: &Path) -> Result<PathBuf> {
    fetch_audio_with_progress(source, workdir, &mut |_| {})
}

/// Same as [`fetch_audio`], but reports each step (download vs. reuse of a
/// local file, then the ffmpeg normalization pass) through `on_progress` so
/// a caller can show what's happening during what can be a slow download.
pub fn fetch_audio_with_progress(
    source: &MediaSource,
    workdir: &Path,
    on_progress: &mut dyn FnMut(&str),
) -> Result<PathBuf> {
    std::fs::create_dir_all(workdir)?;
    let job_id = uuid::Uuid::new_v4();

    let raw_path = match source {
        MediaSource::Url(url) => {
            on_progress("Downloading audio via yt-dlp...");
            download_audio(url, workdir, &job_id.to_string())?
        }
        MediaSource::LocalFile(path) => {
            if !path.exists() {
                return Err(CoreError::NotFound(format!(
                    "Media file not found: {}",
                    path.display()
                )));
            }
            path.clone()
        }
    };

    on_progress("Converting audio to the format Whisper expects...");
    let wav_path = workdir.join(format!("{job_id}.wav"));
    normalize_to_wav(&raw_path, &wav_path)?;

    // Clean up the intermediate download — never the caller's own local file.
    if matches!(source, MediaSource::Url(_)) {
        let _ = std::fs::remove_file(&raw_path);
    }

    Ok(wav_path)
}

/// Downloads the best available audio stream for `url` via `yt-dlp`, letting
/// it choose the container (m4a/opus/webm/...); `normalize_to_wav` handles
/// turning whatever comes out into whisper's expected format, so this
/// function doesn't need to care which one it got.
fn download_audio(url: &str, workdir: &Path, job_id: &str) -> Result<PathBuf> {
    let output_template = workdir.join(format!("{job_id}.%(ext)s"));
    let base_args = vec![
        "-f".to_string(),
        "bestaudio/best".to_string(),
        "--no-playlist".to_string(),
        "-o".to_string(),
        output_template.to_string_lossy().to_string(),
    ];
    let output = tooling::yt_dlp_with_browser_fallback(&base_args, url, false)
        .map_err(|e| tooling::missing_tool_error("yt-dlp", tooling::YT_DLP_INSTALL_HINT, e))?;
    if !output.status.success() {
        return Err(CoreError::Other(format!(
            "yt-dlp failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }

    // yt-dlp picks the extension itself; find whatever file it produced.
    let prefix = format!("{job_id}.");
    std::fs::read_dir(workdir)?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.starts_with(&prefix))
                .unwrap_or(false)
        })
        .ok_or_else(|| CoreError::Other("yt-dlp did not produce an output file".to_string()))
}

/// Re-encodes `input` (any format ffmpeg understands) to 16kHz mono 16-bit
/// PCM WAV at `output` — the exact format whisper.cpp requires.
fn normalize_to_wav(input: &Path, output: &Path) -> Result<()> {
    let result = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-i",
            &input.to_string_lossy(),
            "-ar",
            "16000",
            "-ac",
            "1",
            "-c:a",
            "pcm_s16le",
            &output.to_string_lossy(),
        ])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| tooling::missing_tool_error("ffmpeg", tooling::FFMPEG_INSTALL_HINT, e))?;
    if !result.status.success() {
        return Err(CoreError::Other(format!(
            "ffmpeg failed ({}): {}",
            result.status,
            stderr_tail(&result.stderr, 1000)
        )));
    }
    Ok(())
}

fn stderr_tail(stderr: &[u8], max_chars: usize) -> String {
    let text = String::from_utf8_lossy(stderr);
    let trimmed = text.trim();
    let len = trimmed.chars().count();
    if len <= max_chars {
        return trimmed.to_string();
    }
    let tail: String = trimmed
        .chars()
        .rev()
        .take(max_chars.saturating_sub(3))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("...{tail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_classifies_urls_vs_local_paths() {
        assert_eq!(
            MediaSource::parse("https://www.youtube.com/watch?v=abc123"),
            MediaSource::Url("https://www.youtube.com/watch?v=abc123".to_string())
        );
        assert_eq!(
            MediaSource::parse("http://example.com/video.mp4"),
            MediaSource::Url("http://example.com/video.mp4".to_string())
        );
        assert_eq!(
            MediaSource::parse("/home/user/video.mp4"),
            MediaSource::LocalFile(PathBuf::from("/home/user/video.mp4"))
        );
        assert_eq!(
            MediaSource::parse("  ./relative/clip.mov  "),
            MediaSource::LocalFile(PathBuf::from("./relative/clip.mov"))
        );
    }

    #[test]
    fn fetch_audio_reports_missing_local_file() {
        let workdir = tempfile::tempdir().unwrap();
        let source = MediaSource::LocalFile(PathBuf::from("/nonexistent/path/video.mp4"));
        let result = fetch_audio(&source, workdir.path());
        assert!(matches!(result, Err(CoreError::NotFound(_))));
    }

    #[test]
    fn stderr_tail_is_bounded_and_char_safe() {
        let stderr = "é".repeat(1200);
        let tail = stderr_tail(stderr.as_bytes(), 1000);
        assert!(tail.starts_with("..."));
        assert!(tail.chars().count() <= 1000);
    }
}
