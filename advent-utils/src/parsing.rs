use std::{fs::read_to_string, str::FromStr};

use crate::{FromChar, Grid, grid::ParseGridError};

/// The result of the file-reading functions, such as [`read_list`].
pub type IOResult<T> = std::io::Result<T>;

/// Parses each trimmed, non-empty item of `s` split on `sep`, lazily.
///
/// Nothing is parsed until the iterator is advanced, and nothing is allocated,
/// so items can be used as they come: `for n in parse_sep::<u32>(s, ",")`.
/// Collect into a `Result<Vec<T>, _>` to stop at the first error, as
/// [`read_sep_list_str`] does.
pub fn parse_sep<'a, T: FromStr>(
    s: &'a str,
    sep: &'a str,
) -> impl Iterator<Item = Result<T, T::Err>> + use<'a, T> {
    s.trim()
        .split(sep)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::parse)
}

/// Parses each trimmed, non-empty line of `s`, lazily. See [`parse_sep`].
pub fn parse_lines<T: FromStr>(s: &str) -> impl Iterator<Item = Result<T, T::Err>> + use<'_, T> {
    parse_sep(s, "\n")
}

/// Parses each block of `s` separated by blank lines, trimmed, lazily. Empty
/// blocks are skipped. See [`parse_sep`].
pub fn parse_blocks<T: FromStr>(s: &str) -> impl Iterator<Item = Result<T, T::Err>> + use<'_, T> {
    parse_sep(s, "\n\n")
}

/// Parses the whole file (trimmed) as a single formatted record.
///
/// # Errors
///
/// Returns an error if the file can't be read, or if parsing the contents as `T`
/// fails; parse errors are wrapped in a [`std::io::Error`] with `io::Error::other`.
pub fn read_line<T>(path: &str) -> IOResult<T>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_line_str(&read_to_string(path)?).map_err(std::io::Error::other)
}

/// Parses a string (trimmed) as a single formatted record.
///
/// # Errors
///
/// Returns the error from parsing the trimmed string as `T`.
pub fn read_line_str<T>(s: &str) -> Result<T, T::Err>
where
    T: FromStr,
{
    s.trim().parse::<T>()
}

/// Parses each non-empty line of the file into `T`.
///
/// # Errors
///
/// Returns an error if the file can't be read, or if parsing a line as `T`
/// fails; parse errors are wrapped in a [`std::io::Error`] with `io::Error::other`.
pub fn read_list<T>(path: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_list_sep(path, "\n")
}

/// Parses each non-empty line of `s` into `T`. The collecting version of
/// [`parse_lines`].
///
/// # Errors
///
/// Returns the first error from parsing a line as `T`.
pub fn read_list_str<T>(s: &str) -> Result<Vec<T>, T::Err>
where
    T: FromStr,
{
    parse_lines(s).collect()
}

/// Parses the file split on `sep` into `T`, trimming and skipping empty items.
///
/// # Errors
///
/// Returns an error if the file can't be read, or if parsing an item as `T`
/// fails; parse errors are wrapped in a [`std::io::Error`] with `io::Error::other`.
pub fn read_list_sep<T>(path: &str, sep: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_sep_list_str(&read_to_string(path)?, sep).map_err(std::io::Error::other)
}

/// Parses `s` split on `sep` into `T`, trimming and skipping empty items. The
/// collecting version of [`parse_sep`].
///
/// # Errors
///
/// Returns the first error from parsing an item as `T`.
pub fn read_sep_list_str<T>(s: &str, sep: &str) -> Result<Vec<T>, T::Err>
where
    T: FromStr,
{
    parse_sep(s, sep).collect()
}

/// Convenience wrapper over [`read_list_sep`] with a comma separator.
///
/// # Errors
///
/// Returns an error if the file can't be read, or if parsing an item as `T`
/// fails; parse errors are wrapped in a [`std::io::Error`] with `io::Error::other`.
pub fn read_comma_list<T>(path: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_list_sep(path, ",")
}

/// Parses the file as a grid of characters, one `T` per character. See
/// [`read_grid_str`].
///
/// # Errors
///
/// Returns an error if the file can't be read, or if the contents don't parse
/// as a grid; the [`ParseGridError`] is wrapped in a [`std::io::Error`] with
/// `io::Error::other`.
pub fn read_grid<T>(path: &str) -> IOResult<Grid<T>>
where
    T: FromChar,
    <T as FromChar>::Err: std::error::Error + Sync + Send + 'static,
{
    read_grid_str(&read_to_string(path)?).map_err(std::io::Error::other)
}

/// Parses a string as a grid of characters, one `T` per character: the same
/// as `s.parse::<Grid<T>>()`. Blank lines around the grid are skipped; see the
/// `FromStr` impl on [`Grid`] for the details.
///
/// # Errors
///
/// Returns a [`ParseGridError`]: [`Cell`](ParseGridError::Cell) with the
/// position and the error from [`FromChar::from_char`] for a character that
/// doesn't parse, or [`Ragged`](ParseGridError::Ragged) for a row that isn't
/// as long as the first.
pub fn read_grid_str<T>(s: &str) -> Result<Grid<T>, ParseGridError<T::Err>>
where
    T: FromChar,
    T::Err: std::error::Error,
{
    s.parse()
}

/// Parses the file split on blank lines into blocks, each parsed as `T`.
///
/// # Errors
///
/// Returns an error if the file can't be read, or if parsing a block as `T`
/// fails; parse errors are wrapped in a [`std::io::Error`] with `io::Error::other`.
pub fn read_blocks<T>(path: &str) -> IOResult<Vec<T>>
where
    T: FromStr,
    <T as FromStr>::Err: std::error::Error + Sync + Send + 'static,
{
    read_blocks_str(&read_to_string(path)?).map_err(std::io::Error::other)
}

/// Parses `s` split on blank lines into blocks, each parsed as `T`. The
/// collecting version of [`parse_blocks`].
///
/// # Errors
///
/// Returns the first error from parsing a block as `T`.
pub fn read_blocks_str<T>(s: &str) -> Result<Vec<T>, T::Err>
where
    T: FromStr,
{
    parse_blocks(s).collect()
}

#[cfg(test)]
mod tests {
    use std::num::ParseIntError;

    use super::*;
    use crate::{FromStr, ParseError};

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

    #[derive(Debug, Clone, Copy, PartialEq, Eq, crate::FromChar)]
    enum Cell {
        #[c = '.']
        Empty,
        #[c = '#']
        Wall,
    }

    #[test]
    fn parses_grid() {
        let g: Grid<Cell> = read_grid_str("#.\n.#\n").unwrap();
        assert_eq!(g.size(), crate::math::Vector([2, 2]));
        assert_eq!(*g.get(0, 0).unwrap(), Cell::Wall);
        assert_eq!(*g.get(0, 1).unwrap(), Cell::Empty);
        assert_eq!(*g.get(1, 0).unwrap(), Cell::Empty);
        assert_eq!(*g.get(1, 1).unwrap(), Cell::Wall);
    }

    #[test]
    fn parses_grid_of_plain_chars() {
        let g: Grid<char> = read_grid_str("ab\ncd\n").unwrap();
        assert_eq!(*g.get(0, 1).unwrap(), 'c');
    }

    #[test]
    fn parses_blocks() {
        let v: Vec<Segment> = read_blocks_str("p1=(1,1), p2=(2,2)\n\np1=(3,3), p2=(4,4)").unwrap();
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

    #[test]
    fn parse_lines_trims_and_skips_empty_lines() {
        let v: Vec<i32> = parse_lines("\n 1\n\n2 \n3\n\n")
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(v, [1, 2, 3]);
    }

    #[test]
    fn parse_lines_is_lazy() {
        // The bad line is never reached, so it never fails.
        let mut lines = parse_lines::<i32>("1\n2\nnot a number");
        assert_eq!(lines.next(), Some(Ok(1)));
        assert_eq!(lines.next(), Some(Ok(2)));
    }

    #[test]
    fn parse_lines_reports_each_error_in_place() {
        let results: Vec<_> = parse_lines::<i32>("1\nx\n3").collect();
        assert_eq!(results[0], Ok(1));
        assert!(results[1].is_err());
        assert_eq!(results[2], Ok(3));

        // Collecting into a `Result` stops at the first error instead.
        assert!(
            parse_lines::<i32>("1\nx\n3")
                .collect::<Result<Vec<_>, _>>()
                .is_err()
        );
    }

    #[test]
    fn parse_sep_without_allocating_a_list() {
        // An advent2026 day 6 line: a node, then its neighbours.
        let line = "5-7,6,2";
        let (node, neighbours) = line.split_once('-').unwrap();
        let node: u32 = node.parse().unwrap();

        let edges: Vec<(u32, u32)> = parse_sep(neighbours, ",")
            .map(|n: Result<u32, ParseIntError>| n.map(|n| (node, n)))
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(edges, [(5, 7), (5, 6), (5, 2)]);
    }

    #[test]
    fn parse_sep_skips_empty_items() {
        let v: Vec<u8> = parse_sep("1,,2, ,3,", ",")
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(v, [1, 2, 3]);
    }

    #[test]
    fn parse_blocks_yields_each_block() {
        let mut blocks = parse_blocks::<Segment>("p1=(1,1), p2=(2,2)\n\n\n\np1=(3,3), p2=(4,4)\n");
        assert_eq!(
            blocks.next(),
            Some(Ok(Segment {
                x1: 1,
                y1: 1,
                x2: 2,
                y2: 2
            }))
        );
        assert!(blocks.next().is_some_and(|block| block.is_ok()));
        assert_eq!(blocks.next(), None);
    }
}
