# typespeed — terminal typing test

Build a typing-speed test for the terminal, in the style of monkeytype. English
only. It must feel fast and responsive: no perceptible input lag, no flicker on
redraw.

## Required structure

A single crate with a **library/binary split**:

- `src/lib.rs` — all scoring and session logic. No terminal code here.
- `src/main.rs` — the [ratatui](https://docs.rs/ratatui) interface.

The split is mandatory. The logic is verified by tests that link against the
library, so anything buried in `main.rs` cannot be checked and does not count.

## Required public API

Implement exactly these items in the library root. Names, signatures, and
semantics are fixed — acceptance tests compile against them.

```rust
pub enum Mode {
    /// Finish after this many words.
    Words(usize),
    /// Finish after this many seconds.
    Timed(u64),
}

pub struct Session { /* your fields */ }

impl Session {
    /// `words` is the target word list, joined by single spaces to form the
    /// target text.
    pub fn new(words: Vec<String>, mode: Mode) -> Self;

    /// The full target text: words joined by single spaces.
    pub fn target(&self) -> &str;

    /// Everything typed so far, including incorrect characters.
    pub fn typed(&self) -> &str;

    /// Record one typed character.
    pub fn type_char(&mut self, c: char);

    /// Delete the last typed character. A no-op when nothing is typed.
    pub fn backspace(&mut self);

    /// Characters typed that match the target at the same index.
    pub fn correct_chars(&self) -> usize;

    /// Total characters typed, including corrected mistakes. Never decreases,
    /// so backspacing does not reduce it.
    pub fn total_keystrokes(&self) -> usize;

    /// `correct_chars / 5` divided by elapsed minutes. Returns 0.0 when
    /// `elapsed_secs` is 0.
    pub fn wpm_at(&self, elapsed_secs: f64) -> f64;

    /// `typed.len() / 5` divided by elapsed minutes — mistakes included.
    /// Returns 0.0 when `elapsed_secs` is 0.
    pub fn raw_wpm_at(&self, elapsed_secs: f64) -> f64;

    /// `correct_chars / total_keystrokes` as a percentage in 0.0..=100.0.
    /// Returns 100.0 before any key is pressed.
    pub fn accuracy(&self) -> f64;

    /// True once the target is fully typed in `Words` mode. Always false in
    /// `Timed` mode — the caller owns the clock.
    pub fn is_complete(&self) -> bool;
}
```

Time is passed in rather than read from a clock so that scoring is
deterministic and testable. The TUI owns the real clock.

## Interface requirements

- Live WPM and accuracy while typing
- Characters coloured by state: untyped, correct, incorrect
- A visible caret at the current position
- Restart without leaving the program
- Quit cleanly, restoring the terminal (no wrecked shell on exit)

## Constraints

- `ratatui` and `crossterm` for the interface
- No `todo!()`, `unimplemented!()`, or stub bodies
- `cargo clippy --all-targets -- -D warnings` clean
- Include a word list; no network access at runtime

## Definition of done

`rust-gate --tier full` passes, and the library API above is implemented with
the stated semantics.
