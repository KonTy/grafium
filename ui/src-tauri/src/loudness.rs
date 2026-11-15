//! EBU R128 loudness measurement and the gain needed to reach a target.
//!
//! Analysis decodes the audio once, off the playback path, and keeps only a few
//! numbers. Playback never waits for it.

use ebur128::{EbuR128, Mode};
use serde::{Deserialize, Serialize};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const TARGET_LUFS: f64 = -16.0;
/// Peak ceiling used when boosting, so a boost cannot clip.
pub const TRUE_PEAK_CEILING_DB: f64 = -1.0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Loudness {
    pub integrated_lufs: f64,
    pub true_peak_db: f64,
    pub duration_secs: f64,
}

impl Loudness {
    /// Gain (dB) that brings the measurement to the target, never exceeding the
    /// true-peak ceiling.
    pub fn gain_db(&self, target: f64) -> f64 {
        let wanted = target - self.integrated_lufs;
        wanted.min(TRUE_PEAK_CEILING_DB - self.true_peak_db)
    }
}

pub fn measure(source: Box<dyn MediaSource>, extension: Option<&str>) -> Result<Loudness, String> {
    let stream = MediaSourceStream::new(source, Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = extension {
        hint.with_extension(extension);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported media format: {e}"))?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or("No audio track found")?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unsupported audio codec: {e}"))?;

    let mut meter: Option<EbuR128> = None;
    let mut samples: Option<SampleBuffer<f32>> = None;
    let mut frames: u64 = 0;
    let mut rate = 0u32;

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(format!("Could not read media: {e}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // A damaged packet should not fail a whole analysis.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(format!("Could not decode audio: {e}")),
        };
        let spec = *decoded.spec();
        let channels = spec.channels.count() as u32;
        if meter.is_none() {
            rate = spec.rate;
            meter = Some(
                EbuR128::new(channels, rate, Mode::I | Mode::TRUE_PEAK)
                    .map_err(|e| format!("Loudness meter failed: {e}"))?,
            );
        }
        let buffer = samples.get_or_insert_with(|| {
            SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)
        });
        if (buffer.capacity() as u64) < decoded.capacity() as u64 * channels as u64 {
            *buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        }
        buffer.copy_interleaved_ref(decoded);
        let meter = meter.as_mut().unwrap();
        meter
            .add_frames_f32(buffer.samples())
            .map_err(|e| format!("Loudness meter failed: {e}"))?;
        frames += (buffer.samples().len() as u64) / channels as u64;
    }

    let meter = meter.ok_or("The file contains no decodable audio")?;
    let integrated = meter
        .loudness_global()
        .map_err(|e| format!("Loudness meter failed: {e}"))?;
    if !integrated.is_finite() {
        return Err("The file is silent; there is nothing to normalize".into());
    }
    let mut peak = 0.0f64;
    for channel in 0..meter.channels() {
        peak = peak.max(meter.true_peak(channel).unwrap_or(0.0));
    }
    Ok(Loudness {
        integrated_lufs: integrated,
        true_peak_db: 20.0 * peak.max(1e-9).log10(),
        duration_secs: frames as f64 / rate.max(1) as f64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn wav(amplitude: f32, seconds: u32) -> Vec<u8> {
        let rate = 48_000u32;
        let total = rate * seconds;
        let mut data = Vec::new();
        for n in 0..total {
            let v = (amplitude
                * (2.0 * std::f32::consts::PI * 997.0 * n as f32 / rate as f32).sin()
                * i16::MAX as f32) as i16;
            data.extend_from_slice(&v.to_le_bytes());
            data.extend_from_slice(&v.to_le_bytes());
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 4).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        out
    }

    #[test]
    fn a_stereo_997hz_tone_at_minus_23_dbfs_measures_minus_23_lufs() {
        let amplitude = 10f32.powf(-23.0 / 20.0);
        let loudness = measure(Box::new(Cursor::new(wav(amplitude, 5))), Some("wav")).unwrap();
        assert!((loudness.integrated_lufs + 23.0).abs() < 0.3, "{loudness:?}");
        assert!((loudness.duration_secs - 5.0).abs() < 0.05);
    }

    #[test]
    fn gain_reaches_the_target_but_never_clips() {
        let quiet = Loudness { integrated_lufs: -23.0, true_peak_db: -12.0, duration_secs: 1.0 };
        assert!((quiet.gain_db(TARGET_LUFS) - 7.0).abs() < 1e-9);
        let peaky = Loudness { integrated_lufs: -23.0, true_peak_db: -3.0, duration_secs: 1.0 };
        assert!((peaky.gain_db(TARGET_LUFS) - 2.0).abs() < 1e-9);
        let loud = Loudness { integrated_lufs: -9.0, true_peak_db: -0.1, duration_secs: 1.0 };
        assert!((loud.gain_db(TARGET_LUFS) + 7.0).abs() < 1e-9);
    }

    #[test]
    fn silence_is_reported_not_normalized() {
        assert!(measure(Box::new(Cursor::new(wav(0.0, 2))), Some("wav")).is_err());
    }
}
