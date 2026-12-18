//! Split a page of handwriting into lines, and each line into short chunks a
//! line-level model can read. Pure projection profiles: no model involved.

use crate::GrayImage;

/// Pixels darker than this count as ink.
const INK: u8 = 170;
/// A chunk is at most this many times as wide as its line is tall; models
/// trained on short lines lose accuracy on very wide crops.
const MAX_ASPECT: f32 = 12.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub left: u32,
    pub right: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub top: u32,
    pub bottom: u32,
    pub chunks: Vec<Span>,
}

pub fn split_lines(page: &GrayImage) -> Vec<Line> {
    let (w, h) = (page.width as usize, page.height as usize);
    let rows: Vec<u32> = (0..h)
        .map(|y| page.data[y * w..(y + 1) * w].iter().filter(|&&p| p < INK).count() as u32)
        .collect();
    // Ignore isolated specks: a row needs a few ink pixels to count.
    let min_ink = 2;
    let mut bands = runs(rows.iter().map(|&c| c >= min_ink), 0);
    for _ in 0..3 {
        let height = median_height(&bands);
        if height == 0 {
            return Vec::new();
        }
        bands = merge(bands, height);
    }
    let height = median_height(&bands);
    bands.retain(|&(a, b)| (b - a) as f32 >= height as f32 * 0.3);

    bands
        .into_iter()
        .filter_map(|(top, bottom)| {
            let chunks = chunk_line(page, top, bottom);
            (!chunks.is_empty()).then_some(Line { top: top as u32, bottom: bottom as u32, chunks })
        })
        .collect()
}

/// Half-open runs of `true`, closing gaps no longer than `tolerance`.
fn runs(flags: impl Iterator<Item = bool>, tolerance: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (i, on) in flags.enumerate() {
        if !on {
            continue;
        }
        match out.last_mut() {
            Some(last) if i - last.1 <= tolerance + 1 => last.1 = i + 1,
            _ => out.push((i, i + 1)),
        }
    }
    out
}

fn median_height(bands: &[(usize, usize)]) -> usize {
    let mut heights: Vec<usize> = bands.iter().map(|&(a, b)| b - a).collect();
    heights.sort_unstable();
    heights.get(heights.len() / 2).copied().unwrap_or(0)
}

/// Join bands that are really one line: tiny gaps, or small marks (i-dots,
/// accents) sitting close to a taller neighbour.
fn merge(bands: Vec<(usize, usize)>, height: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for band in bands {
        if let Some(last) = out.last_mut() {
            let gap = band.0 - last.1;
            let small = (band.1 - band.0) * 5 < height * 2 || (last.1 - last.0) * 5 < height * 2;
            if gap * 7 < height || (small && gap * 2 < height) {
                last.1 = band.1;
                continue;
            }
        }
        out.push(band);
    }
    out
}

fn chunk_line(page: &GrayImage, top: usize, bottom: usize) -> Vec<Span> {
    let (w, height) = (page.width as usize, bottom - top);
    let cols: Vec<bool> = (0..w)
        .map(|x| (top..bottom).any(|y| page.data[y * w + x] < INK))
        .collect();
    let word_gap = (height as f32 * 0.35).max(4.0) as usize;
    let words = runs(cols.into_iter(), word_gap);
    let limit = (height as f32 * MAX_ASPECT) as usize;
    let pad = (height / 8).max(2);
    let mut chunks: Vec<(usize, usize)> = Vec::new();
    for (a, b) in words {
        match chunks.last_mut() {
            Some(last) if b - last.0 <= limit => last.1 = b,
            _ => chunks.push((a, b)),
        }
    }
    chunks
        .into_iter()
        .map(|(a, b)| Span { left: a.saturating_sub(pad) as u32, right: (b + pad).min(w) as u32 })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(w: u32, h: u32, boxes: &[(u32, u32, u32, u32)]) -> GrayImage {
        let mut data = vec![255u8; (w * h) as usize];
        for &(l, t, r, b) in boxes {
            for y in t..b {
                for x in l..r {
                    data[(y * w + x) as usize] = 0;
                }
            }
        }
        GrayImage::new(w, h, data)
    }

    #[test]
    fn finds_two_lines_and_splits_long_ones() {
        // Line 1 has two words far apart; line 2 is one short word.
        let img = page(2000, 300, &[(10, 20, 300, 60), (1500, 20, 1900, 60), (10, 150, 200, 190)]);
        let lines = split_lines(&img);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].chunks.len(), 2);
        assert_eq!(lines[1].chunks.len(), 1);
        assert!(lines[0].bottom < lines[1].top);
    }

    #[test]
    fn blank_page_has_no_lines() {
        assert!(split_lines(&page(100, 100, &[])).is_empty());
    }
}
