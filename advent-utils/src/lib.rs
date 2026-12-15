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

/// Support code for the derives' generated code. Not public API: it can change
/// in any release.
#[doc(hidden)]
pub mod __private {
    use crate::ParseError;
    use std::fmt::Display;

    /// What a custom parser in `#[format("{field:path}")]` may return: an
    /// `Option<T>` or a `Result<T, E>` with `E: Display`.
    pub trait FieldResult {
        /// The parsed value. As an associated type, it lets the field's type
        /// infer a generic parser's type parameters.
        type Ok;
        /// The value, or a [`ParseError::FieldError`] describing the failure.
        fn into_field(self, input: &str, parser: &str) -> Result<Self::Ok, ParseError>;
    }

    impl<T> FieldResult for Option<T> {
        type Ok = T;
        fn into_field(self, input: &str, parser: &str) -> Result<T, ParseError> {
            self.ok_or_else(|| {
                ParseError::FieldError(format!("{parser} returned None for {input:?}"))
            })
        }
    }

    impl<T, E: Display> FieldResult for Result<T, E> {
        type Ok = T;
        fn into_field(self, _input: &str, _parser: &str) -> Result<T, ParseError> {
            self.map_err(|e| ParseError::FieldError(e.to_string()))
        }
    }

    /// Converts what the custom parser `parser` returned for `input`.
    ///
    /// # Errors
    ///
    /// A [`ParseError::FieldError`] if the parser returned `None` or `Err`.
    pub fn field_result<R: FieldResult>(
        result: R,
        input: &str,
        parser: &str,
    ) -> Result<R::Ok, ParseError> {
        result.into_field(input, parser)
    }
}

// `ndarray` is a broken, unfinished vendor copy left on disk for later —
// intentionally not wired up as a module yet.
