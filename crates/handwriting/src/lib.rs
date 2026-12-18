//! Offline handwriting recognition.
//!
//! The pipeline is deliberately split so any piece can be replaced:
//!
//! * [`layout`] turns a page image into line/word-group crops. It knows
//!   nothing about models.
//! * [`LineRecognizer`] is the only contract a model must meet: one cropped
//!   image in, text out.
//! * [`manifest::Manifest`] describes a model folder (`model.json` plus its
//!   weights). [`load`] picks the engine named in it, so a new model ships as a
//!   new folder, not as an app change.

pub mod bpe;
pub mod image;
pub mod layout;
pub mod manifest;
pub mod trocr;

use std::path::Path;

pub use image::GrayImage;
pub use manifest::Manifest;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Msg(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Candle(#[from] candle_core::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn err<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Msg(msg.into()))
}

/// A model that reads one short line of handwriting.
pub trait LineRecognizer: Send {
    fn recognize(&mut self, line: &GrayImage) -> Result<String>;
}

/// One recognised line of a page, in reading order.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct RecognizedLine {
    pub text: String,
    pub top: u32,
    pub bottom: u32,
}

/// Load the engine named by the manifest in `dir`.
pub fn load(dir: &Path) -> Result<(Manifest, Box<dyn LineRecognizer>)> {
    let manifest = Manifest::read(dir)?;
    let engine: Box<dyn LineRecognizer> = match manifest.engine.as_str() {
        trocr::ENGINE => Box::new(trocr::TrOcr::load(dir, &manifest)?),
        other => return err(format!("Unknown handwriting engine \"{other}\".")),
    };
    Ok((manifest, engine))
}

/// Recognise a whole page: split it into lines, read each, and return them
/// top to bottom. `progress(done, total)` is called after every chunk.
pub fn recognize_page(
    recognizer: &mut dyn LineRecognizer,
    page: &GrayImage,
    mut progress: impl FnMut(usize, usize),
) -> Result<Vec<RecognizedLine>> {
    let lines = layout::split_lines(page);
    let total: usize = lines.iter().map(|l| l.chunks.len()).sum();
    let mut done = 0;
    let mut out = Vec::new();
    for line in lines {
        let mut words = Vec::new();
        for chunk in &line.chunks {
            let text = recognizer.recognize(&page.crop(chunk.left, line.top, chunk.right, line.bottom))?;
            done += 1;
            progress(done, total);
            let text = text.trim();
            if !text.is_empty() {
                words.push(text.to_string());
            }
        }
        if !words.is_empty() {
            out.push(RecognizedLine { text: words.join(" "), top: line.top, bottom: line.bottom });
        }
    }
    Ok(out)
}
