//! TrOCR (vision encoder + text decoder) running on candle: pure Rust, so the
//! same engine works on desktop and Android with no native runtime to ship.

use crate::{bpe, err, GrayImage, LineRecognizer, Manifest, Result};
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::{trocr, vit};
use std::path::Path;

pub const ENGINE: &str = "trocr-candle-v1";

pub struct TrOcr {
    model: trocr::TrOCRModel,
    decoder_cfg: trocr::TrOCRConfig,
    text: bpe::Decoder,
    size: usize,
    max_tokens: usize,
    device: Device,
}

impl TrOcr {
    pub fn load(dir: &Path, manifest: &Manifest) -> Result<Self> {
        let config: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("config.json"))?)?;
        let device = Device::Cpu;
        let weights = dir.join("model.safetensors");
        // SAFETY: the weights file is read-only application data.
        let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[weights], DType::F32, &device)? };

        let mut encoder = config["encoder"].clone();
        if encoder.get("qkv_bias").is_none() {
            encoder["qkv_bias"] = vb.contains_tensor("encoder.encoder.layer.0.attention.attention.query.bias").into();
        }
        let encoder_cfg: vit::Config = serde_json::from_value(encoder)?;
        let decoder_cfg: trocr::TrOCRConfig = serde_json::from_value(config["decoder"].clone())?;
        let size = encoder_cfg.image_size;
        let model = trocr::TrOCRModel::new(&encoder_cfg, &decoder_cfg, vb)?;
        let text = bpe::Decoder::load(&dir.join("vocab.json"), 4)?;
        Ok(Self {
            model,
            decoder_cfg,
            text,
            size,
            max_tokens: manifest.setting_usize("max_tokens", 96),
            device,
        })
    }

    fn pixels(&self, line: &GrayImage) -> Result<Tensor> {
        // Darken thin anti-aliased and light-pressure strokes after shrinking to 384x384.
        const STROKE_GAMMA: f32 = 2.0;

        let pad = ((line.height as f32 * 0.15) as u32).max(2);
        let (w, h) = (line.width + 2 * pad, line.height + 2 * pad);
        let mut data = vec![255u8; (w * h) as usize];
        for y in 0..line.height {
            let s = (y * line.width) as usize;
            let dst = ((y + pad) * w + pad) as usize;
            data[dst..dst + line.width as usize].copy_from_slice(&line.data[s..s + line.width as usize]);
        }
        let small = GrayImage::new(w, h, data).resize(self.size as u32, self.size as u32);
        let plane: Vec<f32> = small
            .data
            .iter()
            .map(|&p| (p as f32 / 255.0).powf(STROKE_GAMMA) * 2.0 - 1.0)
            .collect();
        let n = self.size * self.size;
        let mut rgb = Vec::with_capacity(3 * n);
        for _ in 0..3 {
            rgb.extend_from_slice(&plane);
        }
        Ok(Tensor::from_vec(rgb, (1, 3, self.size, self.size), &self.device)?)
    }
}

impl LineRecognizer for TrOcr {
    fn recognize(&mut self, line: &GrayImage) -> Result<String> {
        if line.width == 0 || line.height == 0 {
            return err("Empty line image.");
        }
        let pixels = self.pixels(line)?;
        let features = self.model.encoder().forward(&pixels)?;
        let ids = self.decode_greedy(&features)?;
        Ok(self.text.decode(&ids[1..]))
    }
}

impl TrOcr {
    fn decode_greedy(&mut self, features: &Tensor) -> Result<Vec<u32>> {
        self.model.reset_kv_cache();
        let eos = self.decoder_cfg.eos_token_id;
        let mut ids = vec![self.decoder_cfg.decoder_start_token_id];
        for step in 0..self.max_tokens {
            let from = if step == 0 { 0 } else { ids.len() - 1 };
            let input = Tensor::new(&ids[from..], &self.device)?.unsqueeze(0)?;
            let logits = self.model.decode(&input, features, from)?.squeeze(0)?;
            let last = logits.get(logits.dim(0)? - 1)?.to_vec1::<f32>()?;
            let next = last
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(i, _)| i as u32)
                .unwrap_or(eos);
            if next == eos {
                break;
            }
            ids.push(next);
        }
        Ok(ids)
    }
}
