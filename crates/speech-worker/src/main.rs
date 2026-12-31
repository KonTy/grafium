//! Child process that transcribes speech with transcribe.cpp. The application's
//! native supervisor starts it, limits it and stops it; see `model_runtime::speech`.

mod audio;

use std::io;
use std::path::{Path, PathBuf};

use model_runtime::protocol::{self, Response};
use model_runtime::speech::{SpeechRequest, SpeechWorkerOutput, SpeechWorkerRequest};
use model_runtime::supervisor::{exit_without_native_cleanup, start_parent_watchdog};
use model_runtime::transcription::{TranscribeProgress, Transcript, TranscriptSegment};
use transcribe_cpp::{
    Backend, Error, Model, ModelOptions, RunOptions, SessionOptions, TimestampKind,
};

type Reply = Response<SpeechWorkerOutput, TranscribeProgress>;

struct Loaded {
    path: PathBuf,
    model: Model,
}

fn main() {
    if let Err(error) = start_parent_watchdog() {
        eprintln!("speech worker: cannot monitor parent: {error}");
        exit_without_native_cleanup(3);
    }
    let mut loaded = None;
    let code = loop {
        let request = match protocol::read_frame::<SpeechWorkerRequest>(
            &mut io::stdin().lock(),
            protocol::DEFAULT_REQUEST_LIMIT,
        ) {
            Ok(Some(SpeechWorkerRequest::Speech(request))) => request,
            Ok(Some(SpeechWorkerRequest::Shutdown) | None) => break 0,
            Err(error) => {
                eprintln!("speech worker: cannot read request: {error}");
                break 2;
            }
        };
        let (output, error) = match transcribe(&mut loaded, &request) {
            Ok(transcript) => (Some(SpeechWorkerOutput::Speech(transcript)), None),
            Err(error) => (None, Some(error)),
        };
        if !reply(&Reply {
            output,
            error,
            progress: None,
        }) {
            break 2;
        }
    };
    exit_without_native_cleanup(code);
}

fn reply(message: &Reply) -> bool {
    let result = protocol::write_frame(
        &mut io::stdout().lock(),
        message,
        protocol::DEFAULT_RESPONSE_LIMIT,
    );
    if let Err(error) = &result {
        eprintln!("speech worker: cannot write response: {error}");
    }
    result.is_ok()
}

fn report(percent: usize, message: String) {
    reply(&Reply {
        output: None,
        error: None,
        progress: Some(TranscribeProgress {
            percent: percent.min(100) as u8,
            message,
        }),
    });
}

/// Must match the instruction sets enabled in `.cargo/config.toml`.
fn check_cpu() -> Result<(), String> {
    #[cfg(target_arch = "x86_64")]
    if !(is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
        && is_x86_feature_detected!("bmi2"))
    {
        return Err(
            "Cohere Transcribe needs a processor with AVX2 (2013 or newer). Choose a Whisper model instead."
                .into(),
        );
    }
    Ok(())
}

fn load(slot: &mut Option<Loaded>, path: &Path) -> Result<Model, String> {
    if let Some(loaded) = slot.as_ref().filter(|loaded| loaded.path == path) {
        return Ok(loaded.model.clone());
    }
    check_cpu()?;
    *slot = None;
    let model = Model::load_with(
        path,
        &ModelOptions {
            backend: Backend::Cpu,
            ..Default::default()
        },
    )
    .map_err(|error| format!("Could not load speech model {}: {error}", path.display()))?;
    *slot = Some(Loaded {
        path: path.to_path_buf(),
        model: model.clone(),
    });
    Ok(model)
}

fn transcribe(slot: &mut Option<Loaded>, request: &SpeechRequest) -> Result<Transcript, String> {
    let samples = read_wav(&request.wav_path)?;
    let model = load(slot, &request.model_path)?;
    let language = language(&model, request.language.as_deref())?;
    let mut session = model
        .session_with(&SessionOptions {
            n_threads: request.threads,
            ..Default::default()
        })
        .map_err(|error| format!("Could not start speech model: {error}"))?;
    let options = RunOptions {
        timestamps: TimestampKind::Word,
        language,
        ..Default::default()
    };

    let mut segments = Vec::new();
    for range in audio::pieces(&samples) {
        let percent = range.start * 100 / samples.len();
        report(
            percent,
            format!("Transcribing with Cohere on CPU… {percent}%"),
        );
        if audio::is_silent(&samples[range.clone()]) {
            continue;
        }
        let offset_ms = to_ms(range.start);
        let end_ms = to_ms(range.end);
        let result = match session.run(&samples[range], &options) {
            Ok(result) => result,
            // Too little audio to hold a word, such as a trailing sliver.
            Err(Error::InputTooShort(_)) => continue,
            // Music and noise can make the model repeat itself. Keep what it
            // produced rather than losing the whole recording.
            Err(
                Error::OutputTruncated { partial, .. } | Error::OutputRepetition { partial, .. },
            ) => match partial {
                Some(partial) => *partial,
                None => continue,
            },
            Err(error) => return Err(format!("Transcription failed: {error}")),
        };
        let words: Vec<_> = result
            .words
            .into_iter()
            .map(|word| audio::TimedWord {
                start_ms: word.t0_ms,
                end_ms: word.t1_ms,
                text: word.text,
            })
            .collect();
        if words.is_empty() && !result.text.trim().is_empty() {
            segments.push(TranscriptSegment {
                start_ms: offset_ms,
                end_ms,
                text: result.text.trim().to_string(),
            });
        } else {
            segments.extend(audio::segments(&words, offset_ms));
        }
    }
    report(100, "Transcribing with Cohere on CPU… 100%".into());
    Ok(Transcript::from_segments(segments))
}

/// Accepts "en" and regional forms such as "en-US"; blank means auto-detect.
fn language(model: &Model, requested: Option<&str>) -> Result<Option<String>, String> {
    let Some(code) = requested
        .and_then(|value| value.trim().split(['-', '_']).next())
        .filter(|code| !code.is_empty() && !code.eq_ignore_ascii_case("auto"))
        .map(str::to_lowercase)
    else {
        return Ok(None);
    };
    let supported = model
        .capabilities()
        .map_err(|error| format!("Could not read the speech model's languages: {error}"))?
        .languages;
    if supported.contains(&code) {
        Ok(Some(code))
    } else {
        Err(format!(
            "This Cohere model does not support the language \"{code}\". It supports: {}. \
             Choose a Whisper model for other languages.",
            supported.join(", ")
        ))
    }
}

fn to_ms(sample: usize) -> i64 {
    (sample * 1000 / audio::SAMPLE_RATE) as i64
}

fn read_wav(path: &Path) -> Result<Vec<f32>, String> {
    let failed = |error: hound::Error| format!("Could not read audio {}: {error}", path.display());
    let mut reader = hound::WavReader::open(path).map_err(failed)?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate as usize != audio::SAMPLE_RATE {
        return Err("Speech audio must be 16 kHz mono".into());
    }
    reader
        .samples::<i16>()
        .map(|sample| sample.map(|value| f32::from(value) / 32768.0))
        .collect::<Result<_, _>>()
        .map_err(failed)
}
