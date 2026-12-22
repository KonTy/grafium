use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, sync::Mutex};

static RECORD_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameRecords {
    #[serde(flatten)]
    scores: BTreeMap<String, u32>,
}

fn read(dir: &Path) -> Result<GameRecords, String> {
    match std::fs::read(dir.join("games.json")) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("Could not read game records: {e}"))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(GameRecords::default()),
        Err(e) => Err(format!("Could not read game records: {e}")),
    }
}

fn save(dir: &Path, game: &str, score: u32) -> Result<GameRecords, String> {
    if game.is_empty()
        || game.len() > 48
        || !game
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    {
        return Err("Invalid game record ID".into());
    }
    let _lock = RECORD_LOCK.lock().map_err(|e| e.to_string())?;
    let mut records = read(dir)?;
    let high = records.scores.entry(game.to_owned()).or_default();
    if score > *high {
        *high = score;
        grafium_core::fsutil::atomic_write(
            &dir.join("games.json"),
            &serde_json::to_vec(&records).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("Could not save game record: {e}"))?;
    }
    Ok(records)
}

#[tauri::command]
pub async fn games_get_records(app: tauri::AppHandle) -> Result<GameRecords, String> {
    let dir = super::app_config_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = RECORD_LOCK.lock().map_err(|e| e.to_string())?;
        read(&dir)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn games_save_record(
    app: tauri::AppHandle,
    game: String,
    score: u32,
) -> Result<GameRecords, String> {
    let dir = super::app_config_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || save(&dir, &game, score))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_survive_reopening_and_out_of_order_updates() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()).unwrap(), GameRecords::default());
        save(dir.path(), "arithmetic", 100).unwrap();
        save(dir.path(), "blocks", 200).unwrap();
        save(dir.path(), "arithmetic", 10).unwrap();
        let records = read(dir.path()).unwrap();
        assert_eq!(
            (records.scores["arithmetic"], records.scores["blocks"]),
            (100, 200)
        );
    }

    #[test]
    fn malformed_records_are_reported_and_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("games.json");
        std::fs::write(&path, "broken").unwrap();
        assert!(read(dir.path()).is_err());
        assert!(save(dir.path(), "blocks", 2).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "broken");
    }

    #[test]
    fn unknown_future_fields_are_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("games.json");
        std::fs::write(&path, r#"{"blocks":7,"future-game":123}"#).unwrap();
        save(dir.path(), "span-reverse", 4).unwrap();
        assert_eq!(read(dir.path()).unwrap().scores["future-game"], 123);
    }
}
