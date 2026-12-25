use std::{
    cell::Cell,
    collections::BTreeMap,
    fmt,
    ops::{Add, Sub},
};

use thiserror::Error;

use crate::math::Zero;

/// Groups the items `0..len` into disjoint sets that can be merged, and tells
/// which set an item is in.
///
/// Uses path halving, a form of path compression, and union by size, so every
/// operation takes amortised near-constant time.
///
/// Only [`union`](Self::union) needs `&mut self`. The queries ([`find`](Self::find),
/// [`same`](Self::same), [`set_size`](Self::set_size), [`sets`](Self::sets) and
/// [`roots`](Self::roots)) take `&self`: the parents are kept in [`Cell`]s, so
/// `find` can still shorten paths through a shared reference. Because of
/// that, a `UnionFind` can be sent to another thread but not shared between
/// threads (it is `Send` but not `Sync`).
///
/// Two union-finds are equal when they split the same items into the same
/// sets, however their trees are shaped. `Debug` prints the sets, as
/// `UnionFind([[0, 2], [1], [3, 4]])`.
#[derive(Clone)]
pub struct UnionFind {
    parent: Box<[Cell<usize>]>,
    /// The number of items in each set; only meaningful for roots.
    size: Box<[usize]>,
    sets: usize,
}

impl UnionFind {
    /// `len` items, each in its own set.
    pub fn new(len: usize) -> Self {
        Self {
            parent: (0..len).map(Cell::new).collect(),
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
    pub fn find(&self, mut x: usize) -> usize {
        // Path halving: point each node on the way up at its grandparent. Each
        // call only shortens the path, unlike full compression, but it
        // allocates nothing and has the same amortised cost.
        loop {
            let parent = self.parent[x].get();
            if parent == x {
                break x;
            }

            let grandparent = self.parent[parent].get();
            self.parent[x].set(grandparent);
            x = grandparent;
        }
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

        self.parent[rb].set(ra);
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
    pub fn same(&self, a: usize, b: usize) -> bool {
        self.find(a) == self.find(b)
    }

    /// The number of items in `x`'s set, `x` included.
    ///
    /// # Panics
    ///
    /// If `x` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn set_size(&self, x: usize) -> usize {
        let root = self.find(x);
        self.size[root]
    }

    /// The number of sets.
    pub const fn set_count(&self) -> usize {
        self.sets
    }

    /// Every set, as its items in increasing order. The sets come ordered by
    /// their smallest item.
    ///
    /// They are all built at once, in O(len), before the first one is
    /// returned. So the iterator borrows nothing, and [`union`](Self::union)
    /// can be called while it is alive; it still yields the sets as they were.
    ///
    /// Use [`roots`](Self::roots) when only the sizes of the sets matter: it
    /// builds nothing.
    pub fn sets(&self) -> impl ExactSizeIterator<Item = Box<[usize]>> + use<> {
        group_sets(&self.size, self.sets, |x| self.find(x)).into_iter()
    }

    /// The root of each set, in increasing order: one item per set, for which
    /// [`find`](Self::find) returns the item itself.
    ///
    /// Which item is the root depends on the order of the unions, so use it as
    /// a handle on its set, for example with [`set_size`](Self::set_size):
    /// `uf.roots().map(|root| uf.set_size(root))` gives the size of every set.
    pub fn roots(&self) -> impl Iterator<Item = usize> {
        // A root is its own parent, so there's no need to call `find`.
        (0..self.parent.len()).filter(|&x| self.parent[x].get() == x)
    }
}

/// Groups the items `0..size.len()` by root, for the `sets` methods of both
/// union-finds: the sets are ordered by their smallest item, and the items of
/// each set are in increasing order.
///
/// `size` gives the size of the set at each root, and `count` the number of
/// sets, so every `Vec` is allocated once, with its final capacity.
fn group_sets(
    size: &[usize],
    count: usize,
    mut root_of: impl FnMut(usize) -> usize,
) -> Vec<Box<[usize]>> {
    // For each root, the index of its set in `sets`, once it has one.
    // `usize::MAX` can't be such an index: there are at most `len` sets.
    let mut slot = vec![usize::MAX; size.len()];
    let mut sets = Vec::with_capacity(count);

    for x in 0..size.len() {
        let root = root_of(x);
        if slot[root] == usize::MAX {
            slot[root] = sets.len();
            sets.push(Vec::with_capacity(size[root]));
        }
        sets[slot[root]].push(x);
    }

    // The capacities are exact, so this doesn't reallocate.
    sets.into_iter().map(Vec::into_boxed_slice).collect()
}

/// The same items in the same sets, however the trees are shaped. This
/// builds both lists of sets, so it takes O(len) time and allocates.
impl PartialEq for UnionFind {
    fn eq(&self, other: &Self) -> bool {
        // The set count is a cheap early exit. `sets` covers `0..len`, so it
        // also compares the lengths.
        self.sets == other.sets && self.sets().eq(other.sets())
    }
}

impl Eq for UnionFind {}

/// Prints the sets, in the order of [`sets`](UnionFind::sets):
/// `UnionFind([[0, 2], [1], [3, 4]])`.
impl fmt::Debug for UnionFind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("UnionFind")
            .field(&self.sets().collect::<Vec<_>>())
            .finish()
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
///
/// As with [`UnionFind`], only [`union`](Self::union) needs `&mut self`: the
/// parents and offsets are kept in [`Cell`]s, which is why `D` must be `Copy`.
/// It is `Send` (when `D` is) but not `Sync`.
///
/// Two of them are equal when they have the same sets and the same
/// differences within each set, however their trees are shaped. `Debug`
/// prints each set as a map from item to its position relative to the set's
/// smallest item: `WeightedUnionFind([{0: 0, 2: 5}, {1: 0}])`.
#[derive(Clone)]
pub struct WeightedUnionFind<D: Zero + Add<Output = D> + Sub<Output = D> + Copy + PartialEq> {
    parent: Box<[Cell<usize>]>,
    /// `offsets[i] = pos(i) - pos(parent[i])`, so zero for roots.
    offsets: Box<[Cell<D>]>,
    /// The number of items in each set; only meaningful for roots.
    size: Box<[usize]>,
    sets: usize,
}

impl<D: Zero + Add<Output = D> + Sub<Output = D> + Copy + PartialEq> WeightedUnionFind<D> {
    /// `len` items, each in its own set.
    pub fn new(len: usize) -> Self {
        Self {
            parent: (0..len).map(Cell::new).collect(),
            offsets: vec![Cell::new(D::zero()); len].into_boxed_slice(),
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
    pub fn find(&self, x: usize) -> (usize, D) {
        let mut path = Vec::new();
        let mut root = x;

        while self.parent[root].get() != root {
            path.push(root);
            root = self.parent[root].get();
        }

        // Walk back from the node closest to the root, turning each offset into
        // an offset from the root and attaching the node to the root directly.
        let mut acc = D::zero();
        for x in path.into_iter().rev() {
            acc = acc + self.offsets[x].get();
            self.offsets[x].set(acc);
            self.parent[x].set(root);
        }

        let offset = if x == root {
            D::zero()
        } else {
            self.offsets[x].get()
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
            self.parent[ra].set(rb);
            self.offsets[ra].set(root_delta);
            self.size[rb] += self.size[ra];
        } else {
            self.parent[rb].set(ra);
            self.offsets[rb].set(D::zero() - root_delta);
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
    pub fn diff(&self, a: usize, b: usize) -> Option<D> {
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
    pub fn same(&self, a: usize, b: usize) -> bool {
        self.find(a).0 == self.find(b).0
    }

    /// The number of items in `x`'s set, `x` included.
    ///
    /// # Panics
    ///
    /// If `x` is not below the `len` given to [`new`](Self::new).
    #[inline]
    pub fn set_size(&self, x: usize) -> usize {
        let (root, _) = self.find(x);
        self.size[root]
    }

    /// The number of sets.
    pub const fn set_count(&self) -> usize {
        self.sets
    }

    /// Every set, as its items in increasing order. The sets come ordered by
    /// their smallest item.
    ///
    /// As for [`UnionFind::sets`], they are all built at once, in O(len), so
    /// the iterator borrows nothing. Use [`diff`](Self::diff) to place the
    /// items of a set: `diff(x, set[0])` is `x`'s position relative to the
    /// first.
    pub fn sets(&self) -> impl ExactSizeIterator<Item = Box<[usize]>> + use<D> {
        group_sets(&self.size, self.sets, |x| self.find(x).0).into_iter()
    }

    /// The root of each set, in increasing order: one item per set, for which
    /// [`find`](Self::find) returns the item itself, at offset zero.
    ///
    /// Which item is the root depends on the order of the unions.
    pub fn roots(&self) -> impl Iterator<Item = usize> {
        // A root is its own parent. Calling `find` instead would allocate its
        // path for every other item.
        (0..self.parent.len()).filter(|&x| self.parent[x].get() == x)
    }

    /// Each set, as a map from each item to its position relative to the set's
    /// smallest item. Unlike the offsets stored in the trees, this doesn't
    /// depend on which item is the root, so `PartialEq` and `Debug` use it.
    fn positions(&self) -> impl Iterator<Item = BTreeMap<usize, D>> {
        self.sets().map(|set| {
            let (_, first) = self.find(set[0]);
            set.iter().map(|&x| (x, self.find(x).1 - first)).collect()
        })
    }
}

/// The same items in the same sets, with the same differences within each
/// set, however the trees are shaped. This builds the sets of both, so it
/// takes O(len) time and allocates.
impl<D> PartialEq for WeightedUnionFind<D>
where
    D: Zero + Add<Output = D> + Sub<Output = D> + Copy + PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        // The set count is a cheap early exit; `positions` compares the rest,
        // the lengths included.
        self.sets == other.sets && self.positions().eq(other.positions())
    }
}

impl<D> Eq for WeightedUnionFind<D> where D: Zero + Add<Output = D> + Sub<Output = D> + Copy + Eq {}

/// Prints each set, in the order of [`sets`](WeightedUnionFind::sets), as a
/// map from item to position relative to the set's smallest item:
/// `WeightedUnionFind([{0: 0, 2: 5}, {1: 0}])`.
impl<D> fmt::Debug for WeightedUnionFind<D>
where
    D: Zero + Add<Output = D> + Sub<Output = D> + Copy + PartialEq + fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("WeightedUnionFind")
            .field(&self.positions().collect::<Vec<_>>())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Vec2, Vector};

    /// The parents, read out of their `Cell`s.
    fn parents(uf: &UnionFind) -> Vec<usize> {
        uf.parent.iter().map(Cell::get).collect()
    }

    /// The sets, as `Vec`s, which are easier to compare than boxed slices.
    fn sets(uf: &UnionFind) -> Vec<Vec<usize>> {
        uf.sets().map(Vec::from).collect()
    }

    #[test]
    fn starts_as_singletons() {
        let uf = UnionFind::new(4);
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
        uf.parent = [0, 0, 1, 2].map(Cell::new).into();
        // From here on, only a shared reference: `find` halves through it.
        let uf = &uf;

        // 3 is pointed at its grandparent 1, then 1 at 0: 3 -> 1 -> 0.
        assert_eq!(uf.find(3), 0);
        assert_eq!(parents(uf), [0, 0, 1, 1]);
        // The next call shortens it again: 3 -> 0.
        assert_eq!(uf.find(3), 0);
        assert_eq!(parents(uf), [0, 0, 1, 0]);
    }

    #[test]
    fn queries_take_shared_references() {
        let mut uf = UnionFind::new(3);
        uf.union(0, 1);

        // If one of these went back to `&mut self`, this wouldn't compile.
        let shared = &uf;
        assert_eq!(shared.find(1), shared.find(0));
        assert!(shared.same(0, 1));
        assert_eq!(shared.set_size(1), 2);
        assert_eq!(shared.sets().len(), 2);
        assert_eq!(shared.roots().count(), 2);
    }

    #[test]
    fn sets_of_singletons() {
        assert_eq!(sets(&UnionFind::new(3)), [[0], [1], [2]]);
        assert_eq!(UnionFind::new(0).sets().len(), 0);
    }

    #[test]
    fn sets_are_ordered_by_smallest_item() {
        let mut uf = UnionFind::new(5);
        uf.union(3, 4);
        // Item 2 becomes the root, so the root isn't always the smallest item.
        uf.union(2, 0);
        assert_eq!(uf.find(0), 2);

        assert_eq!(sets(&uf), [vec![0, 2], vec![1], vec![3, 4]]);
    }

    #[test]
    fn sets_match_the_counts() {
        let mut uf = UnionFind::new(5);
        uf.union(0, 1);
        uf.union(2, 3);
        uf.union(1, 3);
        assert_eq!(sets(&uf), [vec![0, 1, 2, 3], vec![4]]);

        assert_eq!(uf.sets().len(), uf.set_count());
        for set in uf.sets() {
            assert!(set.iter().all(|&x| uf.set_size(x) == set.len()));
        }
    }

    #[test]
    fn sets_iterator_outlives_a_union() {
        let mut uf = UnionFind::new(3);
        let before = uf.sets();
        // This needs `use<>` on `sets`: the iterator doesn't borrow `uf`.
        uf.union(0, 1);

        assert_eq!(before.len(), 3);
        assert_eq!(uf.sets().len(), 2);
    }

    #[test]
    fn roots_give_the_set_sizes() {
        let mut uf = UnionFind::new(6);
        uf.union(3, 4);
        uf.union(2, 0);
        uf.union(4, 5);

        let roots: Vec<_> = uf.roots().collect();
        assert_eq!(roots.len(), uf.set_count());
        assert!(roots.is_sorted());
        assert!(roots.iter().all(|&root| uf.find(root) == root));

        let mut sizes: Vec<_> = uf.roots().map(|root| uf.set_size(root)).collect();
        sizes.sort_unstable();
        assert_eq!(sizes, [1, 2, 3]);
    }

    #[test]
    fn equal_when_the_sets_are() {
        let mut a = UnionFind::new(5);
        a.union(0, 1);
        a.union(1, 2);
        a.union(3, 4);

        // The same sets, built in another order and with other roots.
        let mut b = UnionFind::new(5);
        b.union(4, 3);
        b.union(2, 1);
        b.union(0, 2);
        assert_eq!(a, b);

        // A `find` reshapes the tree, but not the sets.
        let before = a.clone();
        a.find(2);
        assert_eq!(a, before);

        let mut c = UnionFind::new(5);
        c.union(0, 1);
        assert_ne!(a, c);
        assert_ne!(UnionFind::new(2), UnionFind::new(3));
    }

    #[test]
    fn debug_prints_the_sets() {
        let mut uf = UnionFind::new(5);
        uf.union(3, 4);
        uf.union(2, 0);
        assert_eq!(format!("{uf:?}"), "UnionFind([[0, 2], [1], [3, 4]])");
        assert_eq!(format!("{:?}", UnionFind::new(0)), "UnionFind([])");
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
        let uf = WeightedUnionFind::<isize>::new(3);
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

    #[test]
    fn weighted_queries_take_shared_references() {
        let mut uf = WeightedUnionFind::<i64>::new(3);
        uf.union(1, 0, 4).unwrap();

        // If one of these went back to `&mut self`, this wouldn't compile.
        let shared = &uf;
        assert_eq!(shared.find(1), (shared.find(0).0, shared.find(1).1));
        assert_eq!(shared.diff(1, 0), Some(4));
        assert!(shared.same(0, 1));
        assert_eq!(shared.set_size(1), 2);
        assert_eq!(shared.sets().len(), 2);
        assert_eq!(shared.roots().count(), 2);
    }

    #[test]
    fn weighted_sets_and_roots() {
        let mut uf = WeightedUnionFind::<i64>::new(5);
        uf.union(4, 3, 1).unwrap();
        uf.union(0, 2, 7).unwrap();

        let sets: Vec<Vec<usize>> = uf.sets().map(Vec::from).collect();
        assert_eq!(sets, [vec![0, 2], vec![1], vec![3, 4]]);
        assert_eq!(uf.sets().len(), uf.set_count());

        let roots: Vec<_> = uf.roots().collect();
        assert_eq!(roots.len(), 3);
        assert!(roots.iter().all(|&root| uf.find(root) == (root, 0)));

        // The iterator from `sets` doesn't borrow `uf`.
        let before = uf.sets();
        uf.union(1, 0, 0).unwrap();
        assert_eq!(before.len(), 3);
        assert_eq!(uf.sets().len(), 2);
    }

    #[test]
    fn weighted_equal_when_sets_and_differences_are() {
        // pos(1) = pos(0) + 2 and pos(2) = pos(0) + 5, built two ways, with
        // different roots and different stored offsets.
        let mut a = WeightedUnionFind::<i64>::new(4);
        a.union(1, 0, 2).unwrap();
        a.union(2, 1, 3).unwrap();

        let mut b = WeightedUnionFind::<i64>::new(4);
        b.union(2, 0, 5).unwrap();
        b.union(2, 1, 3).unwrap();
        assert_eq!(a, b);

        // Compressing the paths changes the trees, but not `==`.
        let before = a.clone();
        a.find(2);
        assert_eq!(a, before);

        // The same sets at other distances are not equal.
        let mut c = WeightedUnionFind::<i64>::new(4);
        c.union(1, 0, 2).unwrap();
        c.union(2, 1, 4).unwrap();
        assert_ne!(a, c);

        // Nor are different sets, or different lengths.
        let mut d = WeightedUnionFind::<i64>::new(4);
        d.union(1, 0, 2).unwrap();
        assert_ne!(a, d);
        assert_ne!(
            WeightedUnionFind::<i64>::new(2),
            WeightedUnionFind::<i64>::new(3)
        );
    }

    #[test]
    fn weighted_debug_prints_positions_from_the_smallest_item() {
        let mut uf = WeightedUnionFind::<i64>::new(3);
        // pos(0) - pos(2) = -5, so 2 is at 5 from 0, whichever is the root.
        uf.union(0, 2, -5).unwrap();
        assert_eq!(
            format!("{uf:?}"),
            "WeightedUnionFind([{0: 0, 2: 5}, {1: 0}])"
        );

        let mut uf = WeightedUnionFind::new(2);
        uf.union(1, 0, v(1, -2)).unwrap();
        assert_eq!(
            format!("{uf:?}"),
            "WeightedUnionFind([{0: Vector([0, 0]), 1: Vector([1, -2])}])"
        );
    }
}
