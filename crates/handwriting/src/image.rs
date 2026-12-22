//! A tiny grayscale image type: just what layout and preprocessing need.

use crate::{err, Result};

/// Far above any drawing Grafium saves, yet safe to hold in a tablet's memory.
const MAX_PIXELS: u64 = 100_000_000;

#[derive(Debug, Clone)]
pub struct GrayImage {
    pub width: u32,
    pub height: u32,
    /// Row-major, 0 = black, 255 = white.
    pub data: Vec<u8>,
}

impl GrayImage {
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Self {
        debug_assert_eq!(data.len(), (width * height) as usize);
        Self { width, height, data }
    }

    /// Decode a PNG, flattening any transparency onto white.
    pub fn from_png(bytes: &[u8]) -> Result<Self> {
        let mut decoder = png::Decoder::new(bytes);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|e| crate::Error::Msg(format!("Not a readable PNG: {e}")))?;
        // The header is untrusted: check it before sizing any buffer from it.
        let (width, height) = reader.info().size();
        if u64::from(width) * u64::from(height) > MAX_PIXELS {
            return err("This image is too large to read.");
        }
        let mut buf = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut buf).map_err(|e| crate::Error::Msg(format!("Not a readable PNG: {e}")))?;
        let channels = match info.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            png::ColorType::Indexed => return err("Indexed PNG was not expanded."),
        };
        let (w, h) = (info.width as usize, info.height as usize);
        if w == 0 || h == 0 {
            return err("Empty image.");
        }
        let mut data = Vec::with_capacity(w * h);
        for px in buf[..info.buffer_size()].chunks_exact(channels) {
            let (luma, alpha) = match channels {
                1 => (px[0] as u32, 255),
                2 => (px[0] as u32, px[1] as u32),
                3 => ((px[0] as u32 * 299 + px[1] as u32 * 587 + px[2] as u32 * 114) / 1000, 255),
                _ => ((px[0] as u32 * 299 + px[1] as u32 * 587 + px[2] as u32 * 114) / 1000, px[3] as u32),
            };
            data.push(((luma * alpha + 255 * (255 - alpha)) / 255) as u8);
        }
        Ok(Self::new(w as u32, h as u32, data))
    }

    pub fn crop(&self, left: u32, top: u32, right: u32, bottom: u32) -> Self {
        let (right, bottom) = (right.min(self.width), bottom.min(self.height));
        let (w, h) = (right.saturating_sub(left), bottom.saturating_sub(top));
        let mut data = Vec::with_capacity((w * h) as usize);
        for y in top..bottom {
            let row = (y * self.width) as usize;
            data.extend_from_slice(&self.data[row + left as usize..row + right as usize]);
        }
        Self::new(w, h, data)
    }

    /// Resample with a triangle filter that widens when shrinking, so thin
    /// pen strokes survive a large reduction instead of aliasing away.
    pub fn resize(&self, width: u32, height: u32) -> Self {
        let tmp = resample_axis(&self.data, self.width as usize, self.height as usize, width as usize, true);
        let out = resample_axis(&tmp, width as usize, self.height as usize, height as usize, false);
        Self::new(width, height, out)
    }

    /// Encode as an 8-bit grayscale PNG.
    pub fn to_png(&self) -> Result<Vec<u8>> {
        if self.width == 0 || self.height == 0 {
            return err("Cannot encode an empty image.");
        }
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|e| crate::Error::Msg(format!("PNG header error: {e}")))?;
            writer
                .write_image_data(&self.data)
                .map_err(|e| crate::Error::Msg(format!("PNG encode error: {e}")))?;
        }
        Ok(out)
    }
}

fn resample_axis(src: &[u8], w: usize, h: usize, to: usize, horizontal: bool) -> Vec<u8> {
    let (from, lines) = if horizontal { (w, h) } else { (h, w) };
    let scale = from as f32 / to as f32;
    let support = scale.max(1.0);
    let mut out = vec![0u8; if horizontal { to * h } else { w * to }];
    for o in 0..to {
        let center = (o as f32 + 0.5) * scale;
        let lo = ((center - support).floor().max(0.0)) as usize;
        let hi = ((center + support).ceil() as usize).min(from);
        let mut weights = Vec::with_capacity(hi - lo);
        let mut sum = 0.0;
        for i in lo..hi {
            let wt = (1.0 - ((i as f32 + 0.5 - center) / support).abs()).max(0.0);
            weights.push(wt);
            sum += wt;
        }
        for l in 0..lines {
            let mut acc = 0.0;
            for (k, i) in (lo..hi).enumerate() {
                let v = if horizontal { src[l * w + i] } else { src[i * w + l] };
                acc += v as f32 * weights[k];
            }
            let v = if sum > 0.0 { acc / sum } else { 255.0 };
            let idx = if horizontal { l * to + o } else { o * w + l };
            out[idx] = v.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_keeps_a_thin_line_visible() {
        // A one-pixel line shrunk tenfold retains ink coverage, not its original darkness.
        for row in 45..55 {
            let mut data = vec![255u8; 100 * 100];
            for x in 0..100 {
                data[row * 100 + x] = 0;
            }
            let small = GrayImage::new(100, 100, data).resize(10, 10);
            let ink: u32 = small.data.iter().map(|&p| u32::from(255 - p)).sum();
            assert!(
                ink.abs_diff(255) <= 10,
                "line at row {row} retained {ink}/255 ink coverage"
            );
        }
    }

    #[test]
    fn roundtrips_png() {
        let orig = GrayImage::new(4, 3, vec![0, 64, 128, 255, 10, 20, 30, 40, 200, 210, 220, 230]);
        let bytes = orig.to_png().expect("encode");
        let decoded = GrayImage::from_png(&bytes).expect("decode");
        assert_eq!(decoded.width, 4);
        assert_eq!(decoded.height, 3);
        assert_eq!(decoded.data, orig.data);
    }
}
