extern crate self as advent_utils;

use std::{fs::read_to_string, str::FromStr};

pub use advent_utils_derive::{FromChar, FromStr};
pub use grid::Grid;

pub use crate::errors::ParseError;
pub use crate::traits::FromChar;

mod errors;
mod traits;

// `ndarray` is a broken, unfinished vendor copy left on disk for later —
// intentionally not wired up as a module yet.

pub type IOResult<T> = std::io::Result<T>;

/// Parses the whole file (trimmed) as a single formatted record.
pub fn read_line<T>(path: &str) -> IOResult<T>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_line_str(&read_to_string(path)?).map_err(std::io::Error::other)
}

/// Parses a string (trimmed) as a single formatted record.
pub fn read_line_str<T>(s: &str) -> Result<T, T::Err>
where
    T: FromStr,
{
    s.trim().parse::<T>()
}

/// Parses each non-empty line of the file into `T`.
pub fn read_list<T>(path: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_list_sep(path, "\n")
}

/// Parses each non-empty line of `s` into `T`.
pub fn read_list_str<T>(s: &str) -> Result<Vec<T>, T::Err>
where
    T: FromStr,
{
    read_sep_list_str(s, "\n")
}

/// Parses the file split on `sep` into `T`, trimming and skipping empty items.
pub fn read_list_sep<T>(path: &str, sep: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_sep_list_str(&read_to_string(path)?, sep).map_err(std::io::Error::other)
}

/// Parses `s` split on `sep` into `T`, trimming and skipping empty items.
pub fn read_sep_list_str<T>(s: &str, sep: &str) -> Result<Vec<T>, T::Err>
where
    T: FromStr,
{
    s.trim()
        .split(sep)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::parse::<T>)
        .collect()
}

/// Convenience wrapper over [`read_list_sep`] with a comma separator.
pub fn read_comma_list<T>(path: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_list_sep(path, ",")
}

/// Parses the file as a grid of characters, one `T` per character.
pub fn read_grid<T>(path: &str) -> IOResult<Grid<T>>
where
    T: FromChar,
    <T as FromChar>::Err: std::error::Error + Sync + Send + 'static,
{
    read_grid_str(&read_to_string(path)?).map_err(std::io::Error::other)
}

/// Parses a string as a grid of characters, one `T` per character.
pub fn read_grid_str<T>(s: &str) -> Result<Grid<T>, T::Err>
where
    T: FromChar,
{
    let cols = s.lines().next().map(str::len).unwrap_or(0);
    let vec = s
        .lines()
        .filter(|line| !line.is_empty())
        .flat_map(str::chars)
        .map(T::from_char)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Grid::from_vec(vec, cols))
}

/// Parses the file split on blank lines into blocks, each parsed as `T`.
pub fn read_blocks<T>(path: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_blocks_str(&read_to_string(path)?).map_err(std::io::Error::other)
}

/// Parses `s` split on blank lines into blocks, each parsed as `T`.
pub fn read_blocks_str<T>(s: &str) -> Result<Vec<T>, T::Err>
where
    T: FromStr,
{
    s.split("\n\n")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::parse::<T>)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, FromStr)]
    #[format("p1=({},{}), p2=({},{})")]
    struct Segment {
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
    }

    #[test]
    fn parses_formatted_line() {
        let seg: Segment = read_line_str("p1=(3,4), p2=(5,6)").unwrap();
        assert_eq!(
            seg,
            Segment {
                x1: 3,
                y1: 4,
                x2: 5,
                y2: 6
            }
        );
    }

    #[test]
    fn formatted_line_literal_mismatch() {
        let err = read_line_str::<Segment>("p1=(3,4); p2=(5,6)").unwrap_err();
        assert!(matches!(err, ParseError::LiteralMismatch { .. }));
    }

    #[test]
    fn formatted_line_field_error() {
        let err = read_line_str::<Segment>("p1=(x,4), p2=(5,6)").unwrap_err();
        assert!(matches!(err, ParseError::FieldError(_)));
    }

    #[test]
    fn formatted_line_trailing_input() {
        let err = read_line_str::<Segment>("p1=(3,4), p2=(5,6) extra").unwrap_err();
        assert!(matches!(err, ParseError::TrailingInput(_)));
    }

    #[test]
    fn parses_list_of_lines() {
        let v: Vec<i32> = read_list_str("1\n2\n3\n").unwrap();
        assert_eq!(v, vec![1, 2, 3]);
    }

    #[test]
    fn parses_sep_list() {
        let v: Vec<i32> = read_sep_list_str("1, 2, 3", ",").unwrap();
        assert_eq!(v, vec![1, 2, 3]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, FromChar)]
    enum Cell {
        #[c = '.']
        Empty,
        #[c = '#']
        Wall,
    }

    #[test]
    fn parses_grid() {
        let g: Grid<Cell> = read_grid_str("#.\n.#\n").unwrap();
        assert_eq!(g.size(), (2, 2));
        assert_eq!(*g.get(0, 0).unwrap(), Cell::Wall);
        assert_eq!(*g.get(0, 1).unwrap(), Cell::Empty);
        assert_eq!(*g.get(1, 0).unwrap(), Cell::Empty);
        assert_eq!(*g.get(1, 1).unwrap(), Cell::Wall);
    }

    #[test]
    fn parses_grid_of_plain_chars() {
        let g: Grid<char> = read_grid_str("ab\ncd\n").unwrap();
        assert_eq!(*g.get(1, 0).unwrap(), 'c');
    }

    #[test]
    fn parses_blocks() {
        let v: Vec<Segment> =
            read_blocks_str("p1=(1,1), p2=(2,2)\n\np1=(3,3), p2=(4,4)").unwrap();
        assert_eq!(
            v,
            vec![
                Segment {
                    x1: 1,
                    y1: 1,
                    x2: 2,
                    y2: 2
                },
                Segment {
                    x1: 3,
                    y1: 3,
                    x2: 4,
                    y2: 4
                },
            ]
        );
    }
}
