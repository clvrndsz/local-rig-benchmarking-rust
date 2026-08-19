//! ex08 — a GENERIC adapter + the extension-trait trick. This is exactly how
//! itertools bolts new methods onto every iterator in existence (stage 7 prep).

/// Wraps ANY iterator and yields (item, run_length) for consecutive equal runs:
/// "aaabbc" chars → ('a', 3), ('b', 2), ('c', 1).
pub struct DedupCount<I: Iterator> {
    /// The iterator being wrapped — adapters are structs wrapping structs.
    inner: I,
    /// The first item of the NEXT run, already pulled out of `inner` while we
    /// were measuring the current run (we can't push it back, so we park it here).
    pending: Option<I::Item>,
}

impl<I> Iterator for DedupCount<I>
where
    I: Iterator,
    I::Item: PartialEq,
{
    type Item = (I::Item, usize);

    fn next(&mut self) -> Option<(I::Item, usize)> {
        // Start of a run: either the parked item from last time, or a fresh pull.
        let current = self.pending.take().or_else(|| self.inner.next())?;
        let mut count = 1;
        loop {
            match self.inner.next() {
                Some(item) if item == current => count += 1,
                other => {
                    // `other` is None (inner ran dry) or Some(start of the next run).
                    // Park it either way and close out this run.
                    self.pending = other;
                    return Some((current, count));
                }
            }
        }
    }
}

/// The itertools trick: an extension trait with a blanket impl. After
/// `use ...::IterKataExt;`, `.dedup_count()` exists on EVERY iterator.
pub trait IterKataExt: Iterator {
    fn dedup_count(self) -> DedupCount<Self>
    where
        Self: Sized,
        Self::Item: PartialEq,
    {
        DedupCount {
            inner: self,
            pending: None,
        }
    }
}

/// The blanket impl — "every type I that is an Iterator also gets IterKataExt".
impl<I: Iterator> IterKataExt for I {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_consecutive_runs() {
        let runs: Vec<(char, usize)> = "aaabbc".chars().dedup_count().collect();
        assert_eq!(runs, vec![('a', 3), ('b', 2), ('c', 1)]);
    }

    #[test]
    fn empty_input_yields_nothing() {
        assert_eq!("".chars().dedup_count().next(), None);
    }

    #[test]
    fn no_repeats_means_all_runs_of_one() {
        let runs: Vec<(char, usize)> = "abc".chars().dedup_count().collect();
        assert_eq!(runs, vec![('a', 1), ('b', 1), ('c', 1)]);
    }

    #[test]
    fn one_long_run() {
        let runs: Vec<(char, usize)> = "zzzz".chars().dedup_count().collect();
        assert_eq!(runs, vec![('z', 4)]);
    }

    #[test]
    fn dedup_is_consecutive_only_not_global() {
        // 'a' appears twice but never adjacently twice — two separate runs.
        let runs: Vec<(char, usize)> = "aba".chars().dedup_count().collect();
        assert_eq!(runs, vec![('a', 1), ('b', 1), ('a', 1)]);
    }

    #[test]
    fn generic_means_it_works_on_numbers_too() {
        let runs: Vec<(i32, usize)> = [1, 1, 2, 2, 2, 7].into_iter().dedup_count().collect();
        assert_eq!(runs, vec![(1, 2), (2, 3), (7, 1)]);
    }

    #[test]
    fn it_appears_on_any_iterator_even_mid_chain() {
        // (1..=4) is a Range; /2 maps it to 0,1,1,2 — and .dedup_count() is
        // just THERE on the Map adapter, thanks to the blanket impl.
        let runs: Vec<(i32, usize)> = (1..=4).map(|x| x / 2).dedup_count().collect();
        assert_eq!(runs, vec![(0, 1), (1, 2), (2, 1)]);
    }
}
