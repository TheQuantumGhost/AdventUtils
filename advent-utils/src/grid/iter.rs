use super::{Grid, Order};

/// The cells of one row, left to right: see [`Grid::iter_row`].
pub struct IterRow<'a, T, O: Order> {
    grid: &'a Grid<T, O>,
    row: usize,
    index: usize,
}

impl<'a, T, O: Order> IterRow<'a, T, O> {
    pub(super) const fn new(grid: &'a Grid<T, O>, row: usize) -> Self {
        Self {
            grid,
            row,
            index: 0,
        }
    }
}

impl<'a, T, O: Order> Iterator for IterRow<'a, T, O> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        let grid = self.grid;
        let index = grid.raw_index(self.row, self.index)?;
        self.index += 1;
        Some(&grid.data[index])
    }
}

/// The cells of one column, top to bottom: see [`Grid::iter_col`].
pub struct IterCol<'a, T, O: Order> {
    grid: &'a Grid<T, O>,
    col: usize,
    index: usize,
}

impl<'a, T, O: Order> IterCol<'a, T, O> {
    pub(super) const fn new(grid: &'a Grid<T, O>, col: usize) -> Self {
        Self {
            grid,
            col,
            index: 0,
        }
    }
}

impl<'a, T, O: Order> Iterator for IterCol<'a, T, O> {
    type Item = &'a T;
    fn next(&mut self) -> Option<Self::Item> {
        let grid = self.grid;
        let index = grid.raw_index(self.index, self.col)?;
        self.index += 1;
        Some(&grid.data[index])
    }
}

#[cfg(test)]
mod tests {
    use std::marker::PhantomData;

    use super::super::{ColMajor, Grid, Order, RowMajor};

    /// The 2 × 3 grid `abc/def` stored in order `O`.
    fn abc_def<O: Order>() -> Grid<char, O> {
        let data = if O::ROW_MAJOR {
            "abcdef".chars().collect()
        } else {
            "adbecf".chars().collect()
        };
        Grid {
            data,
            rows: 2,
            cols: 3,
            _order: PhantomData,
        }
    }

    fn check_rows_and_cols<O: Order>() {
        let g = abc_def::<O>();
        let row = |y| g.iter_row(y).collect::<String>();
        let col = |x| g.iter_col(x).collect::<String>();

        assert_eq!(row(0), "abc");
        assert_eq!(row(1), "def");
        assert_eq!(col(0), "ad");
        assert_eq!(col(1), "be");
        assert_eq!(col(2), "cf");
        // Out of range gives an empty iterator rather than other cells.
        assert_eq!(row(2), "");
        assert_eq!(col(3), "");
    }

    #[test]
    fn iter_row_and_col_row_major() {
        check_rows_and_cols::<RowMajor>();
    }

    #[test]
    fn iter_row_and_col_col_major() {
        check_rows_and_cols::<ColMajor>();
    }

    #[test]
    fn iterators_agree_with_indexing() {
        let g = abc_def::<ColMajor>();
        for (pos, &cell) in g.indexed_iter() {
            assert_eq!(g[pos], cell);
            assert_eq!(g.iter_row(*pos.y()).nth(*pos.x()), Some(&cell));
            assert_eq!(g.iter_col(*pos.x()).nth(*pos.y()), Some(&cell));
        }
    }
}
