//! Personal handwriting training dataset and instant correction memory.
//!
//! Stores user-labelled line crops, raw stylus strokes (`(x, y, t, pressure)`),
//! and ongoing Turn-to-text corrections inside `<graph>/.grafium/handwriting-training/`.
//! The saved line crops + `samples.jsonl` feed Desktop TrOCR LoRA fine-tuning,
//! while `corrections.json` applies learned word-level fixes immediately on-device.

use crate::{err, layout, GrayImage, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const SAMPLES_DIR: &str = "samples";
const SAMPLES_JSONL: &str = "samples.jsonl";
const CORRECTIONS_JSON: &str = "corrections.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingStats {
    pub sample_count: usize,
    pub calibration_count: usize,
    pub correction_count: usize,
    pub learned_words: usize,
    pub dataset_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleRecord {
    pub id: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub predicted: Option<String>,
    pub source: String,
    pub created_at: u64,
    pub image: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strokes: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct CorrectionStore {
    /// Lowercased misread word -> learned replacement (preserving target spelling).
    words: HashMap<String, CorrectionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CorrectionEntry {
    replacement: String,
    count: u32,
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn crop_ink(img: &GrayImage, pad: u32) -> GrayImage {
    let (w, h) = (img.width, img.height);
    let mut x0 = w;
    let mut y0 = h;
    let mut x1 = 0u32;
    let mut y1 = 0u32;
    for y in 0..h {
        let row = (y * w) as usize;
        for x in 0..w {
            if img.data[row + x as usize] < 230 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return img.clone();
    }
    img.crop(
        x0.saturating_sub(pad),
        y0.saturating_sub(pad),
        (x1 + pad).min(w),
        (y1 + pad).min(h),
    )
}

fn append_sample(dir: &Path, record: &SampleRecord) -> Result<()> {
    fs::create_dir_all(dir)?;
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(SAMPLES_JSONL))?;
    let line = serde_json::to_string(record)?;
    writeln!(f, "{line}")?;
    Ok(())
}

fn load_corrections(dir: &Path) -> CorrectionStore {
    let path = dir.join(CORRECTIONS_JSON);
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_corrections(dir: &Path, store: &CorrectionStore) -> Result<()> {
    fs::create_dir_all(dir)?;
    let json = serde_json::to_string_pretty(store)?;
    fs::write(dir.join(CORRECTIONS_JSON), json)?;
    Ok(())
}

/// Save a single guided calibration sample (cropped line PNG + optional raw stroke JSON).
pub fn save_calibration_sample(
    dir: &Path,
    png_bytes: &[u8],
    strokes_json: Option<&str>,
    text: &str,
) -> Result<TrainingStats> {
    let text = text.trim();
    if text.is_empty() {
        return err("Calibration text cannot be empty.");
    }
    let img = GrayImage::from_png(png_bytes)?;
    let cropped = crop_ink(&img, 12);
    let cropped_png = cropped.to_png()?;

    let samples_dir = dir.join(SAMPLES_DIR);
    fs::create_dir_all(&samples_dir)?;

    let ts = now_millis();
    let id = format!("cal_{ts}");
    let img_rel = format!("{SAMPLES_DIR}/{id}.png");
    fs::write(dir.join(&img_rel), cropped_png)?;

    let strokes_rel = if let Some(raw) = strokes_json.map(str::trim).filter(|s| !s.is_empty()) {
        let rel = format!("{SAMPLES_DIR}/{id}.strokes.json");
        fs::write(dir.join(&rel), raw)?;
        Some(rel)
    } else {
        None
    };

    append_sample(
        dir,
        &SampleRecord {
            id,
            text: text.to_string(),
            predicted: None,
            source: "calibration".to_string(),
            created_at: ts / 1000,
            image: img_rel,
            strokes: strokes_rel,
        },
    )?;

    Ok(stats(dir))
}

/// Save corrected lines from a Turn-to-text review and update personal word corrections.
/// Returns the number of newly saved line samples and updated stats.
pub fn save_page_corrections(
    dir: &Path,
    page_png_bytes: &[u8],
    original_lines: &[String],
    corrected_text: &str,
) -> Result<(usize, TrainingStats)> {
    let corrected_lines: Vec<String> = corrected_text
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if corrected_lines.is_empty() {
        return Ok((0, stats(dir)));
    }

    let page = GrayImage::from_png(page_png_bytes)?;
    let extracted = layout::extract_lines(&page);
    let samples_dir = dir.join(SAMPLES_DIR);
    fs::create_dir_all(&samples_dir)?;

    let mut store = load_corrections(dir);
    let mut saved = 0usize;
    let base_ts = now_millis();

    // Learn word-level corrections whenever line counts match between predicted and corrected.
    if original_lines.len() == corrected_lines.len() {
        for (orig, corr) in original_lines.iter().zip(corrected_lines.iter()) {
            learn_word_pairs(&mut store, orig, corr);
        }
    }

    // Save line-crop PNGs when extracted line count matches corrected line count.
    if extracted.len() == corrected_lines.len() {
        for (idx, (line, corr)) in extracted.iter().zip(corrected_lines.iter()).enumerate() {
            let orig = original_lines.get(idx).map(|s| s.as_str()).unwrap_or("");
            if orig.trim() == corr.as_str() {
                continue;
            }
            // Only save single-chunk lines so the image matches the full line label cleanly.
            if line.chunks.len() != 1 {
                continue;
            }
            let cropped = crop_ink(&line.chunks[0], 8);
            let png = cropped.to_png()?;
            let id = format!("cor_{}_{idx}", base_ts);
            let img_rel = format!("{SAMPLES_DIR}/{id}.png");
            fs::write(dir.join(&img_rel), png)?;
            append_sample(
                dir,
                &SampleRecord {
                    id,
                    text: corr.clone(),
                    predicted: Some(orig.to_string()),
                    source: "correction".to_string(),
                    created_at: base_ts / 1000,
                    image: img_rel,
                    strokes: None,
                },
            )?;
            saved += 1;
        }
    }

    save_corrections(dir, &store)?;
    Ok((saved, stats(dir)))
}

fn split_word_punct(token: &str) -> (&str, &str, &str) {
    let start = token
        .find(|c: char| c.is_alphanumeric() || c == '\'')
        .unwrap_or(token.len());
    let end = token
        .rfind(|c: char| c.is_alphanumeric() || c == '\'')
        .map(|i| i + token[i..].chars().next().map_or(0, char::len_utf8))
        .unwrap_or(start);
    if start >= end {
        return (token, "", "");
    }
    (&token[..start], &token[start..end], &token[end..])
}

/// Extract clean 1-to-1 word substitutions when predicted and corrected lines
/// have the same word count. Skips very short (<3 char) tokens to avoid noisy swaps.
fn learn_word_pairs(store: &mut CorrectionStore, predicted: &str, corrected: &str) {
    let p_words: Vec<&str> = predicted.split_whitespace().collect();
    let c_words: Vec<&str> = corrected.split_whitespace().collect();
    if p_words.len() != c_words.len() {
        return;
    }
    for (pw, cw) in p_words.iter().zip(c_words.iter()) {
        let (_, p_core, _) = split_word_punct(pw);
        let (_, c_core, _) = split_word_punct(cw);
        if p_core.len() < 3 || c_core.is_empty() {
            continue;
        }
        let p_key = p_core.to_lowercase();
        let c_low = c_core.to_lowercase();
        if p_key == c_low {
            continue;
        }
        let entry = store.words.entry(p_key).or_insert(CorrectionEntry {
            replacement: c_core.to_string(),
            count: 0,
        });
        if entry.replacement.eq_ignore_ascii_case(c_core) {
            entry.count += 1;
        } else {
            entry.replacement = c_core.to_string();
            entry.count = 1;
        }
    }
}

/// Apply learned personal word corrections to a recognized line, preserving
/// surrounding punctuation and leading capitalization.
pub fn apply_personal_corrections(dir: &Path, line: &str) -> String {
    let store = load_corrections(dir);
    if store.words.is_empty() {
        return line.to_string();
    }
    line.split(' ')
        .map(|tok| {
            let (pre, core, post) = split_word_punct(tok);
            if core.len() < 3 {
                return tok.to_string();
            }
            let key = core.to_lowercase();
            if let Some(entry) = store.words.get(&key) {
                let mut repl = entry.replacement.clone();
                // Preserve Title-case capitalization if the recognized word was Title-case
                // (not ALL-CAPS like "CENSAS") and the learned replacement is lowercase.
                let mut orig_chars = core.chars();
                let first_orig_upper = orig_chars.next().is_some_and(|c| c.is_uppercase());
                let has_orig_lower = orig_chars.any(|c| c.is_lowercase());
                let first_repl_lower = repl.chars().next().is_some_and(|c| c.is_lowercase());
                if first_orig_upper && has_orig_lower && first_repl_lower {
                    let mut chars = repl.chars();
                    if let Some(first) = chars.next() {
                        repl = format!("{}{}", first.to_uppercase(), chars.as_str());
                    }
                }
                format!("{pre}{repl}{post}")
            } else {
                tok.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Read summary statistics for the graph's personal handwriting dataset.
pub fn stats(dir: &Path) -> TrainingStats {
    let mut calibration_count = 0usize;
    let mut correction_count = 0usize;
    if let Ok(content) = fs::read_to_string(dir.join(SAMPLES_JSONL)) {
        for line in content.lines() {
            if let Ok(rec) = serde_json::from_str::<SampleRecord>(line) {
                if rec.source == "calibration" {
                    calibration_count += 1;
                } else {
                    correction_count += 1;
                }
            }
        }
    }
    let store = load_corrections(dir);
    TrainingStats {
        sample_count: calibration_count + correction_count,
        calibration_count,
        correction_count,
        learned_words: store.words.len(),
        dataset_dir: dir.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("grafium_hw_test_{name}_{}", now_millis()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn calibration_saves_cropped_png_and_strokes() {
        let dir = temp_dir("cal");
        let mut data = vec![255u8; 60 * 30];
        for x in 15..45 {
            data[15 * 60 + x] = 0;
        }
        let png = GrayImage::new(60, 30, data).to_png().unwrap();
        let st = save_calibration_sample(&dir, &png, Some(r#"[{"points":[[15,15,0,0.5]]}]"#), "Hello world")
            .unwrap();
        assert_eq!(st.sample_count, 1);
        assert_eq!(st.calibration_count, 1);
        assert_eq!(st.correction_count, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn learns_and_applies_personal_word_corrections() {
        let dir = temp_dir("cor");
        let mut store = CorrectionStore::default();
        learn_word_pairs(&mut store, "on CENSAS trying to see", "on canvas trying to see");
        learn_word_pairs(&mut store, "to thet fox!", "to that fox!");
        save_corrections(&dir, &store).unwrap();

        assert_eq!(
            apply_personal_corrections(&dir, "Writing on CENSAS to thet fox!"),
            "Writing on canvas to that fox!"
        );
        // Preserves leading capitalization when appropriate.
        assert_eq!(
            apply_personal_corrections(&dir, "Thet works."),
            "That works."
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
