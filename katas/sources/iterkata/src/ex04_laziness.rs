//! ex04 — laziness, proved: nothing runs until pulled, and only as much as needed.

/// Build (but do NOT run) a pipeline: each number times 10, keeping multiples of 3.
pub fn build_pipeline(nums: Vec<i64>) -> impl Iterator<Item = i64> {
    nums.into_iter().map(|x| x * 10).filter(|x| x % 3 == 0)
}

/// Collect the first two elements, counting how many were PULLED through the pipe
/// (bump `*pulled` once per element that flows past, via `.inspect(...)`).
pub fn count_pulls(nums: Vec<i64>, pulled: &mut usize) -> Vec<i64> {
    nums.into_iter()
        .inspect(|_| *pulled += 1)
        .take(2)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_produces_the_right_values_once_pulled() {
        // 1..=6 → *10 → 10,20,30,40,50,60 → keep %3==0 → 30, 60
        let out: Vec<i64> = build_pipeline(vec![1, 2, 3, 4, 5, 6]).collect();
        assert_eq!(out, vec![30, 60]);
    }

    #[test]
    fn pipeline_of_nothing_is_nothing() {
        let mut it = build_pipeline(vec![]);
        assert_eq!(it.next(), None);
    }

    #[test]
    fn building_the_pipeline_is_free_you_can_hold_it_unconsumed() {
        // This compiles and "runs" — but no multiplication has happened yet.
        // The pipeline is just a struct sitting on the stack. Dropping it unpulled is fine.
        let _pipeline = build_pipeline(vec![1, 2, 3]);
        // no .collect(), no for loop — nothing ever executed. That's laziness.
    }

    #[test]
    fn take_short_circuits_only_two_elements_ever_move() {
        let nums = vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100]; // ten elements!
        let mut pulled = 0;
        let out = count_pulls(nums, &mut pulled);
        assert_eq!(out, vec![10, 20]);
        // THE lesson: 10 elements existed, but only 2 were ever pulled through.
        assert_eq!(pulled, 2);
    }

    #[test]
    fn shorter_input_pulls_everything_there_is() {
        let mut pulled = 0;
        let out = count_pulls(vec![7], &mut pulled);
        assert_eq!(out, vec![7]);
        assert_eq!(pulled, 1);
    }

    #[test]
    fn empty_input_pulls_nothing() {
        let mut pulled = 0;
        let out = count_pulls(vec![], &mut pulled);
        assert_eq!(out, Vec::<i64>::new());
        assert_eq!(pulled, 0);
    }
}
