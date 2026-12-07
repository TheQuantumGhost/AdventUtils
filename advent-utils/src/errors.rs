use std::num::ParseIntError;
use thiserror::Error;

#[derive(Error, Debug, PartialEq, Clone)]
pub enum ParseError {
    #[error("Unexpected length, expected {expect}, got {got}.")]
    MismatchedLength { expect: usize, got: usize },
    #[error("Unexpected key, got {0}.")]
    UnexpectedKey(String),
    #[error("{0}")]
    IntError(#[from] ParseIntError),
    #[error("Unexpected char, got: {0}")]
    WrongChar(char),
    #[error("expected literal {expected:?}, found {found:?}")]
    LiteralMismatch { expected: String, found: String },
    #[error("trailing input after the last field: {0:?}")]
    TrailingInput(String),
    #[error("failed to parse field: {0}")]
    FieldError(String),
    #[error("Miscellaneous")]
    Misc,
}
