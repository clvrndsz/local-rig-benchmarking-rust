//! Hidden acceptance tests for the typespeed capstone.
//!
//! Copied into `tests/` only after the model has finished, so the spec is
//! visible but the tests are not. Model-authored tests are a weak oracle — a
//! model can write an implementation and tests that agree with each other and
//! both misread the requirement.

use typespeed::{Mode, Session};

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

#[test]
fn target_joins_words_with_single_spaces() {
    let s = Session::new(words("the quick brown"), Mode::Words(3));
    assert_eq!(s.target(), "the quick brown");
}

#[test]
fn typed_records_every_character_including_wrong_ones() {
    let mut s = Session::new(words("abc"), Mode::Words(1));
    s.type_char('a');
    s.type_char('x');
    assert_eq!(s.typed(), "ax");
    assert_eq!(s.correct_chars(), 1);
}

#[test]
fn backspace_removes_from_typed_but_not_from_keystrokes() {
    let mut s = Session::new(words("abc"), Mode::Words(1));
    s.type_char('a');
    s.type_char('x');
    s.backspace();
    assert_eq!(s.typed(), "a");
    // Keystroke count is the accuracy denominator; correcting a mistake must
    // not erase the fact that it was made.
    assert_eq!(s.total_keystrokes(), 2);
}

#[test]
fn backspace_on_empty_is_a_noop() {
    let mut s = Session::new(words("abc"), Mode::Words(1));
    s.backspace();
    assert_eq!(s.typed(), "");
}

#[test]
fn wpm_uses_five_characters_per_word() {
    let mut s = Session::new(words("aaaaaaaaaa"), Mode::Words(1));
    for _ in 0..10 {
        s.type_char('a');
    }
    // 10 correct chars / 5 = 2 words; in 30s = 0.5 min -> 4 wpm
    assert!((s.wpm_at(30.0) - 4.0).abs() < 1e-6, "got {}", s.wpm_at(30.0));
}

#[test]
fn wpm_counts_only_correct_characters_raw_counts_all() {
    let mut s = Session::new(words("aaaaaaaaaa"), Mode::Words(1));
    for _ in 0..5 {
        s.type_char('a');
    }
    for _ in 0..5 {
        s.type_char('z');
    }
    // 5 correct -> 1 word -> 2 wpm at 30s; 10 typed -> 2 words -> 4 raw wpm
    assert!((s.wpm_at(30.0) - 2.0).abs() < 1e-6, "wpm {}", s.wpm_at(30.0));
    assert!(
        (s.raw_wpm_at(30.0) - 4.0).abs() < 1e-6,
        "raw {}",
        s.raw_wpm_at(30.0)
    );
}

#[test]
fn zero_elapsed_does_not_divide_by_zero() {
    let mut s = Session::new(words("abc"), Mode::Words(1));
    s.type_char('a');
    assert_eq!(s.wpm_at(0.0), 0.0);
    assert_eq!(s.raw_wpm_at(0.0), 0.0);
}

#[test]
fn accuracy_starts_at_one_hundred_and_tracks_mistakes() {
    let mut s = Session::new(words("abcd"), Mode::Words(1));
    assert!((s.accuracy() - 100.0).abs() < 1e-6);

    s.type_char('a');
    s.type_char('b');
    s.type_char('x');
    s.type_char('d');
    // 3 of 4 keystrokes landed on the right character
    assert!((s.accuracy() - 75.0).abs() < 1e-6, "got {}", s.accuracy());
}

#[test]
fn words_mode_completes_when_target_fully_typed() {
    let mut s = Session::new(words("ab cd"), Mode::Words(2));
    assert!(!s.is_complete());
    for c in "ab cd".chars() {
        s.type_char(c);
    }
    assert!(s.is_complete());
}

#[test]
fn timed_mode_never_self_completes() {
    let mut s = Session::new(words("ab"), Mode::Timed(15));
    for c in "ab".chars() {
        s.type_char(c);
    }
    // The caller owns the clock in Timed mode.
    assert!(!s.is_complete());
}
