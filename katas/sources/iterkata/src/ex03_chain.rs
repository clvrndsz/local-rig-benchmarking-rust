//! ex03 — adapter vocabulary: filter, sum, max_by_key. And the first `&&item`.

/// Sum of the even numbers in the slice.
pub fn sum_of_evens(nums: &[i64]) -> i64 {
    nums.iter().filter(|&&n| n % 2 == 0).sum()
}

/// The longest word (whitespace-separated). Ties go to the LAST longest.
pub fn longest_word(s: &str) -> Option<&str> {
    s.split_whitespace().max_by_key(|w| w.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_only_the_evens() {
        assert_eq!(sum_of_evens(&[1, 2, 3, 4]), 6);
    }

    #[test]
    fn empty_slice_sums_to_zero() {
        assert_eq!(sum_of_evens(&[]), 0);
    }

    #[test]
    fn negative_evens_count_too() {
        assert_eq!(sum_of_evens(&[-2, -4, 3]), -6);
    }

    #[test]
    fn all_odd_is_zero() {
        assert_eq!(sum_of_evens(&[1, 3, 5]), 0);
    }

    #[test]
    fn picks_the_longest_word() {
        assert_eq!(longest_word("a bb ccc"), Some("ccc"));
    }

    #[test]
    fn ties_go_to_the_last_max() {
        // "quick" and "brown" are both 5 long — max_by_key keeps the LAST winner.
        assert_eq!(longest_word("the quick brown ox"), Some("brown"));
    }

    #[test]
    fn no_words_means_none() {
        assert_eq!(longest_word(""), None);
        assert_eq!(longest_word("   \t \n "), None);
    }

    #[test]
    fn result_borrows_from_the_input() {
        // The Option<&str> points INTO the input — no allocation happened.
        let text = String::from("borrow checker");
        assert_eq!(longest_word(&text), Some("checker"));
    }
}
