//! Decode byte-level BPE token ids (GPT-2/RoBERTa style) back into text.
//! Decoding needs only `vocab.json`, so there is no tokenizer dependency.

use crate::Result;
use std::{collections::HashMap, path::Path};

pub struct Decoder {
    tokens: Vec<Option<String>>,
    byte_of: HashMap<char, u8>,
    /// Ids below this are control tokens (`<s>`, `<pad>`, `</s>`, `<unk>`).
    first_text_id: u32,
}

impl Decoder {
    pub fn load(path: &Path, first_text_id: u32) -> Result<Self> {
        let vocab: HashMap<String, u32> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        let size = vocab.values().copied().max().unwrap_or(0) as usize + 1;
        let mut tokens = vec![None; size];
        for (token, id) in vocab {
            tokens[id as usize] = Some(token);
        }
        Ok(Self { tokens, byte_of: byte_map(), first_text_id })
    }

    pub fn decode(&self, ids: &[u32]) -> String {
        let mut bytes = Vec::new();
        for &id in ids {
            if id < self.first_text_id {
                continue;
            }
            if let Some(Some(token)) = self.tokens.get(id as usize) {
                bytes.extend(token.chars().filter_map(|c| self.byte_of.get(&c).copied()));
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

/// Inverse of GPT-2's `bytes_to_unicode`.
fn byte_map() -> HashMap<char, u8> {
    let mut printable: Vec<u32> = (b'!' as u32..=b'~' as u32).chain(0xA1..=0xAC).chain(0xAE..=0xFF).collect();
    let mut map = HashMap::new();
    for &b in &printable {
        map.insert(char::from_u32(b).unwrap(), b as u8);
    }
    let mut extra = 0;
    for b in 0..=255u32 {
        if !printable.contains(&b) {
            map.insert(char::from_u32(256 + extra).unwrap(), b as u8);
            extra += 1;
        }
    }
    printable.clear();
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_marker_decodes_to_a_space() {
        let map = byte_map();
        assert_eq!(map[&'Ġ'], b' ');
        assert_eq!(map[&'a'], b'a');
    }
}
