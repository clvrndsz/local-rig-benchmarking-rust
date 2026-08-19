//! ex02 — let a consumer drive the cursor: `map` + `collect`.

/// Number every line, output 1-based: "1: <line>", "2: <line>", ...
pub fn numbered(s: &str) -> Vec<String> {
    s.lines()
        .enumerate()
        .map(|(i, line)| format!("{}: {line}", i + 1))
        .collect()
}

/// Uppercase every char and collect the result into one String.
pub fn shout(s: &str) -> String {
    s.chars().flat_map(char::to_uppercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_one_based() {
        // enumerate() hands you 0, 1, 2... — the output wants 1, 2, 3...
        assert_eq!(numbered("alpha\nbeta"), vec!["1: alpha", "2: beta"]);
    }

    #[test]
    fn single_line() {
        assert_eq!(numbered("solo"), vec!["1: solo"]);
    }

    #[test]
    fn empty_input_gives_empty_vec() {
        assert_eq!(numbered(""), Vec::<String>::new());
    }

    #[test]
    fn blank_lines_are_still_lines() {
        assert_eq!(numbered("a\n\nc"), vec!["1: a", "2: ", "3: c"]);
    }

    #[test]
    fn shout_uppercases() {
        assert_eq!(shout("hi there"), "HI THERE");
    }

    #[test]
    fn shout_of_empty_is_empty() {
        assert_eq!(shout(""), "");
    }

    #[test]
    fn digits_and_punctuation_pass_through() {
        assert_eq!(shout("abc-123!"), "ABC-123!");
    }

    #[test]
    fn one_char_can_uppercase_to_two() {
        // 'ß' uppercases to "SS" — 5 chars in, 6 chars out.
        assert_eq!(shout("Grüße"), "GRÜSSE");
    }
}
