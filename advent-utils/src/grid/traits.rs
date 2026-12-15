use std::{
    error::Error,
    fmt::{self, Write},
    marker::PhantomData,
    ops,
    str::FromStr,
};

use crate::{FromChar, math::Vec2};

use super::{Grid, Order, ParseGridError, RowMajor};

impl<T, O: Order> ops::Index<Vec2<usize>> for Grid<T, O> {
    type Output = T;
    #[track_caller]
    fn index(&self, index: Vec2<usize>) -> &Self::Output {
        let index = self.index_or_panic(*index.y(), *index.x());
        &self.data[index]
    }
}
impl<T, O: Order> ops::IndexMut<Vec2<usize>> for Grid<T, O> {
    #[track_caller]
    fn index_mut(&mut self, index: Vec2<usize>) -> &mut Self::Output {
        let index = self.index_or_panic(*index.y(), *index.x());
        &mut self.data[index]
    }
}
impl<T, O: Order> ops::Index<(usize, usize)> for Grid<T, O> {
    type Output = T;
    #[track_caller]
    fn index(&self, (col, row): (usize, usize)) -> &Self::Output {
        let index = self.index_or_panic(row, col);
        &self.data[index]
    }
}
impl<T, O: Order> ops::IndexMut<(usize, usize)> for Grid<T, O> {
    #[track_caller]
    fn index_mut(&mut self, (col, row): (usize, usize)) -> &mut Self::Output {
        let index = self.index_or_panic(row, col);
        &mut self.data[index]
    }
}

impl<T, O: Order> IntoIterator for Grid<T, O> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;
    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter()
    }
}
impl<'a, T, O: Order> IntoIterator for &'a Grid<T, O> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.data.iter()
    }
}
impl<'a, T, O: Order> IntoIterator for &'a mut Grid<T, O> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.data.iter_mut()
    }
}

/// An empty grid, 0 rows × 0 cols. Written by hand: a derive would require
/// `T: Default` (and `O: Default`), which an empty grid doesn't need.
impl<T, O: Order> Default for Grid<T, O> {
    fn default() -> Self {
        Self {
            data: Vec::new(),
            rows: 0,
            cols: 0,
            _order: PhantomData,
        }
    }
}

/// Prints the grid row by row, whatever its [`Order`], one line per row with
/// no newline after the last.
///
/// If every cell prints as at most one character, the cells are written side
/// by side, so a `Grid<char>` prints back as the puzzle input. Otherwise the
/// cells are separated by a space and padded so each column lines up, as wide
/// as its widest cell:
///
/// ```
/// # use advent_utils::Grid;
/// let grid = Grid::from_vec(vec![1, 20, 3, 400, 5, 60], 3);
/// assert_eq!(grid.to_string(), "  1 20  3\n400  5 60");
/// assert_eq!(format!("{grid:<}"), "1   20 3\n400 5  60");
/// ```
///
/// Cells are right-aligned unless the format asks for `<` (left) or `^`
/// (centre), and padded with the format's fill character, a space by default:
/// `format!("{grid:0>}")` pads numbers with zeros. Widths count `char`s, so
/// wide characters such as emoji can still throw the columns off.
impl<T: fmt::Display, O: Order> fmt::Display for Grid<T, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_layout(f, ToString::to_string)
    }
}

/// A header line with the shape and [`Order`], then the cells in the same
/// layout as [`Display`](fmt::Display), each printed with `{:?}`:
///
/// ```
/// # use advent_utils::Grid;
/// let grid = Grid::from_vec("#..#".chars().collect(), 2);
/// assert_eq!(format!("{grid:?}"), "Grid(rows: 2, cols: 2, RowMajor)\n'#' '.'\n'.' '#'");
/// ```
///
/// The header keeps empty grids and grids of empty rows readable, which matters
/// in `assert_eq!` failures. Cells are never printed with `{:#?}`, even inside
/// `{:#?}`, because multi-line cells would break the columns.
impl<T: fmt::Debug, O: Order> fmt::Debug for Grid<T, O> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let order = if O::ROW_MAJOR { "RowMajor" } else { "ColMajor" };
        write!(f, "Grid(rows: {}, cols: {}, {order})", self.rows, self.cols)?;
        if self.rows > 0 {
            f.write_char('\n')?;
        }
        self.write_layout(f, |cell| format!("{cell:?}"))
    }
}

impl<T, O: Order> Grid<T, O> {
    /// Writes the cells row by row, each turned into text by `show`: side by
    /// side if every cell is at most one character, otherwise spaced out and
    /// padded per column. See the [`Display`](fmt::Display) impl.
    fn write_layout(&self, f: &mut fmt::Formatter<'_>, show: impl Fn(&T) -> String) -> fmt::Result {
        let cells: Vec<Vec<String>> = (0..self.rows)
            .map(|y| self.iter_row(y).map(&show).collect())
            .collect();
        let width = |cell: &str| cell.chars().count();

        let mut widths = vec![0; self.cols];
        for row in &cells {
            for (column_width, cell) in widths.iter_mut().zip(row) {
                *column_width = (*column_width).max(width(cell));
            }
        }
        let aligned = widths.iter().any(|&w| w > 1);

        let fill = f.fill();
        let pad = |f: &mut fmt::Formatter<'_>, n: usize| -> fmt::Result {
            (0..n).try_for_each(|_| f.write_char(fill))
        };

        for (y, row) in cells.iter().enumerate() {
            if y > 0 {
                f.write_char('\n')?;
            }
            for (x, cell) in row.iter().enumerate() {
                if !aligned {
                    f.write_str(cell)?;
                    continue;
                }
                if x > 0 {
                    f.write_char(' ')?;
                }
                let missing = widths[x] - width(cell);
                // Don't pad after the last cell of a row: no trailing spaces.
                let last = x + 1 == row.len();
                let (before, after) = match f.align() {
                    Some(fmt::Alignment::Left) => (0, missing),
                    Some(fmt::Alignment::Center) => (missing / 2, missing - missing / 2),
                    _ => (missing, 0),
                };
                pad(f, before)?;
                f.write_str(cell)?;
                if !last {
                    pad(f, after)?;
                }
            }
        }
        Ok(())
    }
}

/// Parses a grid with one cell per character, one row per line, using
/// [`FromChar`]. The grid is [`RowMajor`], as the text is.
///
/// - Blank lines (empty or only whitespace) before and after the grid are
///   skipped. The other lines are kept whole, because a space can be a cell.
/// - Every row must be as long as the first, counted in `char`s. A blank line
///   inside the grid is a row of length 0, so two grids separated by a blank
///   line are an error rather than one grid.
/// - An input with no rows gives an empty grid.
///
/// ```
/// # use advent_utils::Grid;
/// let grid: Grid<char> = "\n#.#\n..#\n".parse().unwrap();
/// assert_eq!((grid.cols(), grid.rows()), (3, 2));
/// assert_eq!(grid.to_string(), "#.#\n..#");
/// ```
///
/// # Errors
///
/// [`ParseGridError::Ragged`] for a row of the wrong length, and
/// [`ParseGridError::Cell`] for a character that [`FromChar::from_char`]
/// rejects, with its position. Each row's length is checked before its cells
/// are parsed.
impl<T: FromChar> FromStr for Grid<T, RowMajor>
where
    T::Err: Error,
{
    type Err = ParseGridError<T::Err>;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let is_blank = |line: &str| line.trim().is_empty();
        let lines: Vec<&str> = s.lines().collect();
        let first = lines.iter().position(|line| !is_blank(line));
        let last = lines.iter().rposition(|line| !is_blank(line));
        let lines = match (first, last) {
            (Some(first), Some(last)) => &lines[first..=last],
            _ => &[][..],
        };

        let cols = lines.first().map_or(0, |line| line.chars().count());
        let mut data = Vec::with_capacity(lines.len() * cols);

        for (row, line) in lines.iter().enumerate() {
            let found = line.chars().count();
            if found != cols {
                return Err(ParseGridError::Ragged {
                    row,
                    expected: cols,
                    found,
                });
            }
            for (col, c) in line.chars().enumerate() {
                let cell =
                    T::from_char(c).map_err(|error| ParseGridError::Cell { row, col, error })?;
                data.push(cell);
            }
        }

        Ok(Self {
            data,
            rows: lines.len(),
            cols,
            _order: PhantomData,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::marker::PhantomData;

    use std::error::Error;

    use super::super::{ColMajor, Grid, ParseGridError};
    use crate::{FromChar, ParseError};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, FromChar)]
    enum Tile {
        #[c = '.']
        Open,
        #[c = '#']
        Wall,
    }

    #[test]
    fn parses_and_prints_back() {
        let input = "#..\n.#.\n..#";
        let grid: Grid<char> = input.parse().unwrap();
        assert_eq!((grid.cols(), grid.rows()), (3, 3));
        assert_eq!(grid.to_string(), input);

        let tiles: Grid<Tile> = input.parse().unwrap();
        assert_eq!(tiles[(1, 0)], Tile::Open);
        assert_eq!(tiles[(2, 2)], Tile::Wall);
    }

    #[test]
    fn non_square_input_keeps_its_axes() {
        let grid: Grid<char> = "abc\ndef".parse().unwrap();
        assert_eq!((grid.cols(), grid.rows()), (3, 2));
        assert_eq!(grid[(2, 0)], 'c');
        assert_eq!(grid[(0, 1)], 'd');
    }

    #[test]
    fn blank_lines_around_the_grid_are_skipped() {
        let grid: Grid<char> = "\n   \n#.\n.#\n\n  \n".parse().unwrap();
        assert_eq!(grid.to_string(), "#.\n.#");
        // Windows line endings too.
        let grid: Grid<char> = "#.\r\n.#\r\n".parse().unwrap();
        assert_eq!(grid.to_string(), "#.\n.#");
    }

    #[test]
    fn spaces_inside_the_grid_are_cells() {
        let grid: Grid<char> = "  #\n# #".parse().unwrap();
        assert_eq!(grid[(0, 0)], ' ');
        assert_eq!(grid[(1, 1)], ' ');
    }

    #[test]
    fn a_blank_line_inside_is_a_ragged_row() {
        let err = "##\n\n##".parse::<Grid<char>>().unwrap_err();
        assert_eq!(
            err,
            ParseGridError::Ragged {
                row: 1,
                expected: 2,
                found: 0
            }
        );
    }

    #[test]
    fn ragged_rows_are_reported_before_their_cells() {
        let err = "...\n..x.".parse::<Grid<Tile>>().unwrap_err();
        assert_eq!(
            err,
            ParseGridError::Ragged {
                row: 1,
                expected: 3,
                found: 4
            }
        );
        assert_eq!(
            err.to_string(),
            "row 1 has a different length, expected 3 and got 4"
        );
    }

    #[test]
    fn a_bad_cell_reports_its_position_and_source() {
        let err = "\n...\n.?.".parse::<Grid<Tile>>().unwrap_err();
        assert_eq!(
            err,
            ParseGridError::Cell {
                row: 1,
                col: 1,
                error: ParseError::WrongChar('?')
            }
        );
        assert!(err.to_string().starts_with("error parsing cell (1, 1): "));
        assert_eq!(
            err.source().map(ToString::to_string),
            Some(ParseError::WrongChar('?').to_string())
        );
    }

    #[test]
    fn widths_count_chars_not_bytes() {
        let grid: Grid<char> = "é█\nab".parse().unwrap();
        assert_eq!((grid.cols(), grid.rows()), (2, 2));
        assert_eq!(grid[(1, 0)], '█');
    }

    #[test]
    fn empty_input_is_an_empty_grid() {
        for input in ["", "\n\n", "   \n"] {
            let grid: Grid<char> = input.parse().unwrap();
            assert_eq!((grid.cols(), grid.rows()), (0, 0), "{input:?}");
        }
    }

    #[test]
    fn single_char_cells_print_back_as_the_input() {
        let grid = Grid::from_vec("#..#.#".chars().collect(), 3);
        assert_eq!(grid.to_string(), "#..\n#.#");
    }

    #[test]
    fn wider_cells_line_up_by_column() {
        let grid = Grid::from_vec(vec![1, 20, 3, 400, 5, 60], 3);
        assert_eq!(grid.to_string(), "  1 20  3\n400  5 60");
        assert_eq!(format!("{grid:<}"), "1   20 3\n400 5  60");
        assert_eq!(format!("{grid:^}"), " 1  20 3\n400 5  60");
        assert_eq!(format!("{grid:0>}"), "001 20 03\n400 05 60");
    }

    #[test]
    fn one_wide_cell_switches_the_whole_grid_to_columns() {
        // Each column is only as wide as its own widest cell, so the first
        // column stays one character wide, but cells are still spaced out.
        let grid = Grid::from_vec(vec![1, 2, 3, 10], 2);
        assert_eq!(grid.to_string(), "1  2\n3 10");
    }

    #[test]
    fn col_major_prints_row_by_row() {
        // `abc/def` stored column by column.
        let grid: Grid<char, ColMajor> = Grid {
            data: "adbecf".chars().collect(),
            rows: 2,
            cols: 3,
            _order: PhantomData,
        };
        assert_eq!(grid.to_string(), "abc\ndef");
    }

    #[test]
    fn debug_has_a_header_and_quoted_cells() {
        let grid = Grid::from_vec(vec!["a", "bc", "def", "g"], 2);
        assert_eq!(
            format!("{grid:?}"),
            "Grid(rows: 2, cols: 2, RowMajor)\n  \"a\" \"bc\"\n\"def\"  \"g\""
        );
        assert_eq!(
            format!("{:?}", Grid::<u8>::init(0, 0, 0)),
            "Grid(rows: 0, cols: 0, RowMajor)"
        );
    }

    #[test]
    fn debug_of_col_major_names_its_order() {
        let grid: Grid<u8, ColMajor> = Grid {
            data: vec![1, 3, 2, 4],
            rows: 2,
            cols: 2,
            _order: PhantomData,
        };
        assert_eq!(
            format!("{grid:?}"),
            "Grid(rows: 2, cols: 2, ColMajor)\n12\n34"
        );
    }

    #[test]
    fn default_is_empty_and_needs_no_default_cells() {
        struct NoDefault;

        let grid: Grid<NoDefault> = Grid::default();
        assert_eq!((grid.rows(), grid.cols()), (0, 0));
        assert_eq!(grid.iter().count(), 0);
        assert_eq!(Grid::<char, ColMajor>::default().to_string(), "");
    }

    #[test]
    fn empty_grids_print_nothing_but_their_rows() {
        assert_eq!(Grid::<char>::init(0, 0, '.').to_string(), "");
        assert_eq!(Grid::<char>::init(2, 0, '.').to_string(), "\n");
    }
}
