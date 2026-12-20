//! Split a page of handwriting into lines, and each line into short chunks a
//! line-level model can read. Uses smoothed horizontal projection peaks/valleys
//! plus connected-component assignment so overlapping ascenders and descenders
//! never collapse adjacent lines or leak stray strokes across lines.

use crate::GrayImage;
use std::collections::VecDeque;

/// Pixels darker than this count as ink.
const INK: u8 = 170;
/// A chunk is at most this many times as wide as its line is tall. TrOCR is
/// trained on full IAM lines (~10-16x aspect), so keeping whole lines together
/// preserves sentence context for the decoder.
const MAX_ASPECT: f32 = 16.0;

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

/// A clean single-line extraction where each chunk contains only the strokes
/// belonging to that line (no stray descenders/ascenders from neighbours).
#[derive(Debug, Clone)]
pub struct ExtractedLine {
    pub top: u32,
    pub bottom: u32,
    pub chunks: Vec<GrayImage>,
}

#[derive(Debug, Clone)]
struct Component {
    id: u32,
    min_x: usize,
    min_y: usize,
    max_x: usize,
    max_y: usize,
    area: usize,
    centroid_y: f32,
}

pub fn split_lines(page: &GrayImage) -> Vec<Line> {
    let (w, h) = (page.width as usize, page.height as usize);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let (rows, _labels, comps) = analyze_ink(page);
    let (peaks, cuts, _med_ch) = find_line_peaks(&rows, &comps, h);
    if peaks.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..peaks.len() {
        let mut top = cuts[i];
        let mut bottom = cuts[i + 1];
        while top < bottom && rows[top] < 2 {
            top += 1;
        }
        while bottom > top && rows[bottom - 1] < 2 {
            bottom -= 1;
        }
        if bottom <= top {
            continue;
        }
        let chunks = chunk_line(page, top, bottom);
        if !chunks.is_empty() {
            out.push(Line { top: top as u32, bottom: bottom as u32, chunks });
        }
    }
    out
}

/// Extract clean per-line images using connected-component assignment.
pub fn extract_lines(page: &GrayImage) -> Vec<ExtractedLine> {
    let (w, h) = (page.width as usize, page.height as usize);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let (rows, labels, comps) = analyze_ink(page);
    let (peaks, cuts, med_ch) = find_line_peaks(&rows, &comps, h);
    let n = peaks.len();
    if n == 0 {
        return Vec::new();
    }

    // Pre-classify each component: either assigned to one line (nearest peak),
    // or marked as touching across a valley cut so it gets clipped at the cut.
    let touch_margin = (med_ch as f32 * 0.4).max(4.0);
    let mut comp_line: Vec<Option<usize>> = Vec::with_capacity(comps.len());
    for c in &comps {
        let spans_cut = (1..n).any(|ci| {
            (c.min_y as f32) < cuts[ci] as f32 - touch_margin
                && (c.max_y as f32) > cuts[ci] as f32 + touch_margin
        });
        if spans_cut {
            comp_line.push(None);
        } else {
            let best = (0..n)
                .min_by(|&a, &b| {
                    (peaks[a] as f32 - c.centroid_y)
                        .abs()
                        .total_cmp(&(peaks[b] as f32 - c.centroid_y).abs())
                })
                .unwrap_or(0);
            comp_line.push(Some(best));
        }
    }

    let mut result = Vec::new();
    for li in 0..n {
        let mut min_y = h;
        let mut max_y = 0usize;
        let mut min_x = w;
        let mut max_x = 0usize;
        let mut any = false;

        // First pass: find bounding box of this line's ink.
        for (idx, c) in comps.iter().enumerate() {
            match comp_line[idx] {
                Some(owner) if owner == li => {
                    any = true;
                    min_x = min_x.min(c.min_x);
                    max_x = max_x.max(c.max_x);
                    min_y = min_y.min(c.min_y);
                    max_y = max_y.max(c.max_y);
                }
                None => {
                    let y0 = c.min_y.max(cuts[li]);
                    let y1 = (c.max_y + 1).min(cuts[li + 1]);
                    if y0 < y1 {
                        for y in y0..y1 {
                            for x in c.min_x..=c.max_x {
                                if labels[y * w + x] == c.id {
                                    any = true;
                                    min_x = min_x.min(x);
                                    max_x = max_x.max(x);
                                    min_y = min_y.min(y);
                                    max_y = max_y.max(y);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if !any {
            continue;
        }

        let top = min_y.saturating_sub(2);
        let bottom = (max_y + 3).min(h);
        let left = min_x.saturating_sub(4);
        let right = (max_x + 5).min(w);
        let cw = right - left;
        let ch = bottom - top;
        if cw == 0 || ch == 0 {
            continue;
        }

        // Build ink mask for this line, then dilate by 2px to keep anti-aliased edges.
        let mut mask = vec![false; cw * ch];
        for (idx, c) in comps.iter().enumerate() {
            let (y0, y1) = match comp_line[idx] {
                Some(owner) if owner == li => (c.min_y, c.max_y + 1),
                None => (c.min_y.max(cuts[li]), (c.max_y + 1).min(cuts[li + 1])),
                _ => continue,
            };
            if y0 >= y1 {
                continue;
            }
            for y in y0..y1 {
                for x in c.min_x..=c.max_x {
                    if labels[y * w + x] == c.id {
                        mask[(y - top) * cw + (x - left)] = true;
                    }
                }
            }
        }

        let mut clean = vec![255u8; cw * ch];
        for y in 0..ch {
            for x in 0..cw {
                let mut near = false;
                let y0 = y.saturating_sub(2);
                let y1 = (y + 2).min(ch - 1);
                let x0 = x.saturating_sub(2);
                let x1 = (x + 2).min(cw - 1);
                'dil: for ny in y0..=y1 {
                    for nx in x0..=x1 {
                        if mask[ny * cw + nx] {
                            near = true;
                            break 'dil;
                        }
                    }
                }
                if near {
                    clean[y * cw + x] = page.data[(top + y) * w + (left + x)];
                }
            }
        }

        let line_img = GrayImage::new(cw as u32, ch as u32, clean);
        let spans = chunk_line(&line_img, 0, ch);
        let chunks: Vec<GrayImage> = if spans.len() <= 1 {
            vec![line_img]
        } else {
            spans
                .into_iter()
                .map(|s| line_img.crop(s.left, 0, s.right, ch as u32))
                .collect()
        };
        if !chunks.is_empty() {
            result.push(ExtractedLine { top: top as u32, bottom: bottom as u32, chunks });
        }
    }
    result
}

fn analyze_ink(page: &GrayImage) -> (Vec<u32>, Vec<u32>, Vec<Component>) {
    let (w, h) = (page.width as usize, page.height as usize);
    let mut rows = vec![0u32; h];
    let mut labels = vec![0u32; w * h];
    let mut comps = Vec::new();
    let mut queue = VecDeque::new();
    let mut next_id = 0u32;

    for y in 0..h {
        let row_off = y * w;
        for x in 0..w {
            if page.data[row_off + x] < INK {
                rows[y] += 1;
                if labels[row_off + x] == 0 {
                    next_id += 1;
                    labels[row_off + x] = next_id;
                    queue.push_back((x, y));
                    let (mut min_x, mut max_x, mut min_y, mut max_y) = (x, x, y, y);
                    let (mut area, mut sum_y) = (0usize, 0usize);
                    while let Some((cx, cy)) = queue.pop_front() {
                        area += 1;
                        sum_y += cy;
                        min_x = min_x.min(cx);
                        max_x = max_x.max(cx);
                        min_y = min_y.min(cy);
                        max_y = max_y.max(cy);
                        let y0 = cy.saturating_sub(1);
                        let y1 = (cy + 1).min(h - 1);
                        let x0 = cx.saturating_sub(1);
                        let x1 = (cx + 1).min(w - 1);
                        for ny in y0..=y1 {
                            let n_off = ny * w;
                            for nx in x0..=x1 {
                                if page.data[n_off + nx] < INK && labels[n_off + nx] == 0 {
                                    labels[n_off + nx] = next_id;
                                    queue.push_back((nx, ny));
                                }
                            }
                        }
                    }
                    comps.push(Component {
                        id: next_id,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                        area,
                        centroid_y: sum_y as f32 / area as f32,
                    });
                }
            }
        }
    }
    (rows, labels, comps)
}

fn box_smooth(values: &[u32], window: usize) -> Vec<f32> {
    let n = values.len();
    if n == 0 {
        return Vec::new();
    }
    let half = window / 2;
    let mut prefix = vec![0u64; n + 1];
    for (i, &v) in values.iter().enumerate() {
        prefix[i + 1] = prefix[i] + v as u64;
    }
    (0..n)
        .map(|i| {
            let lo = i.saturating_sub(half);
            let hi = (i + half + 1).min(n);
            (prefix[hi] - prefix[lo]) as f32 / window as f32
        })
        .collect()
}

fn valley_midpoint(values: &[f32], a: usize, b: usize) -> usize {
    let min_val = (a..=b).map(|y| values[y]).fold(f32::INFINITY, f32::min);
    let tol = min_val + 1e-3;
    let mut best_start = a;
    let mut best_len = 0usize;
    let mut cur_start = None;
    for y in a..=b {
        if values[y] <= tol {
            cur_start.get_or_insert(y);
        } else if let Some(s) = cur_start.take() {
            let len = y - s;
            if len > best_len {
                best_len = len;
                best_start = s;
            }
        }
    }
    if let Some(s) = cur_start {
        let len = b + 1 - s;
        if len > best_len {
            best_len = len;
            best_start = s;
        }
    }
    best_start + best_len / 2
}

fn find_line_peaks(rows: &[u32], comps: &[Component], h: usize) -> (Vec<usize>, Vec<usize>, usize) {
    let max_row = rows.iter().copied().max().unwrap_or(0);
    if max_row < 2 {
        return (Vec::new(), Vec::new(), 0);
    }
    let real_comps: Vec<&Component> = comps.iter().filter(|c| c.area >= 6).collect();
    if real_comps.is_empty() {
        return (Vec::new(), Vec::new(), 0);
    }
    let mut heights: Vec<usize> = real_comps.iter().map(|c| c.max_y - c.min_y + 1).collect();
    heights.sort_unstable();
    let med_ch = heights[heights.len() / 2].max(12);

    let k = ((med_ch as f32 * 0.65) as usize).clamp(15, 35) | 1;
    let smooth = box_smooth(rows, k);
    let s5 = box_smooth(rows, 5);
    let max_smooth = smooth.iter().copied().fold(0.0f32, f32::max);
    let thresh = (max_smooth * 0.08).max(3.0);
    let min_dist = ((med_ch as f32 * 1.1) as usize).max(30);

    let mut peaks: Vec<usize> = Vec::new();
    for y in 1..h.saturating_sub(1) {
        if smooth[y] >= thresh && smooth[y] >= smooth[y - 1] && smooth[y] >= smooth[y + 1] {
            if let Some(&last) = peaks.last() {
                if y - last < min_dist {
                    if smooth[y] > smooth[last] {
                        *peaks.last_mut().unwrap() = y;
                    }
                    continue;
                }
            }
            peaks.push(y);
        }
    }
    if peaks.is_empty() {
        if let Some((y, _)) = smooth.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)) {
            peaks.push(y);
        }
    }

    // Prune false peaks (e.g. horizontal crossbar peak above x-height on the same line).
    loop {
        let mut merged = false;
        for i in 0..peaks.len().saturating_sub(1) {
            let (a, b) = (peaks[i], peaks[i + 1]);
            let v = valley_midpoint(&smooth, a, b);
            let min_pk = smooth[a].min(smooth[b]).max(1e-6);
            let valley_ratio = smooth[v] / min_pk;

            let crossing = real_comps
                .iter()
                .filter(|c| c.min_y + 2 < v && c.max_y > v + 2)
                .count();
            let above_only = real_comps
                .iter()
                .filter(|c| c.min_y + med_ch >= a && c.max_y <= v + 2)
                .count();
            let below_only = real_comps
                .iter()
                .filter(|c| c.min_y + 2 >= v && c.max_y <= b + med_ch)
                .count();

            if valley_ratio > 0.45 || crossing >= above_only.min(below_only).max(2) {
                if smooth[a] >= smooth[b] {
                    peaks.remove(i + 1);
                } else {
                    peaks.remove(i);
                }
                merged = true;
                break;
            }
        }
        if !merged {
            break;
        }
    }

    let mut cuts = Vec::with_capacity(peaks.len() + 1);
    cuts.push(0);
    for pair in peaks.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        cuts.push(valley_midpoint(&s5, a, b));
    }
    cuts.push(h);
    (peaks, cuts, med_ch)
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
    fn separates_lines_with_overlapping_descender_and_ascender() {
        // Line 1 main body at y=30..70, plus a descender down to y=98.
        // Line 2 main body at y=110..150, plus an ascender up to y=82.
        // Every row y=30..150 has ink, yet there are two distinct lines.
        let img = page(
            600,
            200,
            &[
                (20, 30, 200, 70),
                (220, 30, 400, 70),
                (420, 30, 430, 98),
                (20, 110, 200, 150),
                (250, 82, 260, 150),
                (280, 110, 500, 150),
            ],
        );
        let lines = extract_lines(&img);
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn blank_page_has_no_lines() {
        assert!(split_lines(&page(100, 100, &[])).is_empty());
        assert!(extract_lines(&page(100, 100, &[])).is_empty());
    }
}
