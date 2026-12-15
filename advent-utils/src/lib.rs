//! Helpers for Advent of Code: reading and parsing puzzle input in [`parsing`]
//! (with the [`FromStr`](macro@FromStr) and [`FromChar`](macro@FromChar)
//! derives), plus the [`grid`], [`math`], [`graph`] and [`iter_ext`] modules.

extern crate self as advent_utils;

pub use crate::grid::Grid;
pub use advent_utils_derive::{FromChar, FromStr};

pub use crate::errors::ParseError;
pub use crate::traits::FromChar;

/// Graphs, union-find, and search algorithms over explicit or implicit graphs.
pub mod graph;
/// A rectangular [`Grid`] of cells, indexed by [`Vec2`](math::Vec2) positions
/// with `x` = column and `y` = row.
pub mod grid;
/// Extra iterator methods, such as [`counts`](iter_ext::IterExt::counts).
pub mod iter_ext;
/// Numbers: numeric traits ([`Num`](math::Num) and friends), fixed-size
/// vectors, exact [`Ratio`](math::Ratio)s, and integer helpers such as
/// [`gcd`](math::gcd) and [`digits_le`](math::digits_le).
pub mod math;
/// Reading puzzle input from files or strings: the `read_*` functions collect
/// into a `Vec` or [`Grid`], and the `parse_*` functions return lazy iterators.
pub mod parsing;

mod errors;
mod traits;

// `ndarray` is a broken, unfinished vendor copy left on disk for later —
// intentionally not wired up as a module yet.
