//! ex05 — the collect-Result flip: a stream of Result<T, E> collects into
//! Result<Vec<T>, E>, first error wins, and the stream short-circuits.

/// Parse every line as an i64. All good → Ok(all values). Any bad line →
/// Err(the FIRST parse error), and no line after it is even looked at.
pub fn parse_all(lines: &str) -> Result<Vec<i64>, std::num::ParseIntError> {
    lines.lines().map(|line| line.parse::<i64>()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_good_lines_collect_into_ok_vec() {
        assert_eq!(parse_all("1\n2\n3"), Ok(vec![1, 2, 3]));
    }

    #[test]
    fn empty_input_is_ok_and_empty() {
        assert_eq!(parse_all(""), Ok(vec![]));
    }

    #[test]
    fn negatives_parse_fine() {
        assert_eq!(parse_all("-5\n0\n17"), Ok(vec![-5, 0, 17]));
    }

    #[test]
    fn one_poisoned_line_fails_the_whole_batch() {
        assert!(parse_all("1\noops\n3").is_err());
    }

    #[test]
    fn the_first_error_wins() {
        // Two bad lines with DIFFERENT error kinds: the empty line (kind: Empty)
        // comes before "bad" (kind: InvalidDigit). We must get the empty-line error —
        // proof the stream stopped at the first failure.
        let err = parse_all("1\n\n2\nbad").unwrap_err();
        assert_eq!(err, "".parse::<i64>().unwrap_err());
        assert_ne!(err, "bad".parse::<i64>().unwrap_err());
    }

    #[test]
    fn parse_is_strict_about_whitespace() {
        // str::parse does not trim for you — " 4" is an error.
        assert!(parse_all("1\n 4").is_err());
    }
}
