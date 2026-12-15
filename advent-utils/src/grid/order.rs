use std::{fmt::Debug, hash::Hash};

mod sealed {
    pub trait Sealed {}
}

/// How a [`Grid`](super::Grid) lays its cells out in memory: [`RowMajor`]
/// (the default) or [`ColMajor`]. Sealed: only those two types implement it.
///
/// The order decides which way [`iter`](super::Grid::iter) and
/// [`indexed_iter`](super::Grid::indexed_iter) visit the cells, and whether
/// rows or columns are available as slices.
///
/// The supertraits let `Grid`'s derives apply in code that is generic over the
/// order: `#[derive(Clone)]` on `Grid<T, O>` needs `O: Clone`, so with them a
/// `Grid<T, O>` is `Clone` (or `PartialEq`, `Hash`…) whenever `T` is.
pub trait Order: sealed::Sealed + Copy + Debug + Default + Eq + Hash {
    /// `true` if the cells of a row are next to each other in memory.
    const ROW_MAJOR: bool;
    /// The other order. Transposing a grid keeps its cells where they are and
    /// switches to this order.
    type Transposed: Order<Transposed = Self>;
}

// The derives let `Grid`'s own derives apply: `#[derive(Clone)]` on `Grid` needs
// `O: Clone`, even though `O` only appears in a `PhantomData`.
/// One row after another: the cells of a row are next to each other, and
/// [`row`](super::Grid::row) returns a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct RowMajor;
impl sealed::Sealed for RowMajor {}
impl Order for RowMajor {
    const ROW_MAJOR: bool = true;
    type Transposed = ColMajor;
}

/// One column after another: the cells of a column are next to each other,
/// and [`col`](super::Grid::col) returns a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct ColMajor;
impl sealed::Sealed for ColMajor {}
impl Order for ColMajor {
    const ROW_MAJOR: bool = false;
    type Transposed = RowMajor;
}
