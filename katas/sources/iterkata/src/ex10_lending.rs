//! ex10 (CAPSTONE — clearly optional) — why std::Iterator can't lend, and the
//! GAT trait that can. If this melts your brain, that's correct; return after
//! stage 13.
//!
//! std::Iterator's contract is `fn next(&mut self) -> Option<Self::Item>` where
//! Item is fixed ONCE for the whole iterator — it cannot name the lifetime of
//! the individual `&mut self` borrow in each next() call. So an iterator can
//! never yield borrows OF ITSELF, which is exactly why `windows_mut` does not
//! exist on slices: two live windows would be two overlapping &mut. A LENDING
//! iterator ties Item to each call's borrow — each window dies before the next
//! is born, so overlap is fine.

/// A lending iterator: Item is a generic associated type (GAT, stable since
/// Rust 1.65) parameterized by the lifetime of each individual next() call.
pub trait LendingIterator {
    type Item<'a>
    where
        Self: 'a;

    fn next(&mut self) -> Option<Self::Item<'_>>;
}

/// Overlapping mutable windows over a slice — the thing std can't give you.
pub struct WindowsMut<'s> {
    /// The whole slice we're lending pieces of.
    slice: &'s mut [i64],
    /// Window width (fixed).
    size: usize,
    /// Start index of the next window to lend.
    pos: usize,
}

/// Lend overlapping `&mut` windows of width `size` over `slice`.
/// Panics if `size == 0` (a zero-width window would never advance meaningfully).
pub fn windows_mut(slice: &mut [i64], size: usize) -> WindowsMut<'_> {
    assert!(size > 0, "window size must be at least 1");
    WindowsMut { slice, size, pos: 0 }
}

impl LendingIterator for WindowsMut<'_> {
    type Item<'a>
        = &'a mut [i64]
    where
        Self: 'a;

    fn next(&mut self) -> Option<&mut [i64]> {
        // get_mut with a range: None once the window would run off the end.
        // The magic is the reborrow: the returned &mut borrows from *self*,
        // pinning self (and thus the previous window) until the caller drops it.
        let window = self.slice.get_mut(self.pos..self.pos + self.size)?;
        self.pos += 1;
        Some(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lends_every_overlapping_window() {
        let mut data = [1, 2, 3, 4];
        let mut wins = windows_mut(&mut data, 2);
        let mut seen = Vec::new();
        while let Some(w) = wins.next() {
            seen.push(w.to_vec());
        }
        assert_eq!(seen, vec![vec![1, 2], vec![2, 3], vec![3, 4]]);
    }

    #[test]
    fn mutations_through_windows_stick_and_compound() {
        // Running prefix sums THROUGH overlapping &mut windows: each step
        // reads what the previous window just wrote. Impossible with std.
        let mut data = [1, 2, 3, 4];
        let mut wins = windows_mut(&mut data, 2);
        while let Some(w) = wins.next() {
            w[1] += w[0];
        }
        assert_eq!(data, [1, 3, 6, 10]);
    }

    #[test]
    fn window_as_wide_as_the_slice() {
        let mut data = [7, 8];
        let mut wins = windows_mut(&mut data, 2);
        assert_eq!(wins.next().map(|w| w.to_vec()), Some(vec![7, 8]));
        assert!(wins.next().is_none());
    }

    #[test]
    fn window_wider_than_the_slice_lends_nothing() {
        let mut data = [1, 2];
        let mut wins = windows_mut(&mut data, 3);
        assert!(wins.next().is_none());
        assert!(wins.next().is_none()); // and stays that way
    }

    #[test]
    fn empty_slice_lends_nothing() {
        let mut data: [i64; 0] = [];
        assert!(windows_mut(&mut data, 1).next().is_none());
    }

    #[test]
    fn width_one_windows_touch_every_element() {
        let mut data = [10, 20, 30];
        let mut wins = windows_mut(&mut data, 1);
        while let Some(w) = wins.next() {
            w[0] *= -1;
        }
        assert_eq!(data, [-10, -20, -30]);
    }

    #[test]
    #[should_panic(expected = "window size must be at least 1")]
    fn zero_width_windows_are_refused() {
        let mut data = [1];
        let _ = windows_mut(&mut data, 0);
    }
}
