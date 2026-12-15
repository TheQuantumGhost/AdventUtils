use std::{error::Error, num::ParseIntError};
use thiserror::Error;

/// The error type of the [`FromStr`](macro@crate::FromStr) and
/// [`FromChar`](macro@crate::FromChar) derives, also usable in hand-written
/// parsers.
#[derive(Error, Debug, PartialEq, Clone)]
pub enum ParseError {
    #[error("Unexpected length, expected {expect}, got {got}.")]
    /// The input had the wrong number of items.
    MismatchedLength {
        /// How many items were expected.
        expect: usize,
        /// How many items were found.
        got: usize,
    },
    #[error("Unexpected key, got {0}.")]
    /// A key or keyword that isn't one of the accepted ones.
    UnexpectedKey(String),
    #[error("{0}")]
    /// An integer failed to parse.
    IntError(#[from] ParseIntError),
    #[error("Unexpected char, got: {0}")]
    /// A character with no matching variant, from the `FromChar` derive.
    WrongChar(char),
    #[error("expected literal {expected:?}, found {found:?}")]
    /// The input didn't match a literal part of a `#[format(...)]` string.
    LiteralMismatch {
        /// The literal from the format string.
        expected: String,
        /// The input at that point.
        found: String,
    },
    #[error("trailing input after the last field: {0:?}")]
    /// Input left over after the last field of a `#[format(...)]` string.
    TrailingInput(String),
    #[error("failed to parse field: {0}")]
    /// A field of a `#[format(...)]` string failed to parse; holds its error message.
    FieldError(String),
    #[error("no variant's format matches {0:?}")]
    /// None of an enum's `#[format(...)]` strings matched, from the `FromStr`
    /// derive; holds the trimmed input.
    NoMatchingVariant(String),
    #[error("Miscellaneous")]
    /// Any other error.
    Misc,
}

/// Why a string didn't parse as a [`Grid`](crate::Grid), from its
/// [`FromStr`](std::str::FromStr) impl and
/// [`read_grid_str`](crate::parsing::read_grid_str). `E` is the cell type's
/// [`FromChar::Err`](crate::FromChar::Err).
///
/// Rows and columns count from 0, like grid positions, and skip the blank
/// lines before the grid.
#[derive(Clone, PartialEq, Eq, Debug, Error)]
pub enum ParseGridError<E: Error> {
    #[error("error parsing cell ({col}, {row}): {error}")]
    /// A character that the cell type couldn't parse. The cell's own error
    /// is also the [`source`](Error::source) of this one.
    Cell {
        /// The row of the character, `y`.
        row: usize,
        /// The column of the character, `x`, counted in `char`s.
        col: usize,
        /// The cell type's error for this character.
        #[source]
        error: E,
    },
    #[error("row {row} has a different length, expected {expected} and got {found}")]
    /// A row that isn't as long as the first one. A blank line inside the
    /// grid is a row of length 0.
    Ragged {
        /// The row that differs, `y`.
        row: usize,
        /// The length of the first row, in `char`s.
        expected: usize,
        /// The length of this row, in `char`s.
        found: usize,
    },
}
