//! Halve a safetensors file by storing weights as f16: `to_f16 <in> <out>`.
//! The engine converts back to f32 while loading.
use candle_core::{safetensors, DType, Device};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let tensors = safetensors::load(&args[1], &Device::Cpu).unwrap();
    let half = tensors
        .into_iter()
        .map(|(name, t)| {
            let t = if t.dtype() == DType::F32 { t.to_dtype(DType::F16).unwrap() } else { t };
            (name, t)
        })
        .collect::<std::collections::HashMap<_, _>>();
    safetensors::save(&half, &args[2]).unwrap();
}
