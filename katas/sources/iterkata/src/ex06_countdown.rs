//! ex06 — your FIRST own iterator: the struct is the state, next() mutates it.

/// Counts n, n-1, ..., 2, 1 — and stops BEFORE 0.
pub struct Countdown {
    /// The next value to hand out (0 means "empty tank").
    current: u32,
}

/// Start a countdown from `n` (inclusive) down to 1 (inclusive).
pub fn countdown(n: u32) -> Countdown {
    Countdown { current: n }
}

impl Iterator for Countdown {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        if self.current == 0 {
            None
        } else {
            let out = self.current;
            self.current -= 1;
            Some(out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_to_one_not_zero() {
        let all: Vec<u32> = countdown(5).collect();
        assert_eq!(all, vec![5, 4, 3, 2, 1]);
    }

    #[test]
    fn countdown_from_one_yields_just_one() {
        let all: Vec<u32> = countdown(1).collect();
        assert_eq!(all, vec![1]);
    }

    #[test]
    fn countdown_from_zero_is_born_empty() {
        let mut it = countdown(0);
        assert_eq!(it.next(), None);
    }

    #[test]
    fn every_iterator_method_works_on_yours_for_free() {
        // You wrote ONE method (next). sum, count, max... all arrive for free.
        assert_eq!(countdown(4).sum::<u32>(), 10);
        assert_eq!(countdown(100).count(), 100);
        assert_eq!(countdown(7).max(), Some(7));
    }

    #[test]
    fn stays_none_after_exhaustion() {
        let mut it = countdown(2);
        assert_eq!(it.next(), Some(2));
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.next(), None);
        assert_eq!(it.next(), None); // still None — don't resurrect
        assert_eq!(it.next(), None); // and still None
    }

    #[test]
    fn a_for_loop_is_just_repeated_next_calls() {
        let mut seen = Vec::new();
        for n in countdown(3) {
            seen.push(n);
        }
        assert_eq!(seen, vec![3, 2, 1]);
    }
}
