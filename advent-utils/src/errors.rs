use std::num::ParseIntError;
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
