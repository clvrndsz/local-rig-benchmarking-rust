//! ex09 — an iterator replaces recursion: in-order tree traversal with an
//! explicit stack, plus an honest size_hint().

/// A binary tree of i64s.
pub enum Tree {
    Leaf,
    Node(Box<Tree>, i64, Box<Tree>),
}

impl Tree {
    /// Test scaffolding — provided, not part of the kata.
    pub fn leaf() -> Tree {
        Tree::Leaf
    }

    /// Test scaffolding — provided, not part of the kata.
    pub fn node(left: Tree, value: i64, right: Tree) -> Tree {
        Tree::Node(Box::new(left), value, Box::new(right))
    }

    /// Start an in-order (left, self, right) walk of the tree.
    pub fn in_order(&self) -> InOrder<'_> {
        let mut it = InOrder { stack: Vec::new() };
        it.push_left_spine(self);
        it
    }
}

/// In-order traversal, no recursion: the call stack becomes THIS stack.
pub struct InOrder<'a> {
    /// Nodes whose value (and right subtree) are still owed to the caller.
    /// Invariant: only `Tree::Node`s are ever pushed, never `Leaf`s.
    stack: Vec<&'a Tree>,
}

impl<'a> InOrder<'a> {
    /// Walk from `tree` down the left edge, pushing every Node passed on the way.
    fn push_left_spine(&mut self, mut tree: &'a Tree) {
        while let Tree::Node(left, _, _) = tree {
            self.stack.push(tree);
            tree = left;
        }
    }
}

impl Iterator for InOrder<'_> {
    type Item = i64;

    fn next(&mut self) -> Option<i64> {
        let node = self.stack.pop()?;
        let Tree::Node(_, value, right) = node else {
            unreachable!("only Nodes are pushed on the stack");
        };
        self.push_left_spine(right);
        Some(*value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        // Every stacked node will yield at least itself → a true lower bound.
        // Their right subtrees are unexplored → we cannot promise an upper bound.
        (self.stack.len(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Tree::Leaf;

    /// node(left, v, right) with less noise.
    fn n(left: Tree, v: i64, right: Tree) -> Tree {
        Tree::node(left, v, right)
    }

    #[test]
    fn in_order_visits_left_self_right() {
        //        4
        //       / \
        //      2   6
        //     / \ / \
        //    1  3 5  7
        let tree = n(n(n(Leaf, 1, Leaf), 2, n(Leaf, 3, Leaf)), 4, n(n(Leaf, 5, Leaf), 6, n(Leaf, 7, Leaf)));
        let visited: Vec<i64> = tree.in_order().collect();
        assert_eq!(visited, vec![1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn a_lone_leaf_yields_nothing() {
        assert_eq!(Tree::leaf().in_order().next(), None);
    }

    #[test]
    fn a_single_node() {
        let tree = n(Leaf, 42, Leaf);
        assert_eq!(tree.in_order().collect::<Vec<_>>(), vec![42]);
    }

    #[test]
    fn left_skewed_tree_would_blow_a_naive_recursion_shape() {
        // 3 → 2 → 1 hanging off the left. In-order still sorts it.
        let tree = n(n(n(Leaf, 1, Leaf), 2, Leaf), 3, Leaf);
        assert_eq!(tree.in_order().collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn right_skewed_tree_too() {
        let tree = n(Leaf, 1, n(Leaf, 2, n(Leaf, 3, Leaf)));
        assert_eq!(tree.in_order().collect::<Vec<_>>(), vec![1, 2, 3]);
    }

    #[test]
    fn size_hint_is_honest_never_a_lie() {
        let tree = n(n(Leaf, 1, Leaf), 2, n(Leaf, 3, n(Leaf, 4, Leaf)));
        let mut it = tree.in_order();
        loop {
            let (lower, upper) = it.size_hint();
            let remaining = it.remaining_for_test();
            assert!(lower <= remaining, "lower bound {lower} overpromised: {remaining} left");
            assert_eq!(upper, None, "we cannot know an upper bound cheaply");
            if it.next().is_none() {
                break;
            }
        }
    }

    #[test]
    fn size_hint_lower_bound_reflects_the_left_spine() {
        // Left-skewed: the whole tree is on the stack up front → lower == 3.
        let tree = n(n(n(Leaf, 1, Leaf), 2, Leaf), 3, Leaf);
        assert_eq!(tree.in_order().size_hint(), (3, None));
        // Exhausted iterator: (0, None).
        let mut it = tree.in_order();
        while it.next().is_some() {}
        assert_eq!(it.size_hint(), (0, None));
    }

    impl InOrder<'_> {
        /// Count remaining items without consuming self (test helper, provided).
        fn remaining_for_test(&self) -> usize {
            // Each stacked node still owes: itself + its entire right subtree.
            fn size(t: &Tree) -> usize {
                match t {
                    Tree::Leaf => 0,
                    Tree::Node(l, _, r) => 1 + size(l) + size(r),
                }
            }
            self.stack
                .iter()
                .map(|node| match node {
                    Tree::Node(_, _, right) => 1 + size(right),
                    Tree::Leaf => 0,
                })
                .sum()
        }
    }
}
