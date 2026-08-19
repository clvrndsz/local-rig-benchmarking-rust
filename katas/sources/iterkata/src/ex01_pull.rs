//! ex01 — iterators are cursors: you advance them by hand with `.next()`.

/// Return the second line of `s`, if there is one. No loops — only `.next()`.
pub fn second_line(s: &str) -> Option<&str> {
    let mut lines = s.lines();
    lines.next();
    lines.next()
}

/// Return the first two chars of `s` (either may be missing). No loops — only `.next()`.
pub fn first_two_chars(s: &str) -> (Option<char>, Option<char>) {
    let mut chars = s.chars();
    (chars.next(), chars.next())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_of_three_lines() {
        assert_eq!(second_line("alpha\nbeta\ngamma"), Some("beta"));
    }

    #[test]
    fn second_line_may_be_empty_string() {
        // "alpha\n\ngamma" has an empty second line — that is Some(""), not None.
        assert_eq!(second_line("alpha\n\ngamma"), Some(""));
    }

    #[test]
    fn one_line_has_no_second() {
        assert_eq!(second_line("only"), None);
        // A trailing newline does NOT create a second line ("a\n" is one line).
        assert_eq!(second_line("alpha\n"), None);
    }

    #[test]
    fn empty_input_has_no_lines_at_all() {
        assert_eq!(second_line(""), None);
    }

    #[test]
    fn two_chars_from_a_word() {
        assert_eq!(first_two_chars("hi!"), (Some('h'), Some('i')));
    }

    #[test]
    fn one_char_then_the_tank_is_empty() {
        assert_eq!(first_two_chars("x"), (Some('x'), None));
    }

    #[test]
    fn empty_string_is_empty_from_the_start() {
        assert_eq!(first_two_chars(""), (None, None));
    }

    #[test]
    fn chars_means_unicode_chars_not_bytes() {
        // '🦀' is 4 bytes but ONE char — .next() steps a whole char at a time.
        assert_eq!(first_two_chars("🦀y"), (Some('🦀'), Some('y')));
    }
}
