//! `model.json`: everything the app needs to know about a model folder.
//! Replacing the model means replacing this folder, nothing in the app.

use crate::{err, Result};
use std::path::Path;

pub const FILE: &str = "model.json";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    /// Which engine reads the files, e.g. `trocr-candle-v1`.
    pub engine: String,
    pub license: String,
    #[serde(default)]
    pub languages: Vec<String>,
    /// File name -> lowercase SHA-256, recording which weights this folder was built with.
    #[serde(default)]
    pub files: std::collections::BTreeMap<String, String>,
    /// Engine specific settings (beam width, token limit, ...).
    #[serde(default)]
    pub settings: serde_json::Value,
}

impl Manifest {
    pub fn read(dir: &Path) -> Result<Self> {
        let path = dir.join(FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| crate::Error::Msg(format!("No handwriting model at {}: {e}", dir.display())))?;
        let manifest: Self = serde_json::from_str(&text)?;
        if manifest.id.is_empty() {
            return err("The handwriting model has no id.");
        }
        Ok(manifest)
    }

    pub fn setting_usize(&self, key: &str, default: usize) -> usize {
        self.settings.get(key).and_then(|v| v.as_u64()).map(|v| v as usize).unwrap_or(default)
    }
}
