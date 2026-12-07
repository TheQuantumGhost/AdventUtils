use std::convert::Infallible;
use std::fmt;

/// Parsing from a single character, as [`FromStr`](std::str::FromStr) parses
/// from a string. Used by [`read_grid`](crate::parsing::read_grid) and derived with
/// [`FromChar`](macro@crate::FromChar).
pub trait FromChar: Sized {
    /// The error returned for a character that doesn't parse.
    type Err;

    /// Parses `c` as `Self`.
    ///
    /// # Errors
    ///
    /// Returns [`Self::Err`] if `c` isn't a valid `Self`.
    fn from_char(c: char) -> Result<Self, Self::Err>;
}

/// Char to bool
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseBoolError {
    NotDigit(char),
    NotValid(char),
}

impl fmt::Display for ParseBoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotDigit(c) => write!(f, "expected a digit, got {c:?}"),
            Self::NotValid(c) => write!(f, "expected '0' or '1', got {c:?}"),
        }
    }
}

impl std::error::Error for ParseBoolError {}

impl FromChar for bool {
    type Err = ParseBoolError;
    fn from_char(c: char) -> Result<Self, Self::Err> {
        if !c.is_ascii_digit() {
            Err(Self::Err::NotDigit(c))
        } else if c == '0' {
            Ok(false)
        } else if c == '1' {
            Ok(true)
        } else {
            Err(Self::Err::NotValid(c))
        }
    }
}

impl FromChar for char {
    type Err = Infallible;
    fn from_char(c: char) -> Result<Self, Self::Err> {
        Ok(c)
    }
}
