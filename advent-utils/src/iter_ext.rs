use std::{collections::HashMap, hash::Hash};

/// Extra iterator methods. Implemented for every [`Iterator`]: bring it into
/// scope with `use advent_utils::iter_ext::IterExt;`.
pub trait IterExt: Iterator {
    /// How many times each distinct item occurs.
    ///
    /// ```
    /// use advent_utils::iter_ext::IterExt;
    ///
    /// let counts = "hello".chars().counts();
    /// assert_eq!(counts[&'l'], 2);
    /// assert_eq!(counts[&'h'], 1);
    /// assert_eq!(counts.get(&'z'), None);
    /// ```
    fn counts(self) -> HashMap<Self::Item, usize>
    where
        Self: Sized,
        Self::Item: Eq + Hash,
    {
        let mut counts = HashMap::new();
        for item in self {
            *counts.entry(item).or_default() += 1;
        }
        counts
    }
}

impl<I: Iterator> IterExt for I {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty() {
        assert!(std::iter::empty::<u8>().counts().is_empty());
    }

    #[test]
    fn day1_ids() {
        // advent2026 day 1: how often each id appears.
        let ids = [57usize, 57, 55, 57, 76, 78, 57];
        let counts = ids.iter().copied().counts();

        assert_eq!(counts.len(), 4);
        assert_eq!(counts[&57], 4);
        assert_eq!(counts[&55], 1);
        assert_eq!(counts.values().sum::<usize>(), ids.len());

        // Most frequent first, as day 1 sorts them.
        let mut by_count: Vec<_> = counts.into_iter().collect();
        by_count.sort_by_key(|&(id, count)| (std::cmp::Reverse(count), id));
        assert_eq!(by_count[0], (57, 4));
    }

    #[test]
    fn counts_references() {
        let words = ["a", "b", "a"];
        let counts = words.iter().counts();
        assert_eq!(counts[&"a"], 2);
    }
}
