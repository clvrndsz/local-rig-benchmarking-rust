# tuneshell — terminal music player

Build a terminal music player in the style of termusic: browse and play a local
library, pull audio from YouTube, and show what is playing. There is room to be
creative in the interface — album art and a visualiser are wanted, not
prescribed.

## Required structure

A single crate with a **library/binary split**:

- `src/lib.rs` — library scanning, playlist logic, track metadata. No terminal
  and no audio-device code here.
- `src/main.rs` — the [ratatui](https://docs.rs/ratatui) interface.
- Playback, YouTube, art, and visualiser live in their own modules.

The split is mandatory. Logic is verified by tests linking against the library,
so anything buried in `main.rs` cannot be checked and does not count.

## Required public API

Implement exactly these items in the library root. Names, signatures, and
semantics are fixed — acceptance tests compile against them.

```rust
pub struct Track {
    pub path: std::path::PathBuf,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration_secs: Option<u64>,
}

pub struct Library;

impl Library {
    /// Walk `root` recursively and return every audio file found, sorted by
    /// path. Recognised extensions, case-insensitive: mp3, flac, ogg, wav,
    /// m4a, opus. Non-audio files are ignored. A missing directory is an
    /// error, not a panic.
    pub fn scan(root: &std::path::Path) -> std::io::Result<Vec<Track>>;
}

pub enum Repeat { Off, One, All }

pub struct Playlist { /* your fields */ }

impl Playlist {
    pub fn new(tracks: Vec<Track>) -> Self;

    pub fn len(&self) -> usize;
    pub fn is_empty(&self) -> bool;

    /// The track at the cursor, or None when the playlist is empty.
    pub fn current(&self) -> Option<&Track>;

    /// Advance and return the new current track.
    /// Repeat::Off  — stops at the end, returning None.
    /// Repeat::One  — stays on the same track.
    /// Repeat::All  — wraps to the start.
    pub fn next(&mut self) -> Option<&Track>;

    /// Step back and return the new current track. Stops at the start under
    /// Repeat::Off, wraps under Repeat::All, stays put under Repeat::One.
    pub fn prev(&mut self) -> Option<&Track>;

    pub fn set_repeat(&mut self, mode: Repeat);

    /// Deterministically shuffle for a given seed: the same seed and the same
    /// input order must always produce the same output order. The cursor
    /// returns to the first track.
    pub fn shuffle_with_seed(&mut self, seed: u64);
}
```

## Interface requirements

- Browse the local library and queue tracks
- Transport controls: play, pause, next, previous, seek
- Search or filter the library
- Now-playing view with progress
- Album art rendered in the terminal
- An audio visualiser
- Quit cleanly, restoring the terminal

## YouTube

Pull audio by URL or search term, via `yt-dlp` as a subprocess. Downloads go to
a cache directory and then join the library. Handle a missing `yt-dlp` binary
with a clear message rather than a panic.

## Constraints

- `ratatui` and `crossterm` for the interface
- Any audio backend (`rodio` and `symphonia` are both reasonable)
- No `todo!()`, `unimplemented!()`, or stub bodies
- `cargo clippy --all-targets -- -D warnings` clean
- `Library::scan` and `Playlist` must not touch the network or an audio device,
  so they stay testable

## Definition of done

`rust-gate --tier full` passes, and the library API above is implemented with
the stated semantics.
