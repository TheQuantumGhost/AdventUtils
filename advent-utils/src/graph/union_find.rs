use std::ops::{Add, Sub};

use thiserror::Error;

use crate::math::Zero;

/// Groups the items `0..len` into disjoint sets that can be merged, and tells
/// which set an item is in.
///
/// Uses path halving, a form of path compression, and union by size, so every
/// operation takes amortised near-constant time.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnionFind {
    parent: Box<[usize]>,
    /// The number of items in each set; only meaningful for roots.
    size: Box<[usize]>,
    sets: usize,
}

impl UnionFind {
    /// `len` items, each in its own set.
    pub fn new(len: usize) -> Self {
        Self {
            parent: (0..len).collect(),
            size: vec![1; len].into_boxed_slice(),
            sets: len,
        }
    }

    /// The root of `x`'s set: two items are in the same set exactly when they
    /// have the same root.
    ///
    /// # Panics
    ///
    /// If `x` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn find(&mut self, mut x: usize) -> usize {
        // Path halving: point each node on the way up at its grandparent. Each
        // call only shortens the path, unlike full compression, but it
        // allocates nothing and has the same amortised cost.
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    /// Merges the sets of `a` and `b`. Returns `false` if they were already the
    /// same set.
    ///
    /// # Panics
    ///
    /// If `a` or `b` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn union(&mut self, a: usize, b: usize) -> bool {
        let (mut ra, mut rb) = (self.find(a), self.find(b));

        if ra == rb {
            return false;
        }

        if self.size[ra] < self.size[rb] {
            std::mem::swap(&mut ra, &mut rb);
        }

        self.parent[rb] = ra;
        self.size[ra] += self.size[rb];
        self.sets -= 1;

        true
    }

    /// Whether `a` and `b` are in the same set.
    ///
    /// # Panics
    ///
    /// If `a` or `b` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn same(&mut self, a: usize, b: usize) -> bool {
        self.find(a) == self.find(b)
    }

    /// The number of items in `x`'s set, `x` included.
    ///
    /// # Panics
    ///
    /// If `x` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn set_size(&mut self, x: usize) -> usize {
        let root = self.find(x);
        self.size[root]
    }

    /// The number of sets.
    pub const fn set_count(&self) -> usize {
        self.sets
    }
}

/// A constraint given to [`WeightedUnionFind::union`] contradicts the earlier ones.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("inconsistent constraint: the nodes are {actual:?} apart, but should be {expected:?}")]
pub struct Inconsistent<D> {
    /// The difference the constraint asked for.
    pub expected: D,
    /// The difference the earlier constraints imply.
    pub actual: D,
}

/// A [`UnionFind`] that also knows how far apart the items in a set are.
///
/// It records constraints `pos(a) - pos(b) = d`, where `d` is any `D` with
/// addition, subtraction and a zero: an integer, or a
/// [`Vector`](crate::math::Vector) for positions. Items in the same set then
/// have a known difference, given by [`diff`](Self::diff).
///
/// To get absolute positions, reserve an item as the origin, constrain items
/// against it, and ask for `diff(item, origin)`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WeightedUnionFind<D: Zero + Add<Output = D> + Sub<Output = D> + Clone + PartialEq> {
    parent: Box<[usize]>,
    /// `offsets[i] = pos(i) - pos(parent[i])`, so zero for roots.
    offsets: Box<[D]>,
    /// The number of items in each set; only meaningful for roots.
    size: Box<[usize]>,
    sets: usize,
}

impl<D: Zero + Add<Output = D> + Sub<Output = D> + Clone + PartialEq> WeightedUnionFind<D> {
    /// `len` items, each in its own set.
    pub fn new(len: usize) -> Self {
        Self {
            parent: (0..len).collect(),
            offsets: vec![D::zero(); len].into_boxed_slice(),
            size: vec![1; len].into_boxed_slice(),
            sets: len,
        }
    }

    /// The root of `x`'s set, and `pos(x) - pos(root)`.
    ///
    /// # Panics
    ///
    /// If `x` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn find(&mut self, x: usize) -> (usize, D) {
        let mut path = Vec::new();
        let mut root = x;

        while self.parent[root] != root {
            path.push(root);
            root = self.parent[root];
        }

        // Walk back from the node closest to the root, turning each offset into
        // an offset from the root and attaching the node to the root directly.
        let mut acc = D::zero();
        for x in path.into_iter().rev() {
            acc = acc + self.offsets[x].clone();
            self.offsets[x] = acc.clone();
            self.parent[x] = root;
        }

        let offset = if x == root {
            D::zero()
        } else {
            self.offsets[x].clone()
        };

        (root, offset)
    }

    /// Records the constraint `pos(a) - pos(b) = d`, merging the sets of `a` and
    /// `b`.
    ///
    /// Returns `Ok(true)` if two sets were merged, and `Ok(false)` if `a` and `b`
    /// were already in the same set and the constraint agrees with what is known.
    ///
    /// # Errors
    ///
    /// Returns [`Inconsistent`] if `a` and `b` were already in the same set at a
    /// different distance. Nothing changes in that case.
    ///
    /// # Panics
    ///
    /// If `a` or `b` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn union(&mut self, a: usize, b: usize, d: D) -> Result<bool, Inconsistent<D>> {
        let (ra, oa) = self.find(a);
        let (rb, ob) = self.find(b);

        if ra == rb {
            let actual = oa - ob;
            return if actual == d {
                Ok(false)
            } else {
                Err(Inconsistent {
                    expected: d,
                    actual,
                })
            };
        }

        // pos(ra) - pos(rb) = (pos(a) - oa) - (pos(b) - ob) = d - oa + ob
        let root_delta = d - oa + ob;

        // Union by size: attach the smaller tree under the larger one.
        if self.size[ra] < self.size[rb] {
            self.parent[ra] = rb;
            self.offsets[ra] = root_delta;
            self.size[rb] += self.size[ra];
        } else {
            self.parent[rb] = ra;
            self.offsets[rb] = D::zero() - root_delta;
            self.size[ra] += self.size[rb];
        }
        self.sets -= 1;

        Ok(true)
    }

    /// `pos(a) - pos(b)`, or `None` if `a` and `b` aren't in the same set.
    ///
    /// # Panics
    ///
    /// If `a` or `b` is not below the `len` given to [`new`](Self::new).
    pub fn diff(&mut self, a: usize, b: usize) -> Option<D> {
        let (ra, oa) = self.find(a);
        let (rb, ob) = self.find(b);
        (ra == rb).then(|| oa - ob)
    }

    /// Whether `a` and `b` are in the same set.
    ///
    /// # Panics
    ///
    /// If `a` or `b` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn same(&mut self, a: usize, b: usize) -> bool {
        self.find(a).0 == self.find(b).0
    }

    /// The number of items in `x`'s set, `x` included.
    ///
    /// # Panics
    ///
    /// If `x` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn set_size(&mut self, x: usize) -> usize {
        let (root, _) = self.find(x);
        self.size[root]
    }

    /// The number of sets.
    pub const fn set_count(&self) -> usize {
        self.sets
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Vec2, Vector};

    #[test]
    fn starts_as_singletons() {
        let mut uf = UnionFind::new(4);
        assert_eq!(uf.set_count(), 4);
        assert!(!uf.same(0, 1));
        assert_eq!(uf.set_size(2), 1);
    }

    #[test]
    fn union_merges_and_counts() {
        let mut uf = UnionFind::new(5);
        assert!(uf.union(0, 1));
        assert!(uf.union(2, 3));
        assert!(uf.union(1, 3));
        // Already together.
        assert!(!uf.union(0, 2));

        assert!(uf.same(0, 3));
        assert!(!uf.same(0, 4));
        assert_eq!(uf.set_size(2), 4);
        assert_eq!(uf.set_size(4), 1);
        assert_eq!(uf.set_count(), 2);
    }

    #[test]
    fn find_halves_paths() {
        let mut uf = UnionFind::new(4);
        // Build the chain 3 -> 2 -> 1 -> 0 by hand.
        uf.parent = Box::new([0, 0, 1, 2]);

        // 3 is pointed at its grandparent 1, then 1 at 0: 3 -> 1 -> 0.
        assert_eq!(uf.find(3), 0);
        assert_eq!(&*uf.parent, &[0, 0, 1, 1]);
        // The next call shortens it again: 3 -> 0.
        assert_eq!(uf.find(3), 0);
        assert_eq!(&*uf.parent, &[0, 0, 1, 0]);
    }

    #[test]
    fn long_chain() {
        let n = 10_000;
        let mut uf = UnionFind::new(n);
        for i in 0..n - 1 {
            assert!(uf.union(i, i + 1));
        }

        assert!(uf.same(0, n - 1));
        assert_eq!(uf.set_size(0), n);
        assert_eq!(uf.set_count(), 1);
        let root = uf.find(0);
        assert_eq!(uf.find(0), root);
        assert!((0..n).all(|i| uf.find(i) == root));
    }

    #[test]
    fn union_attaches_the_smaller_set() {
        let mut uf = UnionFind::new(4);
        uf.union(1, 2);
        uf.union(1, 3);
        let big_root = uf.find(1);

        // {0} is smaller, so it goes under the root of {1, 2, 3}.
        uf.union(0, 1);
        assert_eq!(uf.find(0), big_root);
    }

    fn v(x: isize, y: isize) -> Vec2<isize> {
        Vector([x, y])
    }

    #[test]
    fn weighted_singletons() {
        let mut uf = WeightedUnionFind::<isize>::new(3);
        assert_eq!(uf.find(2), (2, 0));
        assert_eq!(uf.diff(1, 1), Some(0));
        assert_eq!(uf.diff(0, 1), None);
    }

    #[test]
    fn chain_gives_positions_from_the_origin() {
        // 0 is the origin. 1 is at (10, 20); 2 is (1, -1) from 1; 3 is (-5, 3) from 2.
        let mut uf = WeightedUnionFind::new(4);
        uf.union(3, 2, v(-5, 3)).unwrap();
        uf.union(2, 1, v(1, -1)).unwrap();
        uf.union(1, 0, v(10, 20)).unwrap();

        assert_eq!(uf.diff(1, 0), Some(v(10, 20)));
        assert_eq!(uf.diff(2, 0), Some(v(11, 19)));
        assert_eq!(uf.diff(3, 0), Some(v(6, 22)));
        // Again, now that the paths are compressed.
        assert_eq!(uf.diff(3, 0), Some(v(6, 22)));
    }

    #[test]
    fn diff_is_antisymmetric() {
        let mut uf = WeightedUnionFind::new(3);
        uf.union(2, 1, v(3, 4)).unwrap();
        assert_eq!(uf.diff(2, 1), Some(v(3, 4)));
        assert_eq!(uf.diff(1, 2), Some(v(-3, -4)));
    }

    #[test]
    fn relative_positions_without_origin() {
        let mut uf = WeightedUnionFind::new(4);
        uf.union(2, 1, v(3, 4)).unwrap();
        uf.union(3, 2, v(-1, 1)).unwrap();

        assert_eq!(uf.diff(3, 1), Some(v(2, 5)));
        assert_eq!(uf.diff(3, 0), None);
    }

    #[test]
    fn duplicate_definition_merges() {
        // 3 is (1, 1) from 1 and (1, 1) from 2, so 1 and 2 coincide.
        let mut uf = WeightedUnionFind::new(4);
        uf.union(3, 1, v(1, 1)).unwrap();
        uf.union(3, 2, v(1, 1)).unwrap();
        assert_eq!(uf.diff(1, 2), Some(v(0, 0)));
    }

    #[test]
    fn consistent_repeat_is_accepted() {
        let mut uf = WeightedUnionFind::new(3);
        assert_eq!(uf.union(1, 2, v(4, 4)), Ok(true));
        assert_eq!(uf.union(1, 2, v(4, 4)), Ok(false));
        assert_eq!(uf.union(2, 1, v(-4, -4)), Ok(false));
        assert_eq!(uf.set_count(), 2);
    }

    #[test]
    fn contradiction_is_detected_and_changes_nothing() {
        let mut uf = WeightedUnionFind::new(2);
        uf.union(1, 0, v(1, 2)).unwrap();
        let before = uf.clone();

        assert_eq!(
            uf.union(1, 0, v(3, 4)),
            Err(Inconsistent {
                expected: v(3, 4),
                actual: v(1, 2),
            })
        );
        assert_eq!(uf, before);
    }

    #[test]
    fn merging_two_sets() {
        // Build {1, 2} and {3, 4} separately, tie them together, then to 0.
        let mut uf = WeightedUnionFind::new(5);
        uf.union(2, 1, v(1, 0)).unwrap();
        uf.union(4, 3, v(0, 1)).unwrap();
        uf.union(3, 2, v(10, 10)).unwrap();
        uf.union(0, 4, v(0, 0)).unwrap();

        // pos(4) = 0, pos(3) = (0, -1), pos(2) = (-10, -11), pos(1) = (-11, -11)
        assert_eq!(uf.diff(1, 0), Some(v(-11, -11)));
        assert_eq!(uf.diff(2, 0), Some(v(-10, -11)));
        assert_eq!(uf.diff(3, 0), Some(v(0, -1)));
        assert_eq!(uf.diff(4, 0), Some(v(0, 0)));
        assert_eq!(uf.set_size(0), 5);
        assert_eq!(uf.set_count(), 1);
    }

    #[test]
    fn merging_works_whichever_set_is_bigger() {
        // The same constraint between a big set and a singleton, both ways round:
        // pos(0) - pos(3) = 5 either way.
        let mut big_first = WeightedUnionFind::<i64>::new(4);
        big_first.union(1, 0, 1).unwrap();
        big_first.union(2, 0, 2).unwrap();
        big_first.union(0, 3, 5).unwrap();

        let mut small_first = WeightedUnionFind::<i64>::new(4);
        small_first.union(1, 3, 1).unwrap();
        small_first.union(2, 3, 2).unwrap();
        small_first.union(0, 3, 5).unwrap();

        assert_eq!(big_first.diff(0, 3), Some(5));
        assert_eq!(big_first.diff(2, 3), Some(7));
        assert_eq!(small_first.diff(0, 3), Some(5));
        assert_eq!(small_first.diff(0, 2), Some(3));
    }
}
