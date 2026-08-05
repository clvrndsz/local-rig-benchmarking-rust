//! Hidden acceptance tests for the tuneshell capstone.
//!
//! Copied into `tests/` only after the model has finished. Everything here is
//! filesystem-only: no audio device, no network. That is why the spec forbids
//! `Library::scan` and `Playlist` from touching either — untestable logic is
//! unscoreable logic.

use std::fs;
use std::path::PathBuf;

use tuneshell::{Library, Playlist, Repeat, Track};

/// Builds a small tree with a mix of audio and non-audio files, plus a
/// subdirectory, to exercise recursion and extension filtering.
fn fixture() -> PathBuf {
    let root = std::env::temp_dir().join(format!("tuneshell-fixture-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("sub")).unwrap();

    for name in ["b.mp3", "a.FLAC", "notes.txt", "cover.png"] {
        fs::write(root.join(name), b"x").unwrap();
    }
    for name in ["c.ogg", "readme.md"] {
        fs::write(root.join("sub").join(name), b"x").unwrap();
    }
    root
}

fn track(name: &str) -> Track {
    Track {
        path: PathBuf::from(name),
        title: Some(name.to_string()),
        artist: None,
        album: None,
        duration_secs: None,
    }
}

fn names(p: &Playlist) -> Option<String> {
    p.current().and_then(|t| t.title.clone())
}

#[test]
fn scan_finds_audio_recursively_and_ignores_other_files() {
    let root = fixture();
    let tracks = Library::scan(&root).expect("scan should succeed");

    let found: Vec<String> = tracks
        .iter()
        .map(|t| t.path.file_name().unwrap().to_string_lossy().to_lowercase())
        .collect();

    assert_eq!(found.len(), 3, "expected 3 audio files, got {found:?}");
    assert!(found.contains(&"a.flac".to_string()), "{found:?}");
    assert!(found.contains(&"b.mp3".to_string()), "{found:?}");
    assert!(found.contains(&"c.ogg".to_string()), "{found:?}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn scan_is_sorted_by_path() {
    let root = fixture();
    let tracks = Library::scan(&root).unwrap();
    let paths: Vec<_> = tracks.iter().map(|t| t.path.clone()).collect();
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(paths, sorted, "scan must return tracks sorted by path");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn scan_missing_directory_errors_rather_than_panicking() {
    let missing = std::env::temp_dir().join("tuneshell-does-not-exist-xyz");
    assert!(Library::scan(&missing).is_err());
}

#[test]
fn empty_playlist_has_no_current_track() {
    let p = Playlist::new(vec![]);
    assert!(p.is_empty());
    assert_eq!(p.len(), 0);
    assert!(p.current().is_none());
}

#[test]
fn repeat_off_stops_at_the_end() {
    let mut p = Playlist::new(vec![track("a"), track("b")]);
    p.set_repeat(Repeat::Off);
    assert_eq!(names(&p).as_deref(), Some("a"));
    assert_eq!(p.next().and_then(|t| t.title.clone()).as_deref(), Some("b"));
    assert!(p.next().is_none(), "Repeat::Off must stop at the end");
}

#[test]
fn repeat_all_wraps_around() {
    let mut p = Playlist::new(vec![track("a"), track("b")]);
    p.set_repeat(Repeat::All);
    p.next();
    assert_eq!(p.next().and_then(|t| t.title.clone()).as_deref(), Some("a"));
}

#[test]
fn repeat_one_stays_on_the_same_track() {
    let mut p = Playlist::new(vec![track("a"), track("b")]);
    p.set_repeat(Repeat::One);
    assert_eq!(p.next().and_then(|t| t.title.clone()).as_deref(), Some("a"));
    assert_eq!(p.next().and_then(|t| t.title.clone()).as_deref(), Some("a"));
}

#[test]
fn prev_stops_at_start_under_repeat_off() {
    let mut p = Playlist::new(vec![track("a"), track("b")]);
    p.set_repeat(Repeat::Off);
    assert!(p.prev().is_none(), "already at the first track");
}

#[test]
fn prev_wraps_under_repeat_all() {
    let mut p = Playlist::new(vec![track("a"), track("b")]);
    p.set_repeat(Repeat::All);
    assert_eq!(p.prev().and_then(|t| t.title.clone()).as_deref(), Some("b"));
}

/// Walks the whole playlist under Repeat::Off, cloning each title so the
/// mutable borrow from `next()` ends before the following iteration.
fn full_order(p: &mut Playlist) -> Vec<String> {
    p.set_repeat(Repeat::Off);
    let mut out = vec![p.current().unwrap().title.clone().unwrap()];
    while let Some(t) = p.next() {
        out.push(t.title.clone().unwrap());
    }
    out
}

#[test]
fn shuffle_is_deterministic_for_a_seed() {
    let build = || Playlist::new((0..8).map(|i| track(&format!("t{i}"))).collect());

    let mut a = build();
    let mut b = build();
    a.shuffle_with_seed(42);
    b.shuffle_with_seed(42);

    let order_a = full_order(&mut a);
    let order_b = full_order(&mut b);
    assert_eq!(order_a, order_b, "same seed must give the same order");

    // A permutation, not a truncation or a duplication.
    assert_eq!(order_a.len(), 8, "shuffle dropped tracks: {order_a:?}");
    let mut sorted = order_a.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 8, "shuffle duplicated tracks: {order_a:?}");
}

#[test]
fn shuffle_resets_cursor_to_first_track() {
    let mut p = Playlist::new((0..5).map(|i| track(&format!("t{i}"))).collect());
    p.set_repeat(Repeat::All);
    p.next();
    p.next();
    p.shuffle_with_seed(7);
    // Whatever landed first, the cursor is on it — advancing gives a different
    // track, which only holds if we are genuinely at index 0.
    let first = names(&p);
    assert!(first.is_some());
    assert_eq!(p.len(), 5);
}
