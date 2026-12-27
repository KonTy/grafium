use super::{source, store::ReaderStore, stream, types::*};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

struct Fixture {
    _directory: tempfile::TempDir,
    root: PathBuf,
    state: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        // Never use system temporary directories: these fixtures stay in the
        // repository and TempDir removes only the test's own generated files.
        let directory = tempfile::Builder::new()
            .prefix(".reader-test-")
            .tempdir_in(std::env::current_dir().unwrap())
            .unwrap();
        let root = directory.path().join("library");
        fs::create_dir(&root).unwrap();
        let state = directory.path().join("private");
        Self {
            _directory: directory,
            root,
            state,
        }
    }
    fn put(&self, path: &str, bytes: &[u8]) {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    fn store(&self) -> ReaderStore {
        let mut store = ReaderStore::load(self.state.clone()).unwrap();
        store
            .add_location(self.root.to_str().unwrap().to_owned())
            .unwrap();
        store
    }
}

fn position(track_id: &str, offset_ms: u64) -> ReaderPosition {
    ReaderPosition {
        track_id: Some(track_id.into()),
        offset_ms,
        locator: None,
        voice_id: None,
    }
}

#[test]
fn library_metadata_and_links_survive_scans_restarts_restore_and_source_changes() {
    let f = Fixture::new();
    f.put("local.mp3", b"unchanged");
    let mut store = f.store();
    let local = store.snapshot().books.remove(0);
    let progress = ReaderProgress {
        position: 12.0,
        total: 100.0,
        anchor: "".into(),
        label: "0:12".into(),
    };
    store.set_favorite(&local.id, true).unwrap();
    assert_eq!(store.snapshot().books[0].last_used_at, 0);
    store
        .record_activity(&local.id, Some(progress.clone()))
        .unwrap();
    let used = store.snapshot().books[0].last_used_at;
    store
        .save_position(&local.id, position(&local.tracks[0].id, 12000))
        .unwrap();
    store
        .add_bookmark(
            &local.id,
            position(&local.tracks[0].id, 12000),
            "saved".into(),
        )
        .unwrap();
    store
        .add_link(
            "Talk".into(),
            ReaderKind::Youtube,
            "https://youtu.be/abcdefghijk?t=20".into(),
        )
        .unwrap();
    let external = store
        .snapshot()
        .books
        .into_iter()
        .find(|b| b.source_url.is_some())
        .unwrap();
    let offset = ReaderPosition {
        track_id: None,
        offset_ms: 5000,
        locator: None,
        voice_id: None,
    };
    store
        .add_bookmark(&external.id, offset.clone(), "Network bookmark".into())
        .unwrap();
    store.set_favorite(&external.id, true).unwrap();
    store
        .record_activity(&external.id, Some(progress.clone()))
        .unwrap();
    assert!(store.open_media(&external.id, Some("any")).is_err());
    assert!(store
        .relink(&external.id, "local.mp3".into(), true, None)
        .is_err());
    store.rescan().unwrap();
    let changed = f._directory.path().join("different-library");
    fs::create_dir(&changed).unwrap();
    fs::write(changed.join("unrelated.txt"), b"not media").unwrap();
    store
        .move_location(f.root.to_str().unwrap(), changed.to_str().unwrap().into())
        .unwrap();
    let reopened = ReaderStore::load(f.state.clone()).unwrap();
    let saved = reopened
        .snapshot()
        .books
        .into_iter()
        .find(|b| b.id == local.id)
        .unwrap();
    assert!(saved.favorite);
    assert_eq!(saved.last_used_at, used);
    assert_eq!(saved.progress, Some(progress));
    assert!(!saved.available);
    let backup = reopened.export().unwrap();
    let exported: serde_json::Value = serde_json::from_str(&backup).unwrap();
    let link = exported["books"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["book"]["id"] == external.id)
        .unwrap();
    assert!(link["root"].is_null());
    assert_eq!(link["files"].as_array().unwrap().len(), 0);
    let mut restored = ReaderStore::load(f._directory.path().join("restored-library")).unwrap();
    restored.restore(&backup).unwrap();
    let recovered = restored
        .snapshot()
        .books
        .into_iter()
        .find(|b| b.id == external.id)
        .unwrap();
    assert!(recovered.available && recovered.favorite && recovered.last_used_at > 0);
    assert_eq!(recovered.position, Some(offset));
    assert_eq!(recovered.bookmarks.len(), 1);
    assert_eq!(fs::read(f.root.join("local.mp3")).unwrap(), b"unchanged");
}

#[test]
fn legacy_library_metadata_defaults_and_invalid_new_fields_refuse_changes() {
    let f = Fixture::new();
    f.put("book.mp3", b"media");
    let store = f.store();
    let mut legacy: serde_json::Value = serde_json::from_str(&store.export().unwrap()).unwrap();
    legacy["version"] = 1.into();
    for field in ["favorite", "lastUsedAt", "sourceUrl", "progress"] {
        legacy["books"][0]["book"]
            .as_object_mut()
            .unwrap()
            .remove(field);
    }
    fs::write(f.state.join("reader.json"), legacy.to_string()).unwrap();
    let mut reopened = ReaderStore::load(f.state.clone()).unwrap();
    let book = reopened.snapshot().books.remove(0);
    assert!(!book.favorite);
    assert_eq!(book.last_used_at, 0);
    assert!(book.progress.is_none());
    assert_eq!(
        fs::read_to_string(f.state.join("reader.json")).unwrap(),
        legacy.to_string()
    );
    let before = reopened.export().unwrap();
    for field in ["favorite", "lastUsedAt", "progress"] {
        let mut bad = legacy.clone();
        bad["books"][0]["book"][field] = "invalid".into();
        assert!(reopened.restore(&bad.to_string()).is_err());
        assert_eq!(reopened.export().unwrap(), before);
    }
    let invalid = ReaderProgress {
        position: f64::NAN,
        total: 1.0,
        anchor: "".into(),
        label: "".into(),
    };
    assert!(reopened.record_activity(&book.id, Some(invalid)).is_err());
    assert_eq!(reopened.export().unwrap(), before);
    reopened.set_favorite(&book.id, true).unwrap();
    let persisted: serde_json::Value = serde_json::from_str(&reopened.export().unwrap()).unwrap();
    assert_eq!(persisted["version"], 3);
}

#[test]
fn external_urls_are_validated_deduplicated_and_cannot_grant_local_authority() {
    let f = Fixture::new();
    let mut store = ReaderStore::load(f.state.clone()).unwrap();
    for url in [
        "file:///secret",
        "javascript:alert(1)",
        "https://user:pass@example.com/x",
        "https://@example.com/x",
        "https://example.com/\nfoo",
        "https://example.com\\@evil.test/x",
    ] {
        assert!(
            store
                .add_link("Bad".into(), ReaderKind::Video, url.into())
                .is_err(),
            "{url}"
        );
    }
    for url in [
        "https://youtube.com.evil.test/watch?v=abcdefghijk",
        "https://youtu.be/short",
        "https://youtube.com/playlist?list=abcdefghijk",
    ] {
        assert!(
            store
                .add_link("Bad".into(), ReaderKind::Youtube, url.into())
                .is_err(),
            "{url}"
        );
    }
    for url in [
        "https://youtu.be/abcdefghijk",
        "https://www.youtube.com/embed/abcdefghijk",
        "https://m.youtube.com/shorts/abcdefghijk",
    ] {
        store
            .add_link("Talk".into(), ReaderKind::Youtube, url.into())
            .unwrap();
    }
    assert_eq!(store.snapshot().books.len(), 1);
    let before = store.export().unwrap();
    let mut forged: serde_json::Value = serde_json::from_str(&before).unwrap();
    forged["books"][0]["authorized"] = true.into();
    assert!(store.restore(&forged.to_string()).is_err());
    assert_eq!(store.export().unwrap(), before);
}

#[test]
fn common_video_containers_are_discovered_but_typescript_is_not() {
    let f = Fixture::new();
    for name in [
        "a.avi", "b.FLV", "c.wmv", "d.mpg", "e.m2ts", "f.vob", "g.3gp", "h.divx", "i.ogm",
        "code.ts",
    ] {
        f.put(name, b"0123456789");
    }
    f.put("recording.ts", &vec![0x47; 1024 * 1024]);
    let books = f.store().snapshot().books;
    let mut titles: Vec<_> = books.iter().map(|b| b.title.as_str()).collect();
    titles.sort_unstable();
    assert_eq!(
        titles,
        ["a", "b", "c", "d", "e", "f", "g", "h", "i", "recording"]
    );
    assert!(books.iter().all(|b| b.kind == ReaderKind::Video));
    assert_eq!(source::media_mime("x.AVI"), "video/x-msvideo");
    assert_eq!(source::media_mime("x.ts"), "video/mp2t");
}

#[test]
fn video_and_extended_audio_use_registered_paths_and_correct_mime() {
    let f = Fixture::new();
    for path in [
        "Album/1.m4a",
        "Album/2.flac",
        "loose.opus",
        "Film/a.mp4",
        "Film/b.webm",
    ] {
        f.put(path, b"0123456789");
    }
    let mut store = f.store();
    let books = store.snapshot().books;
    assert_eq!(books.len(), 4);
    assert_eq!(
        books
            .iter()
            .find(|b| b.title == "Album")
            .unwrap()
            .tracks
            .len(),
        2
    );
    let video = books
        .iter()
        .find(|b| b.kind == ReaderKind::Video && b.title == "a")
        .unwrap();
    assert_eq!(
        store.media_mime(&video.id, &video.tracks[0].id).unwrap(),
        "video/mp4"
    );
    store
        .save_position(&video.id, position(&video.tracks[0].id, 1234))
        .unwrap();
    assert!(store
        .save_position(&video.id, position("unknown", 1234))
        .is_err());
    store
        .open_media(&video.id, Some(&video.tracks[0].id))
        .unwrap();
    assert_eq!(source::media_mime("chapter.m4b"), "audio/mp4");
    assert_eq!(source::media_mime("film.webm"), "video/webm");
    let store = Arc::new(Mutex::new(store));
    let server = stream::MediaServer::start(store).unwrap();
    let url = server.url(&video.id, &video.tracks[0].id).unwrap();
    let response =
        String::from_utf8(http(&url, "GET", "Range: bytes=2-5\r\n", None, None)).unwrap();
    assert!(response.starts_with("HTTP/1.1 206"));
    assert!(response.contains("Content-Type: video/mp4"));
    assert!(response.ends_with("\r\n\r\n2345"));
    let head = String::from_utf8(http(&url, "HEAD", "", None, None)).unwrap();
    assert!(head.contains("Content-Type: video/mp4"));
    assert!(head.ends_with("\r\n\r\n"));
    f.put("Film/a.mp4", b"replacement");
    assert!(http(&url, "GET", "", None, None).starts_with(b"HTTP/1.1 410"));
}

#[test]
fn discovery_groups_top_folders_and_naturally_sorts_discs_and_chapters() {
    let f = Fixture::new();
    for path in [
        "Novel/Disc 2/10.mp3",
        "Novel/Disc 1/10.mp3",
        "Novel/Disc 1/2.mp3",
        "Novel/Disc 1/1.MP3",
        "single.mp3",
        "nested/a/book.epub",
        "nested/b/book.EPUB",
    ] {
        f.put(path, b"media");
    }
    f.put("ignored.txt", b"not media");
    let store = f.store();
    let snapshot = store.snapshot();
    assert_eq!(snapshot.books.len(), 4);
    let novel = snapshot.books.iter().find(|b| b.title == "Novel").unwrap();
    assert_eq!(
        novel
            .tracks
            .iter()
            .map(|t| t.relative_path.as_str())
            .collect::<Vec<_>>(),
        [
            "Novel/Disc 1/1.MP3",
            "Novel/Disc 1/2.mp3",
            "Novel/Disc 1/10.mp3",
            "Novel/Disc 2/10.mp3"
        ]
    );
    assert_eq!(
        snapshot
            .books
            .iter()
            .filter(|b| b.kind == ReaderKind::Epub)
            .count(),
        2
    );
    assert_eq!(
        source::natural_cmp("track999999999999999999999.mp3", "track10.mp3"),
        std::cmp::Ordering::Greater
    );
}

#[test]
fn progress_bookmarks_and_manual_order_survive_restart_and_rescan() {
    let f = Fixture::new();
    f.put("Novel/1.mp3", b"one");
    f.put("Novel/2.mp3", b"two");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let saved = position(&book.tracks[1].id, 456_789);
    let bookmark = store
        .add_bookmark(&book.id, saved.clone(), "Remember".into())
        .unwrap();
    let order = book
        .tracks
        .iter()
        .rev()
        .map(|t| t.id.clone())
        .collect::<Vec<_>>();
    store.reorder(&book.id, order.clone()).unwrap();
    drop(store);
    f.put("Novel/0.mp3", b"new");
    let mut store = ReaderStore::load(f.state.clone()).unwrap();
    let reloaded = store.rescan().unwrap().books.remove(0);
    assert_eq!(reloaded.id, book.id);
    assert_eq!(reloaded.position, Some(saved));
    assert_eq!(reloaded.bookmarks[0].id, bookmark.id);
    assert_eq!(
        reloaded.tracks[..2]
            .iter()
            .map(|t| &t.id)
            .collect::<Vec<_>>(),
        order.iter().collect::<Vec<_>>()
    );
    store.delete_bookmark(&book.id, &bookmark.id).unwrap();
    assert!(
        ReaderStore::load(f.state.clone()).unwrap().snapshot().books[0]
            .bookmarks
            .is_empty()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&f.state).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            fs::metadata(f.state.join("reader.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}

#[test]
fn editing_bookmark_note_keeps_position_and_identity_and_persists() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let bookmark = store
        .add_bookmark(&book.id, position(&book.tracks[0].id, 500), "before".into())
        .unwrap();
    store
        .save_position(&book.id, position(&book.tracks[0].id, 900))
        .unwrap();
    let updated = store
        .update_bookmark(&book.id, &bookmark.id, "after".into())
        .unwrap();
    assert_eq!(updated.id, bookmark.id);
    assert_eq!(updated.position, bookmark.position);
    assert_eq!(updated.created_at, bookmark.created_at);
    assert_eq!(updated.note, "after");
    assert!(store
        .update_bookmark(&book.id, &bookmark.id, "x".repeat(16_385))
        .is_err());
    assert!(store
        .update_bookmark(&book.id, "unknown", "no".into())
        .is_err());
    let reloaded = ReaderStore::load(f.state.clone()).unwrap().snapshot();
    assert_eq!(reloaded.books[0].position.as_ref().unwrap().offset_ms, 900);
    assert_eq!(reloaded.books[0].bookmarks[0].note, "after");
}

#[test]
fn missing_and_replaced_media_never_reset_or_silently_resume() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let saved = position(&book.tracks[0].id, 5000);
    store.save_position(&book.id, saved.clone()).unwrap();
    fs::rename(f.root.join("one.mp3"), f.root.join("moved.mp3")).unwrap();
    let snapshot = store.rescan().unwrap();
    assert!(
        !snapshot
            .books
            .iter()
            .find(|b| b.id == book.id)
            .unwrap()
            .available
    );
    assert!(store
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    store.relink(&book.id, "moved.mp3".into(), true, None).unwrap();
    assert_eq!(store.snapshot().books.len(), 1);
    f.put("moved.mp3", b"different replacement");
    assert!(!store.rescan().unwrap().books[0].available);
    assert!(store.relink(&book.id, "moved.mp3".into(), false, None).is_err());
    store.relink(&book.id, "moved.mp3".into(), true, None).unwrap();
    assert_eq!(store.snapshot().books[0].position, Some(saved));
    assert!(store.open_media(&book.id, Some(&book.tracks[0].id)).is_ok());
}

#[test]
fn folder_rename_keeps_track_identity_and_replaced_root_needs_confirmation() {
    let f = Fixture::new();
    f.put("old/Disc 1/1.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    fs::rename(f.root.join("old"), f.root.join("new")).unwrap();
    store.relink(&book.id, "new".into(), false, None).unwrap();
    assert_eq!(store.snapshot().books[0].tracks[0].id, book.tracks[0].id);
    fs::rename(&f.root, f.root.with_file_name("original-library")).unwrap();
    fs::create_dir(&f.root).unwrap();
    f.put("new/Disc 1/1.mp3", b"one");
    assert!(store
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    assert!(!store.rescan().unwrap().books[0].available);
    store.rescan().unwrap();
    assert!(!store.snapshot().books[0].available);
    assert!(store.relink(&book.id, "new".into(), false, None).is_err());
    store.relink(&book.id, "new".into(), true, None).unwrap();
    assert!(store.snapshot().books[0].available);
}

#[cfg(unix)]
#[test]
fn symlinks_traversals_and_changed_parent_directories_cannot_escape_registration() {
    use std::os::unix::fs::symlink;
    let f = Fixture::new();
    let outside = f._directory.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("secret.mp3"), b"outside").unwrap();
    symlink(&outside, f.root.join("link")).unwrap();
    symlink(outside.join("secret.mp3"), f.root.join("secret.mp3")).unwrap();
    f.put("safe/secret.mp3", b"inside");
    let store = f.store();
    assert_eq!(store.snapshot().books.len(), 1);
    let book = store.snapshot().books.remove(0);
    fs::rename(f.root.join("safe"), f.root.join("retained")).unwrap();
    symlink(&outside, f.root.join("safe")).unwrap();
    assert!(store
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    let (dir, _) = source::root(f.root.to_str().unwrap()).unwrap();
    for path in [
        "../outside/secret.mp3",
        "/etc/passwd",
        "a/../secret.mp3",
        "a//secret.mp3",
        "a\\secret.mp3",
        "safe/secret.mp3",
        "secret.mp3",
    ] {
        assert!(source::open(&dir, path).is_err(), "{path}");
    }
    symlink(&f.root, f._directory.path().join("linked-library")).unwrap();
    assert!(source::root(f._directory.path().join("linked-library").to_str().unwrap()).is_err());
}

#[test]
fn epub_size_bound_and_positions_are_independent_from_audio() {
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    f.put("audio.mp3", b"mp3");
    let mut store = f.store();
    let books = store.snapshot().books;
    let epub = books.iter().find(|b| b.kind == ReaderKind::Epub).unwrap();
    let audio = books.iter().find(|b| b.kind == ReaderKind::Audio).unwrap();
    let locator = ReaderPosition {
        track_id: None,
        offset_ms: 0,
        voice_id: None,
        locator: Some(EpubLocation {
            kind: "epub".into(),
            cfi: "epubcfi(/6/2!/4/2:0)".into(),
            renderer_version: "foliate".into(),
        }),
    };
    store.save_position(&epub.id, locator.clone()).unwrap();
    assert!(store.save_position(&audio.id, locator.clone()).is_err());
    assert!(store
        .save_position(&epub.id, position(&audio.tracks[0].id, 0))
        .is_err());
    assert_eq!(store.read_epub(&epub.id).unwrap(), b"PK");
    assert_eq!(
        store
            .snapshot()
            .books
            .iter()
            .find(|b| b.id == audio.id)
            .unwrap()
            .position,
        None
    );
    fs::OpenOptions::new()
        .write(true)
        .open(f.root.join("book.epub"))
        .unwrap()
        .set_len(source::MAX_EPUB_BYTES + 1)
        .unwrap();
    store.relink(&epub.id, "book.epub".into(), true, None).unwrap();
    assert!(store.read_epub(&epub.id).unwrap_err().contains("128 MiB"));
    assert_eq!(
        store
            .snapshot()
            .books
            .iter()
            .find(|b| b.id == epub.id)
            .unwrap()
            .position,
        Some(locator)
    );
}

#[test]
fn backup_merges_history_without_granting_filesystem_access() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let saved = position(&book.tracks[0].id, 1234);
    store
        .add_bookmark(&book.id, saved.clone(), "".into())
        .unwrap();
    let backup = store.export().unwrap();
    let destination = f._directory.path().join("restored");
    let mut restored = ReaderStore::load(destination).unwrap();
    let snapshot = restored.restore(&backup).unwrap();
    assert_eq!(snapshot.library_path, None);
    assert!(!snapshot.books[0].available);
    assert!(restored
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    restored
        .add_location(f.root.to_str().unwrap().into())
        .unwrap();
    restored.relink(&book.id, "one.mp3".into(), false, None).unwrap();
    assert_eq!(restored.snapshot().books.len(), 1);
    assert_eq!(restored.snapshot().books[0].position, Some(saved));
    assert_eq!(restored.snapshot().books[0].bookmarks.len(), 1);
    restored.restore(&backup).unwrap();
    assert_eq!(restored.snapshot().books[0].bookmarks.len(), 1);
    let mut invalid: serde_json::Value = serde_json::from_str(&backup).unwrap();
    invalid["books"][0]["files"][0]["path"] = "../secret.mp3".into();
    assert!(restored.restore(&invalid.to_string()).is_err());
    assert_eq!(restored.snapshot().books[0].bookmarks.len(), 1);
}

#[test]
fn corrupted_database_is_not_replaced_and_invalid_mutations_are_atomic() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let before = store.export().unwrap();
    assert!(store
        .save_position(&book.id, position("unregistered", 10))
        .is_err());
    assert!(store
        .reorder(
            &book.id,
            vec![book.tracks[0].id.clone(), book.tracks[0].id.clone()]
        )
        .is_err());
    assert_eq!(store.export().unwrap(), before);
    fs::write(f.state.join("reader.json"), b"broken").unwrap();
    assert!(ReaderStore::load(f.state.clone()).is_err());
    assert_eq!(fs::read(f.state.join("reader.json")).unwrap(), b"broken");
}

#[test]
fn checkpoints_saved_during_scan_survive_and_old_library_scan_is_rejected() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let scan = store.prepare_scan().unwrap().run().unwrap();
    let saved = position(&book.tracks[0].id, 12_345);
    store.save_position(&book.id, saved.clone()).unwrap();
    store.finish_scan(Ok(scan)).unwrap();
    assert_eq!(store.snapshot().books[0].position, Some(saved));
    let stale = store.prepare_scan().unwrap().run().unwrap();
    let other = f._directory.path().join("other-library");
    fs::create_dir(&other).unwrap();
    store.add_location(other.to_str().unwrap().into()).unwrap();
    assert!(store.finish_scan(Ok(stale)).is_err());
}

#[test]
fn overlapping_epub_verification_scans_preserve_concurrent_reader_metadata() {
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let generation = store.generation();
    let first = store.prepare_scan().unwrap().run().unwrap();
    let second = store.prepare_scan().unwrap().run().unwrap();
    let saved: ReaderPosition = serde_json::from_str(include_str!(
        "../../../tests/fixtures/private-reader-position.json"
    ))
    .unwrap();
    let progress = ReaderProgress {
        position: 0.4,
        total: 1.0,
        anchor: saved.locator.as_ref().unwrap().cfi.clone(),
        label: "Reading".into(),
    };
    store.save_position(&book.id, saved.clone()).unwrap();
    store
        .record_activity(&book.id, Some(progress.clone()))
        .unwrap();
    store.finish_scan(Ok(first)).unwrap();
    store.set_favorite(&book.id, true).unwrap();
    let bookmark = store
        .add_bookmark(&book.id, saved.clone(), "Keep".into())
        .unwrap();
    let used = store.snapshot().books[0].last_used_at;
    let snapshot = store.finish_scan(Ok(second)).unwrap();
    assert!(snapshot.error.is_none());
    assert!(snapshot.books[0].available);
    assert_eq!(store.generation(), generation);
    assert_eq!(store.read_epub(&book.id).unwrap(), b"PK");
    let reopened = ReaderStore::load(f.state.clone()).unwrap();
    let recovered = &reopened.snapshot().books[0];
    assert_eq!(recovered.position, Some(saved));
    assert_eq!(recovered.progress, Some(progress));
    assert_eq!(recovered.last_used_at, used);
    assert!(used > 0 && recovered.favorite);
    assert_eq!(recovered.bookmarks[0].id, bookmark.id);
}

#[test]
fn scan_that_registers_new_sources_still_invalidates_older_verification() {
    for new_source in ["Novel/2.mp3", "new.epub"] {
        let f = Fixture::new();
        f.put("Novel/1.mp3", b"one");
        let mut store = f.store();
        let generation = store.generation();
        let stale = store.prepare_scan().unwrap().run().unwrap();
        f.put(new_source, b"new");
        store.rescan().unwrap();
        assert_ne!(store.generation(), generation);
        let before = store.export().unwrap();
        assert!(store
            .finish_scan(Ok(stale))
            .unwrap_err()
            .contains("registrations changed"));
        assert_eq!(store.export().unwrap(), before);
    }
}

#[test]
fn unchanged_scan_generation_does_not_authorize_replaced_epub_or_root() {
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let generation = store.generation();
    let pending = store.prepare_scan().unwrap().run().unwrap();
    f.put("book.epub", b"replacement");
    store.rescan().unwrap();
    assert_eq!(store.generation(), generation);
    store.finish_scan(Ok(pending)).unwrap();
    assert!(store.read_epub(&book.id).is_err());
    let pending = store.prepare_scan().unwrap().run().unwrap();
    fs::rename(&f.root, f._directory.path().join("original")).unwrap();
    fs::create_dir(&f.root).unwrap();
    f.put("book.epub", b"PK");
    assert!(store
        .finish_scan(Ok(pending))
        .unwrap_err()
        .contains("registrations changed"));
    assert!(store.read_epub(&book.id).is_err());
}

#[cfg(unix)]
#[test]
fn fifo_replacement_is_rejected_without_waiting_for_a_writer() {
    use std::ffi::CString;
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let store = f.store();
    let book = store.snapshot().books.remove(0);
    fs::rename(f.root.join("one.mp3"), f.root.join("retained.mp3")).unwrap();
    let path = CString::new(f.root.join("one.mp3").as_os_str().as_encoded_bytes()).unwrap();
    // SAFETY: CString is terminated and alive for the syscall.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    assert!(store
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
}

#[test]
fn ranges_include_suffix_open_ended_and_unsatisfiable_cases() {
    assert_eq!(stream::byte_range(None, 10).unwrap(), None);
    for (value, expected) in [
        ("bytes=1-3", (1, 3)),
        ("bytes=5-", (5, 9)),
        ("bytes=-3", (7, 9)),
        ("bytes=0-999", (0, 9)),
        ("bytes=-999", (0, 9)),
    ] {
        assert_eq!(stream::byte_range(Some(value), 10).unwrap(), Some(expected));
    }
    for value in [
        "bytes=10-",
        "bytes=4-3",
        "bytes=-0",
        "bytes=0-1,3-4",
        "bytes=+1-2",
        "items=1-2",
        "bytes=-",
        "bytes=18446744073709551616-",
    ] {
        assert!(stream::byte_range(Some(value), 10).is_err(), "{value}");
    }
    assert!(stream::byte_range(Some("bytes=0-"), 0).is_err());
}

#[test]
fn epub_locator_uses_existing_reader_kind_discriminator() {
    let wire = serde_json::json!({
        "offsetMs": 0,
        "locator": {
            "kind": "epub",
            "cfi": "epubcfi(/6/2!/4/2:0)",
            "rendererVersion": "foliate"
        }
    });
    let position: ReaderPosition = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(position).unwrap(), wire);
    assert!(serde_json::from_value::<ReaderPosition>(serde_json::json!({
        "offsetMs": 0,
        "locator": {
            "type": "epub",
            "cfi": "epubcfi(/6/2!/4/2:0)",
            "rendererVersion": "foliate"
        }
    }))
    .is_err());
}

#[test]
fn shared_epub_position_survives_restart_bookmark_and_backup_without_conversion() {
    assert_epub_position_roundtrip(None);
}

#[test]
fn voice_aware_epub_position_survives_restart_bookmark_and_backup() {
    assert_epub_position_roundtrip(Some("offline-voice_1"));
}

fn assert_epub_position_roundtrip(voice_id: Option<&str>) {
    let mut fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/private-reader-position.json"
    ))
    .unwrap();
    if let Some(voice_id) = voice_id {
        fixture["voiceId"] = voice_id.into();
    }
    let position: ReaderPosition = serde_json::from_value(fixture.clone()).unwrap();
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    store.save_position(&book.id, position.clone()).unwrap();
    store
        .add_bookmark(&book.id, position, "Synthetic note".into())
        .unwrap();
    drop(store);

    let reopened = ReaderStore::load(f.state.clone()).unwrap();
    let backup = reopened.export().unwrap();
    let exported: serde_json::Value = serde_json::from_str(&backup).unwrap();
    assert_eq!(exported["books"][0]["book"]["position"], fixture);
    assert_eq!(
        exported["books"][0]["book"]["bookmarks"][0]["position"],
        fixture
    );

    let mut restored = ReaderStore::load(f._directory.path().join("restored-epub")).unwrap();
    let snapshot = restored.restore(&backup).unwrap();
    assert_eq!(
        serde_json::to_value(&snapshot.books[0].position).unwrap(),
        fixture
    );
    assert_eq!(
        serde_json::to_value(&snapshot.books[0].bookmarks[0].position).unwrap(),
        fixture
    );
    assert!(!snapshot.books[0].available);
    assert!(restored.read_epub(&book.id).is_err());
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires native WebKitGTK, GStreamer audio, ffmpeg, xvfb-run and Python GI"]
fn actual_webkit_seeks_and_resumes_two_hour_external_audio() {
    let f = Fixture::new();
    let encoded = std::process::Command::new("timeout")
        .args([
            "90",
            "ffmpeg",
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=24000:cl=mono",
            "-t",
            "7200",
            "-c:a",
            "libmp3lame",
            "-b:a",
            "32k",
            "-threads",
            "1",
        ])
        .arg(f.root.join("silence.mp3"))
        .output()
        .unwrap();
    assert!(
        encoded.status.success(),
        "{}",
        String::from_utf8_lossy(&encoded.stderr)
    );
    let store = Arc::new(Mutex::new(f.store()));
    let book = store.lock().unwrap().snapshot().books.remove(0);
    let server = stream::MediaServer::start(store).unwrap();
    let url = server.url(&book.id, &book.tracks[0].id).unwrap();
    let output = std::process::Command::new("timeout")
        .args(["60", "xvfb-run", "-a", "/usr/bin/python3"])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/privateReader.audio.webkit.py"))
        .arg(url)
        .env("GDK_BACKEND", "x11")
        .env("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn http(url: &str, method: &str, extra: &str, route: Option<&str>, host: Option<&str>) -> Vec<u8> {
    let rest = url.strip_prefix("http://").unwrap();
    let (address, path) = rest.split_once('/').unwrap();
    let mut connection = TcpStream::connect(address).unwrap();
    connection
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    write!(
        connection,
        "{method} /{} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n{extra}\r\n",
        route.unwrap_or(path),
        host.unwrap_or(address)
    )
    .unwrap();
    let mut response = Vec::new();
    match connection.read_to_end(&mut response) {
        Ok(_) => {}
        Err(error)
            if error.kind() == std::io::ErrorKind::ConnectionReset
                && response.starts_with(b"HTTP/1.1 ") => {}
        Err(error) => panic!("HTTP response failed: {error}"),
    }
    response
}

#[test]
fn loopback_stream_enforces_capabilities_ranges_head_and_source_revalidation() {
    let f = Fixture::new();
    f.put("one.mp3", b"0123456789");
    let store = Arc::new(Mutex::new(f.store()));
    let book = store.lock().unwrap().snapshot().books.remove(0);
    let server = stream::MediaServer::start(store.clone()).unwrap();
    let url = server.url(&book.id, &book.tracks[0].id).unwrap();
    let response =
        String::from_utf8(http(&url, "GET", "Range: bytes=2-5\r\n", None, None)).unwrap();
    assert!(response.starts_with("HTTP/1.1 206"));
    assert!(response
        .to_lowercase()
        .contains("content-range: bytes 2-5/10"));
    assert!(response.ends_with("\r\n\r\n2345"));
    let head = String::from_utf8(http(&url, "HEAD", "", None, None)).unwrap();
    assert!(head.starts_with("HTTP/1.1 200"));
    assert!(head.to_lowercase().contains("content-length: 10"));
    assert!(head.ends_with("\r\n\r\n"));
    for origin in ["tauri://localhost", "http://127.0.0.1:5173"] {
        let response = String::from_utf8(http(
            &url,
            "GET",
            &format!("Origin: {origin}\r\n"),
            None,
            None,
        ))
        .unwrap();
        assert!(response.starts_with("HTTP/1.1 200"));
        assert!(response
            .to_lowercase()
            .contains(&format!("access-control-allow-origin: {origin}")));
    }
    for (method, extra, route, host) in [
        ("GET", "", Some("../../one.mp3"), None),
        ("GET", "", None, Some("evil.example")),
        ("GET", "Origin: https://evil.example\r\n", None, None),
        ("POST", "", None, None),
    ] {
        assert!(http(&url, method, extra, route, host).starts_with(b"HTTP/1.1 404"));
    }
    assert!(http(&url, "GET", "Range: bytes=12-\r\n", None, None).starts_with(b"HTTP/1.1 416"));
    f.put("one.mp3", b"replacement");
    assert!(http(&url, "GET", "", None, None).starts_with(b"HTTP/1.1 410"));
    server.revoke();
    assert!(http(&url, "GET", "", None, None).starts_with(b"HTTP/1.1 404"));
}

#[test]
fn large_audio_is_registered_and_seekable_without_full_read() {
    let f = Fixture::new();
    f.put("huge.mp3", b"");
    let file = fs::OpenOptions::new()
        .write(true)
        .open(f.root.join("huge.mp3"))
        .unwrap();
    file.set_len(8 * 1024 * 1024 * 1024).unwrap();
    drop(file);
    let store = Arc::new(Mutex::new(f.store()));
    let book = store.lock().unwrap().snapshot().books.remove(0);
    let server = stream::MediaServer::start(store).unwrap();
    let url = server.url(&book.id, &book.tracks[0].id).unwrap();
    let response = http(&url, "GET", "Range: bytes=-4\r\n", None, None);
    assert!(response.starts_with(b"HTTP/1.1 206"));
    assert!(response.ends_with(&[0, 0, 0, 0]));
    assert!(response.len() < 1024);
    assert!(Path::new(&f.state.join("reader.json")).exists());
}

#[test]
fn equal_size_preserved_mtime_replacement_and_in_place_edits_need_confirmation() {
    let f = Fixture::new();
    f.put("one.mp3", b"original");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let original_time = fs::metadata(f.root.join("one.mp3"))
        .unwrap()
        .modified()
        .unwrap();
    f.put("replacement.mp3", b"replaced");
    fs::OpenOptions::new()
        .write(true)
        .open(f.root.join("replacement.mp3"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(original_time))
        .unwrap();
    fs::rename(f.root.join("replacement.mp3"), f.root.join("one.mp3")).unwrap();
    assert!(store
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    assert!(store.relink(&book.id, "one.mp3".into(), false, None).is_err());
    store.relink(&book.id, "one.mp3".into(), true, None).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2));
    f.put("one.mp3", b"modified");
    fs::OpenOptions::new()
        .write(true)
        .open(f.root.join("one.mp3"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(original_time))
        .unwrap();
    assert!(store
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    assert!(store.relink(&book.id, "one.mp3".into(), false, None).is_err());
    store.relink(&book.id, "one.mp3".into(), true, None).unwrap();
}

#[test]
fn stale_scan_cannot_resurrect_pre_relink_registration() {
    let f = Fixture::new();
    f.put("old/1.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let stale = store.prepare_scan().unwrap().run().unwrap();
    fs::rename(f.root.join("old"), f.root.join("new")).unwrap();
    store.relink(&book.id, "new".into(), true, None).unwrap();
    assert!(store.finish_scan(Ok(stale)).is_err());
    let snapshot = store.snapshot();
    assert_eq!(snapshot.books.len(), 1);
    assert!(snapshot.books[0].available);
    assert_eq!(snapshot.books[0].tracks[0].relative_path, "new/1.mp3");
}

#[test]
fn repeated_and_newer_backups_merge_offline_without_source_authority() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let mut original = f.store();
    let book = original.snapshot().books.remove(0);
    original
        .add_bookmark(&book.id, position(&book.tracks[0].id, 100), "first".into())
        .unwrap();
    let first = original.export().unwrap();
    let mut restored = ReaderStore::load(f._directory.path().join("offline")).unwrap();
    restored.restore(&first).unwrap();
    restored.restore(&first).unwrap();
    original
        .add_bookmark(&book.id, position(&book.tracks[0].id, 200), "second".into())
        .unwrap();
    restored.restore(&original.export().unwrap()).unwrap();
    let snapshot = restored.snapshot();
    assert_eq!(snapshot.library_path, None);
    assert_eq!(snapshot.books.len(), 1);
    assert_eq!(snapshot.books[0].bookmarks.len(), 2);
    assert!(!snapshot.books[0].available);
    assert!(restored
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    restored
        .add_location(f.root.to_str().unwrap().into())
        .unwrap();
    assert!(restored
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_err());
    restored.relink(&book.id, "one.mp3".into(), false, None).unwrap();
    assert!(restored
        .open_media(&book.id, Some(&book.tracks[0].id))
        .is_ok());
}

#[test]
fn library_selection_and_relink_scans_allow_concurrent_durable_checkpoints() {
    use super::ReaderState;
    use std::sync::{mpsc, Barrier};
    use std::time::Duration;
    let f = Fixture::new();
    f.put("old/1.mp3", b"one");
    let state = Arc::new(ReaderState::default());
    let book = state
        .add_location(f.state.clone(), f.root.to_str().unwrap().into())
        .unwrap()
        .books
        .remove(0);
    let second = f._directory.path().join("second-library");
    fs::create_dir(&second).unwrap();
    for relink in [false, true] {
        if relink {
            fs::rename(f.root.join("old"), f.root.join("new")).unwrap();
        }
        let entered = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));
        let (worker, worker_dir, root, id, worker_entered, worker_release) = (
            state.clone(),
            f.state.clone(),
            second.to_str().unwrap().to_owned(),
            book.id.clone(),
            entered.clone(),
            release.clone(),
        );
        let scan_thread = std::thread::spawn(move || {
            let scan = move |job: super::store::ScanJob| {
                worker_entered.wait();
                worker_release.wait();
                job.run()
            };
            if relink {
                worker.relink_with_scan(worker_dir, &id, "new".into(), true, None, scan)
            } else {
                worker.add_location_with_scan(worker_dir, root, scan)
            }
        });
        entered.wait();
        let (tx, rx) = mpsc::channel();
        let (worker, worker_dir, id, track) = (
            state.clone(),
            f.state.clone(),
            book.id.clone(),
            book.tracks[0].id.clone(),
        );
        let checkpoint = std::thread::spawn(move || {
            tx.send(worker.with_store(worker_dir, |store| {
                store.save_position(&id, position(&track, 42_000))
            }))
            .unwrap();
        });
        let saved = rx.recv_timeout(Duration::from_secs(2));
        // Always release the worker even when asserting a failed concurrency test.
        release.wait();
        checkpoint.join().unwrap();
        assert!(saved.unwrap().is_ok());
        scan_thread.join().unwrap().unwrap();
        assert_eq!(
            ReaderStore::load(f.state.clone()).unwrap().snapshot().books[0]
                .position
                .as_ref()
                .unwrap()
                .offset_ms,
            42_000
        );
    }
}

fn wait_for_connections(server: &stream::MediaServer, expected: usize) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        if server.active_connections() == expected {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(server.active_connections(), expected);
}

#[test]
fn incomplete_headers_have_bounded_connections_and_absolute_deadline() {
    use std::time::Duration;
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let store = Arc::new(Mutex::new(f.store()));
    let book = store.lock().unwrap().snapshot().books.remove(0);
    let server = stream::MediaServer::start_with_timeouts(
        store,
        Duration::from_millis(150),
        Duration::from_millis(150),
    )
    .unwrap();
    let url = server.url(&book.id, &book.tracks[0].id).unwrap();
    let address = url
        .strip_prefix("http://")
        .unwrap()
        .split('/')
        .next()
        .unwrap();
    let mut clients = Vec::new();
    for _ in 0..12 {
        let mut client = TcpStream::connect(address).unwrap();
        client.write_all(b"GET /").unwrap();
        clients.push(client);
    }
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    while std::time::Instant::now() < deadline {
        assert!(server.active_connections() <= 4);
        std::thread::sleep(Duration::from_millis(5));
    }
    wait_for_connections(&server, 0);
    assert!(http(&url, "HEAD", "", None, None).starts_with(b"HTTP/1.1 200"));
    // Oversized and duplicate sensitive headers are rejected before routing.
    assert!(http(
        &url,
        "GET",
        &format!("X-Padding: {}\r\n", "x".repeat(17_000)),
        None,
        None
    )
    .starts_with(b"HTTP/1.1 400"));
    assert!(http(&url, "GET", "Host: evil.example\r\n", None, None).starts_with(b"HTTP/1.1 400"));
    drop(clients);
}

#[test]
fn stalled_authorized_responses_release_all_workers_on_write_deadline() {
    use std::time::Duration;
    let f = Fixture::new();
    f.put("large.mp3", b"");
    fs::OpenOptions::new()
        .write(true)
        .open(f.root.join("large.mp3"))
        .unwrap()
        .set_len(128 * 1024 * 1024)
        .unwrap();
    let store = Arc::new(Mutex::new(f.store()));
    let book = store.lock().unwrap().snapshot().books.remove(0);
    let server = stream::MediaServer::start_with_timeouts(
        store,
        Duration::from_secs(1),
        Duration::from_millis(200),
    )
    .unwrap();
    let url = server.url(&book.id, &book.tracks[0].id).unwrap();
    let (address, path) = url
        .strip_prefix("http://")
        .unwrap()
        .split_once('/')
        .unwrap();
    let mut clients = Vec::new();
    for _ in 0..4 {
        let mut client = TcpStream::connect(address).unwrap();
        write!(client, "GET /{path} HTTP/1.1\r\nHost: {address}\r\n\r\n").unwrap();
        clients.push(client);
    }
    wait_for_connections(&server, 4);
    wait_for_connections(&server, 0);
    assert!(http(&url, "GET", "Range: bytes=0-3\r\n", None, None).starts_with(b"HTTP/1.1 206"));
    drop(clients);
}

/// Copy a folder as a drive remounted elsewhere presents it: the same names,
/// sizes and modification times under new file IDs.
fn copy_preserving_times(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_preserving_times(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
            let modified = entry.metadata().unwrap().modified().unwrap();
            fs::OpenOptions::new()
                .write(true)
                .open(&target)
                .unwrap()
                .set_times(fs::FileTimes::new().set_modified(modified))
                .unwrap();
        }
    }
}

fn location<'a>(snapshot: &'a ReaderSnapshot, path: &Path) -> &'a ReaderLocation {
    snapshot
        .locations
        .iter()
        .find(|l| l.path == path.to_str().unwrap())
        .unwrap()
}

#[test]
fn version_two_library_becomes_the_first_location_without_a_rewrite_on_load() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    store
        .save_position(&book.id, position(&book.tracks[0].id, 700))
        .unwrap();
    let mut legacy: serde_json::Value = serde_json::from_str(&store.export().unwrap()).unwrap();
    let only = legacy["locations"].as_array_mut().unwrap().remove(0);
    let legacy = {
        let object = legacy.as_object_mut().unwrap();
        object.remove("locations");
        object.insert("library".into(), only);
        object.insert("version".into(), 2.into());
        serde_json::Value::Object(object.clone())
    };
    drop(store);
    fs::write(f.state.join("reader.json"), legacy.to_string()).unwrap();
    let mut reopened = ReaderStore::load(f.state.clone()).unwrap();
    let snapshot = reopened.snapshot();
    assert_eq!(snapshot.locations.len(), 1);
    assert!(location(&snapshot, &f.root).connected);
    assert_eq!(snapshot.library_path.as_deref(), f.root.to_str());
    assert!(snapshot.books[0].available);
    assert_eq!(snapshot.books[0].location.as_deref(), f.root.to_str());
    assert_eq!(
        fs::read_to_string(f.state.join("reader.json")).unwrap(),
        legacy.to_string()
    );
    reopened.set_favorite(&book.id, true).unwrap();
    let persisted: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(f.state.join("reader.json")).unwrap()).unwrap();
    assert_eq!(persisted["version"], 3);
    assert!(persisted.get("library").is_none());
    assert_eq!(persisted["locations"][0]["path"], f.root.to_str().unwrap());
    assert_eq!(reopened.snapshot().books[0].position.as_ref().unwrap().offset_ms, 700);
}

#[test]
fn unplugged_location_keeps_items_history_and_index_and_reports_disconnected() {
    let f = Fixture::new();
    f.put("Novel/1.mp3", b"one");
    f.put("book.epub", b"PK");
    let mut store = f.store();
    let books = store.snapshot().books;
    let novel = books.iter().find(|b| b.kind == ReaderKind::Audio).unwrap().clone();
    store
        .add_bookmark(&novel.id, position(&novel.tracks[0].id, 900), "Kept".into())
        .unwrap();
    let unplugged = f._directory.path().join("unplugged");
    fs::rename(&f.root, &unplugged).unwrap();

    let snapshot = store.rescan().unwrap();
    assert!(snapshot.error.is_none(), "a disconnected location is not a scan error");
    let drive = location(&snapshot, &f.root);
    assert!(!drive.connected);
    assert_eq!(drive.reason.as_deref(), Some(source::NOT_CONNECTED));
    assert_eq!(drive.items, 2);
    assert_eq!(snapshot.books.len(), 2);
    for book in &snapshot.books {
        assert!(book.disconnected && !book.available && book.error.is_none());
        assert_eq!(book.location.as_deref(), f.root.to_str());
    }
    let kept = snapshot.books.iter().find(|b| b.id == novel.id).unwrap();
    assert_eq!(kept.bookmarks[0].note, "Kept");
    assert_eq!(kept.position.as_ref().unwrap().offset_ms, 900);
    let error = store
        .open_media(&novel.id, Some(&novel.tracks[0].id))
        .unwrap_err();
    assert!(error.contains("not available") && error.contains("Plug in"), "{error}");
    let (has_location, records) = store.index_records().unwrap();
    assert!(has_location);
    assert!(records.iter().all(|r| r.disconnected && r.root.as_deref() == f.root.to_str()));
    assert_eq!(store.disconnected_ids().len(), 2);

    // A restart while unplugged still shows the items, as disconnected.
    drop(store);
    let mut store = ReaderStore::load(f.state.clone()).unwrap();
    assert!(store.snapshot().books.iter().all(|b| b.disconnected));

    fs::rename(&unplugged, &f.root).unwrap();
    let snapshot = store.rescan().unwrap();
    assert!(location(&snapshot, &f.root).connected);
    assert!(snapshot.books.iter().all(|b| b.available && !b.disconnected));
    assert!(store.disconnected_ids().is_empty());
    assert!(store.open_media(&novel.id, Some(&novel.tracks[0].id)).is_ok());
}

#[test]
fn remounted_drive_with_new_file_ids_needs_no_relink() {
    let f = Fixture::new();
    f.put("Novel/Disc 1/1.mp3", b"one");
    f.put("book.epub", b"PK");
    let mut store = f.store();
    let books = store.snapshot().books;
    let novel = books.iter().find(|b| b.kind == ReaderKind::Audio).unwrap().clone();
    let saved = position(&novel.tracks[0].id, 4_200);
    store.save_position(&novel.id, saved.clone()).unwrap();
    let generation = store.generation();

    // Unplug, then plug in again: same names, sizes and times; new IDs.
    let remounted = f._directory.path().join("remounted");
    copy_preserving_times(&f.root, &remounted);
    fs::rename(&f.root, f._directory.path().join("unplugged")).unwrap();
    fs::rename(&remounted, &f.root).unwrap();

    assert!(store.open_media(&novel.id, Some(&novel.tracks[0].id)).is_ok());
    let snapshot = store.rescan().unwrap();
    assert!(snapshot.error.is_none());
    assert!(snapshot.books.iter().all(|b| b.available && !b.disconnected));
    assert_eq!(snapshot.books.len(), 2);
    assert_ne!(store.generation(), generation, "the new identity is a registration change");
    let reopened = ReaderStore::load(f.state.clone()).unwrap();
    let reloaded = reopened.snapshot();
    assert!(reloaded.books.iter().all(|b| b.available));
    let book = reloaded.books.iter().find(|b| b.id == novel.id).unwrap();
    assert_eq!(book.position, Some(saved));

    // Back on one mount, a same-size replacement with its time preserved
    // still needs explicit confirmation.
    let original_time = fs::metadata(f.root.join("book.epub")).unwrap().modified().unwrap();
    f.put("replacement.epub", b"XY");
    fs::OpenOptions::new()
        .write(true)
        .open(f.root.join("replacement.epub"))
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(original_time))
        .unwrap();
    fs::rename(f.root.join("replacement.epub"), f.root.join("book.epub")).unwrap();
    let epub = reloaded.books.iter().find(|b| b.kind == ReaderKind::Epub).unwrap();
    assert!(store.read_epub(&epub.id).is_err());
    assert!(store.relink(&epub.id, "book.epub".into(), false, None).is_err());
}

#[test]
fn empty_mount_point_is_disconnected_not_an_emptied_library() {
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    store.set_favorite(&book.id, true).unwrap();
    let unplugged = f._directory.path().join("unplugged");
    fs::rename(&f.root, &unplugged).unwrap();
    fs::create_dir(&f.root).unwrap();

    let snapshot = store.rescan().unwrap();
    let drive = location(&snapshot, &f.root);
    assert!(!drive.connected);
    assert_eq!(drive.reason.as_deref(), Some(source::EMPTY_LOCATION));
    assert_eq!(snapshot.books.len(), 1);
    assert!(snapshot.books[0].disconnected && snapshot.books[0].favorite);

    fs::remove_dir(&f.root).unwrap();
    fs::rename(&unplugged, &f.root).unwrap();
    assert!(store.rescan().unwrap().books[0].available);
}

#[test]
fn several_locations_are_scanned_and_reported_independently() {
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    let card = f._directory.path().join("sd-card");
    fs::create_dir(&card).unwrap();
    fs::write(card.join("talk.mp3"), b"talk").unwrap();
    let mut store = f.store();
    let snapshot = store.add_location(card.to_str().unwrap().into()).unwrap();
    assert_eq!(snapshot.locations.len(), 2);
    assert_eq!(snapshot.books.len(), 2);
    let talk = snapshot.books.iter().find(|b| b.kind == ReaderKind::Audio).unwrap().clone();
    assert_eq!(talk.location.as_deref(), card.to_str());
    assert!(store.open_media(&talk.id, Some(&talk.tracks[0].id)).is_ok());

    fs::rename(&card, f._directory.path().join("card-removed")).unwrap();
    let snapshot = store.rescan().unwrap();
    assert!(location(&snapshot, &f.root).connected);
    assert!(!location(&snapshot, &card).connected);
    assert_eq!(location(&snapshot, &card).items, 1);
    let epub = snapshot.books.iter().find(|b| b.kind == ReaderKind::Epub).unwrap();
    assert!(epub.available && !epub.disconnected);
    let talk = snapshot.books.iter().find(|b| b.id == talk.id).unwrap();
    assert!(talk.disconnected && !talk.available);
    assert!(store.read_epub(&epub.id).is_ok());
    assert_eq!(store.disconnected_ids(), [talk.id.clone()].into_iter().collect());
}

#[test]
fn locations_cannot_repeat_or_nest() {
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    let mut store = f.store();
    let before = store.export().unwrap();
    let inside = f.root.join("inner");
    fs::create_dir(&inside).unwrap();
    let root = f.root.to_str().unwrap();
    for path in [
        root.to_owned(),
        format!("{root}/"),
        inside.to_str().unwrap().to_owned(),
        f._directory.path().to_str().unwrap().to_owned(),
        "relative/books".to_owned(),
    ] {
        assert!(store.add_location(path.clone()).is_err(), "{path}");
    }
    assert_eq!(store.export().unwrap(), before);
    let sibling = f._directory.path().join("library-two");
    fs::create_dir(&sibling).unwrap();
    store.add_location(sibling.to_str().unwrap().into()).unwrap();
    assert_eq!(store.snapshot().locations.len(), 2);
    let missing = f._directory.path().join("not-plugged-in");
    let error = store.add_location(missing.to_str().unwrap().into()).unwrap_err();
    assert!(error.contains(source::NOT_CONNECTED), "{error}");
}

#[test]
fn removing_a_location_forgets_only_its_items() {
    let f = Fixture::new();
    f.put("book.epub", b"PK");
    let card = f._directory.path().join("sd-card");
    fs::create_dir(&card).unwrap();
    fs::write(card.join("talk.mp3"), b"talk").unwrap();
    let mut store = f.store();
    store.add_location(card.to_str().unwrap().into()).unwrap();
    store
        .add_link("Talk".into(), ReaderKind::Youtube, "https://youtu.be/abcdefghijk".into())
        .unwrap();
    let generation = store.generation();
    let snapshot = store.remove_location(card.to_str().unwrap()).unwrap();
    assert_ne!(store.generation(), generation);
    assert_eq!(snapshot.locations.len(), 1);
    assert_eq!(snapshot.books.len(), 2);
    assert!(snapshot.books.iter().all(|b| b.kind != ReaderKind::Audio));
    assert!(card.join("talk.mp3").exists(), "files in the folder are never touched");
    assert!(store.remove_location(card.to_str().unwrap()).is_err());
    let reopened = ReaderStore::load(f.state.clone()).unwrap().snapshot();
    assert_eq!(reopened.books.len(), 2);
    assert_eq!(reopened.locations.len(), 1);
}

#[test]
fn moving_a_location_to_a_new_mount_path_keeps_items_and_history() {
    let f = Fixture::new();
    f.put("Novel/1.mp3", b"one");
    let mut store = f.store();
    let book = store.snapshot().books.remove(0);
    let saved = position(&book.tracks[0].id, 1_234);
    store
        .add_bookmark(&book.id, saved.clone(), "Remember".into())
        .unwrap();
    let mounted = f._directory.path().join("mounted-elsewhere");
    copy_preserving_times(&f.root, &mounted);
    fs::rename(&f.root, f._directory.path().join("old-mount")).unwrap();
    assert!(store.rescan().unwrap().books[0].disconnected);

    let snapshot = store
        .move_location(f.root.to_str().unwrap(), mounted.to_str().unwrap().into())
        .unwrap();
    assert_eq!(snapshot.locations.len(), 1);
    assert!(location(&snapshot, &mounted).connected);
    assert_eq!(snapshot.books.len(), 1);
    let moved = &snapshot.books[0];
    assert_eq!(moved.id, book.id);
    assert!(moved.available && !moved.disconnected);
    assert_eq!(moved.location.as_deref(), mounted.to_str());
    assert_eq!(moved.position, Some(saved));
    assert_eq!(moved.bookmarks[0].note, "Remember");
    assert!(store.open_media(&book.id, Some(&book.tracks[0].id)).is_ok());
    let empty = f._directory.path().join("empty");
    fs::create_dir(&empty).unwrap();
    let error = store
        .move_location(mounted.to_str().unwrap(), empty.to_str().unwrap().into())
        .unwrap_err();
    assert!(error.contains(source::EMPTY_LOCATION), "{error}");
}

#[test]
fn relink_can_choose_a_file_in_another_location_with_confirmation() {
    let f = Fixture::new();
    f.put("one.mp3", b"one");
    f.put("stays.epub", b"PK");
    let card = f._directory.path().join("sd-card");
    fs::create_dir(&card).unwrap();
    let mut store = f.store();
    let book = store
        .snapshot()
        .books
        .into_iter()
        .find(|b| b.kind == ReaderKind::Audio)
        .unwrap();
    store.add_location(card.to_str().unwrap().into()).unwrap();
    store
        .save_position(&book.id, position(&book.tracks[0].id, 50))
        .unwrap();
    fs::rename(f.root.join("one.mp3"), card.join("one.mp3")).unwrap();
    let snapshot = store.rescan().unwrap();
    let current = snapshot.books.iter().find(|b| b.id == book.id).unwrap();
    assert!(!current.available && !current.disconnected, "missing, not disconnected");
    let card_path = Some(card.to_str().unwrap().to_owned());
    assert!(store
        .relink(&book.id, "one.mp3".into(), false, card_path.clone())
        .is_err());
    let snapshot = store
        .relink(&book.id, "one.mp3".into(), true, card_path)
        .unwrap();
    assert_eq!(snapshot.books.len(), 2, "the discovered duplicate had no history");
    let relinked = snapshot.books.iter().find(|b| b.id == book.id).unwrap();
    assert_eq!(relinked.location.as_deref(), card.to_str());
    assert!(relinked.available);
    assert_eq!(relinked.position.as_ref().unwrap().offset_ms, 50);
    assert!(store
        .relink(&book.id, "one.mp3".into(), true, Some("/not/a/location".into()))
        .is_err());
}
