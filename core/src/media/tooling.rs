//! Friendly "please install X" errors for the external CLI tools the
//! `media` module shells out to (`yt-dlp`, `ffmpeg`).
//!
//! [`std::process::Command::output`] returns a raw
//! [`std::io::Error`] when the binary itself can't be found (as opposed to
//! the binary running and failing, which is a different error path). That
//! raw OS error (`No such file or directory (os error 2)`) is not helpful to
//! a Grafium user who has no idea `yt-dlp`/`ffmpeg` is a CLI tool at all —
//! [`missing_tool_error`] turns it into a one-line, actionable message,
//! falling back to the raw OS error for any other spawn failure (e.g.
//! permission denied) so nothing is hidden.

use std::ffi::OsStr;
use std::process::{Command, Stdio};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::error::CoreError;

/// Desktop browsers whose cookies `yt-dlp` can read, as
/// `(executable on PATH, --cookies-from-browser name)`. Ordered by
/// preference, privacy-focused browsers first. `yt-dlp` accepts only its own
/// short names, not distro executable names such as `google-chrome-stable`.
const COOKIE_BROWSERS: &[(&str, &str)] = &[
    ("brave", "brave"),
    ("brave-browser", "brave"),
    ("firefox", "firefox"),
    ("chromium", "chromium"),
    ("chromium-browser", "chromium"),
    ("vivaldi", "vivaldi"),
    ("vivaldi-stable", "vivaldi"),
    ("opera", "opera"),
    ("microsoft-edge", "edge"),
    ("microsoft-edge-stable", "edge"),
    ("msedge", "edge"),
    ("google-chrome", "chrome"),
    ("google-chrome-stable", "chrome"),
    ("chrome", "chrome"),
];

/// Lowercase fragments of `yt-dlp` errors that mean the site wants a signed-in
/// session (bot check, age gate, private or members-only media). Other failures
/// — network errors, unsupported URLs — never read browser cookies.
const SIGN_IN_MARKERS: &[&str] = &[
    "sign in to confirm",
    "--cookies",
    "login required",
    "login_required",
    "requires authentication",
    "age-restricted",
    "confirm your age",
    "members-only",
    "join this channel",
    "private video",
    "video is private",
];

/// Returns the `--cookies-from-browser` name of the first supported desktop
/// browser on `PATH`. Always `None` on Android, which has no desktop browser
/// profiles for `yt-dlp` to read.
pub(crate) fn detect_browser_for_yt_dlp() -> Option<&'static str> {
    if cfg!(target_os = "android") {
        return None;
    }
    std::env::var_os("PATH").and_then(|path| detect_browser_for_yt_dlp_path(&path))
}

pub(crate) fn detect_browser_for_yt_dlp_path(path_env: &OsStr) -> Option<&'static str> {
    COOKIE_BROWSERS
        .iter()
        .find(|(executable, _)| executable_in_path(path_env, executable))
        .map(|(_, yt_dlp_name)| *yt_dlp_name)
}

/// Whether a failed `yt-dlp` run's stderr says the media needs sign-in.
pub(crate) fn needs_sign_in(stderr: &[u8]) -> bool {
    let stderr = String::from_utf8_lossy(stderr).to_lowercase();
    SIGN_IN_MARKERS.iter().any(|marker| stderr.contains(marker))
}

fn executable_in_path(path_env: &OsStr, name: &str) -> bool {
    let names = if cfg!(windows) {
        vec![name.to_string(), format!("{name}.exe")]
    } else {
        vec![name.to_string()]
    };

    for dir in std::env::split_paths(path_env) {
        for candidate_name in &names {
            let Ok(metadata) = std::fs::metadata(dir.join(candidate_name)) else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            #[cfg(unix)]
            if metadata.permissions().mode() & 0o111 != 0 {
                return true;
            }
            #[cfg(not(unix))]
            return true;
        }
    }
    false
}

/// Runs `yt-dlp <base_args> <url>`. If that fails because the site wants a
/// signed-in session, retries once with the cookies of the first installed
/// desktop browser (and, when `include_youtube_extract_args`, YouTube's
/// embedded player client). Any other failure is returned unchanged.
pub(crate) fn yt_dlp_with_browser_fallback(
    base_args: &[String],
    url: &str,
    include_youtube_extract_args: bool,
) -> std::io::Result<std::process::Output> {
    let output = Command::new("yt-dlp")
        .args(base_args)
        .arg(url)
        .stdin(Stdio::null())
        .output()?;
    if output.status.success() || !needs_sign_in(&output.stderr) {
        return Ok(output);
    }

    let Some(browser) = detect_browser_for_yt_dlp() else {
        return Ok(output);
    };

    let mut retry = Command::new("yt-dlp");
    retry.args(base_args);
    if include_youtube_extract_args {
        retry.args(["--extractor-args", "youtube:player_client=web_embedded"]);
    }
    retry
        .args(["--cookies-from-browser", browser])
        .arg(url)
        .stdin(Stdio::null())
        .output()
}

/// Builds the error returned when spawning `tool` fails. When `err` is
/// specifically "binary not found" (the common case: the tool just isn't
/// installed), returns a message telling the user how to install it instead
/// of a raw OS error string.
pub(crate) fn missing_tool_error(tool: &str, install_hint: &str, err: std::io::Error) -> CoreError {
    if err.kind() == std::io::ErrorKind::NotFound {
        CoreError::Other(format!(
            "{tool} is not installed (or not on your PATH). {install_hint}"
        ))
    } else {
        CoreError::Other(format!("failed to launch {tool}: {err}"))
    }
}

pub(crate) const YT_DLP_INSTALL_HINT: &str =
    "Install it and try again — see https://github.com/yt-dlp/yt-dlp#installation \
     (e.g. `pip install yt-dlp`, `brew install yt-dlp`, or your OS package manager).";

pub(crate) const FFMPEG_INSTALL_HINT: &str =
    "Install it and try again — see https://ffmpeg.org/download.html \
     (e.g. `apt install ffmpeg`, `brew install ffmpeg`, or your OS package manager).";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_tool_error_gives_install_instructions_when_binary_not_found() {
        let err = std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory");
        let msg = missing_tool_error("yt-dlp", YT_DLP_INSTALL_HINT, err).to_string();

        assert!(msg.contains("yt-dlp is not installed"), "{msg}");
        assert!(msg.contains("yt-dlp#installation"), "{msg}");
    }

    #[test]
    fn missing_tool_error_falls_back_to_raw_error_for_other_failures() {
        let err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
        let msg = missing_tool_error("ffmpeg", FFMPEG_INSTALL_HINT, err).to_string();

        assert!(msg.contains("failed to launch ffmpeg"), "{msg}");
        assert!(msg.contains("denied"), "{msg}");
        assert!(!msg.contains("is not installed"), "{msg}");
    }

    fn path_with_executables(names: &[&str]) -> (tempfile::TempDir, std::ffi::OsString) {
        let temp = tempfile::tempdir().unwrap();
        for name in names {
            let file = temp.path().join(name);
            std::fs::write(&file, "#!/bin/sh\nexit 0\n").unwrap();
            #[cfg(unix)]
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let path = std::env::join_paths(std::iter::once(temp.path())).unwrap();
        (temp, path)
    }

    #[test]
    fn detect_browser_prefers_privacy_browsers_and_returns_yt_dlp_names() {
        let (_temp, path) = path_with_executables(&["google-chrome-stable", "firefox"]);
        assert_eq!(detect_browser_for_yt_dlp_path(&path), Some("firefox"));

        let (_temp, path) = path_with_executables(&["google-chrome-stable"]);
        assert_eq!(detect_browser_for_yt_dlp_path(&path), Some("chrome"));

        let (_temp, path) = path_with_executables(&["brave-browser", "firefox"]);
        assert_eq!(detect_browser_for_yt_dlp_path(&path), Some("brave"));

        let (_temp, path) = path_with_executables(&["microsoft-edge-stable"]);
        assert_eq!(detect_browser_for_yt_dlp_path(&path), Some("edge"));
    }

    #[test]
    fn detect_browser_ignores_missing_and_non_executable_files() {
        let (_temp, path) = path_with_executables(&[]);
        assert_eq!(detect_browser_for_yt_dlp_path(&path), None);

        #[cfg(unix)]
        {
            let temp = tempfile::tempdir().unwrap();
            std::fs::write(temp.path().join("firefox"), "").unwrap();
            std::fs::set_permissions(
                temp.path().join("firefox"),
                std::fs::Permissions::from_mode(0o644),
            )
            .unwrap();
            let path = std::env::join_paths(std::iter::once(temp.path())).unwrap();
            assert_eq!(detect_browser_for_yt_dlp_path(&path), None);
        }
    }

    #[test]
    fn needs_sign_in_only_for_authentication_failures() {
        for stderr in [
            "ERROR: [youtube] abc: Sign in to confirm you\u{2019}re not a bot. Use --cookies-from-browser or --cookies for the authentication.",
            "ERROR: [youtube] abc: Sign in to confirm your age. This video may be inappropriate for some users.",
            "ERROR: [youtube] abc: Private video. Sign in if you've been granted access to this video",
            "ERROR: [youtube] abc: Join this channel to get access to members-only content like this video",
            "ERROR: [vimeo] 123: Login required",
        ] {
            assert!(needs_sign_in(stderr.as_bytes()), "{stderr}");
        }
        for stderr in [
            "ERROR: Unsupported URL: https://example.com/",
            "ERROR: [youtube] abc: Video unavailable",
            "ERROR: Unable to download webpage: <urlopen error [Errno -3] Temporary failure in name resolution>",
            "",
        ] {
            assert!(!needs_sign_in(stderr.as_bytes()), "{stderr}");
        }
    }
}
