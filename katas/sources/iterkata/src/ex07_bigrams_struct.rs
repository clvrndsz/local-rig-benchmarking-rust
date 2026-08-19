//! ex07 — your bigrams one-liner, rebuilt by hand: a borrowing iterator with
//! one char of lookback state.

/// Yields overlapping pairs of adjacent chars: "abc" → ('a','b'), ('b','c').
/// The <'a> says: this struct BORROWS the string it walks.
pub struct Bigrams<'a> {
    /// The cursor over the rest of the string.
    chars: std::str::Chars<'a>,
    /// The one char of lookback: the left half of the next pair.
    prev: Option<char>,
}

/// Start a bigram walk over `s`. (Same skill as `s.chars().zip(s.chars().skip(1))`
/// — but this time YOU are the machinery.)
pub fn bigrams(s: &str) -> Bigrams<'_> {
    let mut chars = s.chars();
    let prev = chars.next();
    Bigrams { chars, prev }
}

impl Iterator for Bigrams<'_> {
    type Item = (char, char);

    fn next(&mut self) -> Option<(char, char)> {
        let left = self.prev?;
        let right = self.chars.next()?;
        self.prev = Some(right);
        Some((left, right))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_pairs_overlap() {
        let pairs: Vec<(char, char)> = bigrams("abc").collect();
        assert_eq!(pairs, vec![('a', 'b'), ('b', 'c')]);
    }

    #[test]
    fn empty_string_has_no_pairs() {
        assert_eq!(bigrams("").next(), None);
    }

    #[test]
    fn single_char_has_no_pairs_either() {
        assert_eq!(bigrams("x").next(), None);
    }

    #[test]
    fn a_double_letter_is_a_valid_pair() {
        let pairs: Vec<(char, char)> = bigrams("aa").collect();
        assert_eq!(pairs, vec![('a', 'a')]);
    }

    #[test]
    fn walks_chars_not_bytes() {
        let pairs: Vec<(char, char)> = bigrams("né🦀").collect();
        assert_eq!(pairs, vec![('n', 'é'), ('é', '🦀')]);
    }

    #[test]
    fn agrees_with_your_old_one_liner() {
        let s = "banana";
        let one_liner: Vec<(char, char)> = s.chars().zip(s.chars().skip(1)).collect();
        let hand_rolled: Vec<(char, char)> = bigrams(s).collect();
        assert_eq!(hand_rolled, one_liner);
    }

    #[test]
    fn the_struct_borrows_so_the_string_must_outlive_it() {
        let owned = String::from("hi");
        let mut it = bigrams(&owned);
        assert_eq!(it.next(), Some(('h', 'i')));
        // (If you tried to drop `owned` while `it` lives, borrowck would stop you —
        // that's what the 'a on the struct means.)
        assert_eq!(it.next(), None);
    }
}
