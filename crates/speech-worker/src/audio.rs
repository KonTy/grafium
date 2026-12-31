//! Splits long recordings at quiet moments and groups timed words into segments.

use model_runtime::transcription::TranscriptSegment;

pub const SAMPLE_RATE: usize = 16_000;
/// The model is only reliable on short audio; its own splitter uses 35 s too.
const MAX_PIECE: usize = 35 * SAMPLE_RATE;
const SEARCH: usize = 5 * SAMPLE_RATE;
const WINDOW: usize = SAMPLE_RATE / 10;
const MAX_SEGMENT_MS: i64 = 15_000;
/// About -54 dBFS, well below quiet speech.
const SILENCE_PEAK: f32 = 0.002;

pub struct TimedWord {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

/// Sample ranges covering `samples`, each at most 35 s, cut where it is quietest.
pub fn pieces(samples: &[f32]) -> Vec<std::ops::Range<usize>> {
    let mut ranges = Vec::new();
    let mut start = 0;
    while samples.len() - start > MAX_PIECE {
        let search = start + MAX_PIECE - SEARCH;
        let quietest = samples[search..start + MAX_PIECE]
            .chunks_exact(WINDOW)
            .map(|window| window.iter().map(|s| s * s).sum::<f32>())
            .enumerate()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(index, _)| index);
        let end = search + quietest * WINDOW + WINDOW / 2;
        ranges.push(start..end);
        start = end;
    }
    if start < samples.len() {
        ranges.push(start..samples.len());
    }
    ranges
}

/// The model invents words when it is given silence.
pub fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|sample| sample.abs() < SILENCE_PEAK)
}

fn is_cjk(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}')
}

/// One segment per sentence, or about 15 s when a sentence runs on.
pub fn segments(words: &[TimedWord], offset_ms: i64) -> Vec<TranscriptSegment> {
    let mut segments = Vec::new();
    let mut current: Option<TranscriptSegment> = None;
    for word in words {
        let text = word.text.trim();
        if text.is_empty() {
            continue;
        }
        let segment = current.get_or_insert_with(|| TranscriptSegment {
            start_ms: word.start_ms + offset_ms,
            end_ms: word.end_ms + offset_ms,
            text: String::new(),
        });
        let joined = segment.text.chars().last().is_some_and(is_cjk)
            && text.chars().next().is_some_and(is_cjk);
        if !segment.text.is_empty() && !joined {
            segment.text.push(' ');
        }
        segment.text.push_str(text);
        segment.end_ms = segment.end_ms.max(word.end_ms + offset_ms);
        if text.ends_with(['.', '?', '!', '。', '？', '！'])
            || segment.end_ms - segment.start_ms >= MAX_SEGMENT_MS
        {
            segments.extend(current.take());
        }
    }
    segments.extend(current);
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(start_ms: i64, end_ms: i64, text: &str) -> TimedWord {
        TimedWord {
            start_ms,
            end_ms,
            text: text.into(),
        }
    }

    #[test]
    fn long_audio_is_cut_at_silence_without_losing_samples() {
        let mut samples = vec![0.5; 100 * SAMPLE_RATE];
        let quiet = 32 * SAMPLE_RATE;
        samples[quiet..quiet + WINDOW].fill(0.0);
        let ranges = pieces(&samples);
        assert_eq!(ranges[0], 0..quiet + WINDOW / 2);
        assert!(ranges.windows(2).all(|pair| pair[0].end == pair[1].start));
        assert_eq!(ranges.last().unwrap().end, samples.len());
        assert!(ranges.iter().all(|range| range.len() <= MAX_PIECE));
        assert!(pieces(&[]).is_empty());
        assert_eq!(pieces(&samples[..SAMPLE_RATE]), vec![0..SAMPLE_RATE]);
    }

    #[test]
    fn only_near_silence_is_skipped() {
        assert!(is_silent(&[0.0, 0.001, -0.001]));
        assert!(!is_silent(&[0.0, -0.01]));
    }

    #[test]
    fn words_become_offset_sentences() {
        let words = [
            word(0, 400, "Hello"),
            word(400, 900, "there."),
            word(1000, 1500, "Next"),
        ];
        let result = segments(&words, 30_000);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].text, "Hello there.");
        assert_eq!((result[0].start_ms, result[0].end_ms), (30_000, 30_900));
        assert_eq!(result[1].text, "Next");
    }

    #[test]
    fn run_on_speech_is_split_and_chinese_has_no_spaces() {
        let words: Vec<_> = (0..40)
            .map(|i| word(i * 1000, i * 1000 + 900, "and"))
            .collect();
        assert_eq!(segments(&words, 0).len(), 3);
        let chinese = segments(
            &[word(0, 10, "你"), word(10, 20, "好"), word(20, 30, "。")],
            0,
        );
        assert_eq!(chinese[0].text, "你好。");
    }
}
