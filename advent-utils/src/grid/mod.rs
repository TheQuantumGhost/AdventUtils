use std::marker::PhantomData;

use crate::math::{Vec2, Vector};

pub use crate::errors::ParseGridError;

mod iter;
mod order;
mod traits;

pub use iter::{IterCol, IterRow};
pub use order::{ColMajor, Order, RowMajor};

/// A rectangular grid of cells, such as a puzzle map.
///
/// # Positions
///
/// A position is `x` = column, `y` = row, with `(0, 0)` at the top left and
/// `y` growing downwards, the way the input is read. Positions are
/// [`Vec2<usize>`](Vec2), so `Vector([x, y])` builds one. A grid can also be
/// indexed by an `(x, y)` tuple, and [`get`](Grid::get) takes `x` then `y`.
///
/// Because `y` points down, the turns in [`math`](crate::math) are mirrored on
/// screen: [`rot90_cw`](Vec2::rot90_cw) turns counter-clockwise as the grid is
/// drawn, and [`rot90_ccw`](Vec2::rot90_ccw) clockwise.
///
/// # Panics
///
/// Indexing with `grid[pos]` panics if `pos` is outside the grid. Use
/// [`get`](Grid::get) to get an `Option` instead.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Grid<T, O: Order = RowMajor> {
    data: Vec<T>,
    rows: usize,
    cols: usize,
    _order: PhantomData<O>,
}

impl<T> Grid<T> {
    /// A grid of `cols` columns from its cells listed row by row.
    ///
    /// # Panics
    ///
    /// Panics if `cols` is 0, or if `vec`'s length isn't a multiple of `cols`.
    #[track_caller]
    pub fn from_vec(vec: Vec<T>, cols: usize) -> Self {
        assert!(cols != 0, "Grid::from_vec: `cols` must not be 0");
        assert!(
            vec.len().is_multiple_of(cols),
            "Grid::from_vec: {} cells don't split into rows of {cols}",
            vec.len(),
        );

        Self {
            rows: vec.len() / cols,
            data: vec,
            cols,
            _order: PhantomData::<RowMajor>,
        }
    }

    /// A grid of `rows` × `cols` cells, each a clone of `value`.
    pub fn init(rows: usize, cols: usize, value: T) -> Self
    where
        T: Clone,
    {
        Self {
            data: vec![value; rows * cols],
            rows,
            cols,
            _order: PhantomData::<RowMajor>,
        }
    }
    /// A grid of `rows` × `cols` cells, each the result of calling `f` once.
    pub fn init_with<F: FnMut() -> T>(rows: usize, cols: usize, mut f: F) -> Self {
        Self {
            data: (0..rows * cols).map(|_| f()).collect(),
            rows,
            cols,
            _order: PhantomData::<RowMajor>,
        }
    }
}

impl<T, O: Order> Grid<T, O> {
    /// The index into `data` of `(row, col)`, or `None` outside the grid.
    ///
    /// Both axes are checked before computing anything, so a huge `row` can't
    /// overflow `row * cols`, and a `col` past the end can't wrap into the
    /// next row.
    const fn raw_index(&self, row: usize, col: usize) -> Option<usize> {
        if row >= self.rows || col >= self.cols {
            return None;
        }
        Some(Self::storage_index(row, col, self.rows, self.cols))
    }
    /// Where `(row, col)` is stored in a `rows` × `cols` grid of order `O`,
    /// without bounds checks. The inverse of [`position`](Self::position).
    const fn storage_index(row: usize, col: usize, rows: usize, cols: usize) -> usize {
        if O::ROW_MAJOR {
            row * cols + col
        } else {
            col * rows + row
        }
    }
    /// The position (`x` = col, `y` = row) of the cell stored at `index` in a
    /// `rows` × `cols` grid of order `O`. The inverse of
    /// [`storage_index`](Self::storage_index).
    const fn position(index: usize, rows: usize, cols: usize) -> Vec2<usize> {
        let (x, y) = if O::ROW_MAJOR {
            (index % cols, index / cols)
        } else {
            (index / rows, index % rows)
        };
        Vector([x, y])
    }

    /// The index into `data` of `(row, col)`, for the `Index` impls.
    #[track_caller]
    fn index_or_panic(&self, row: usize, col: usize) -> usize {
        match self.raw_index(row, col) {
            Some(index) => index,
            None => panic!(
                "grid index out of bounds: row {row}, col {col}, but the grid has {} rows and {} cols",
                self.rows, self.cols,
            ),
        }
    }
}

impl<T, O: Order> Grid<T, O> {
    /// The number of rows, the height.
    pub const fn rows(&self) -> usize {
        self.rows
    }
    /// The number of columns, the width.
    pub const fn cols(&self) -> usize {
        self.cols
    }
    /// The width and height, as `Vector([cols, rows])`, like a position.
    pub fn size(&self) -> Vec2<usize> {
        (self.cols, self.rows).into()
    }

    /// The cell in column `x`, row `y`, or `None` outside the grid.
    ///
    /// Any integer type works, so a negative `isize` gives `None` rather than
    /// a panic: `grid.get(x - 1, y)` is safe at the left edge.
    pub fn get(&self, x: impl TryInto<usize>, y: impl TryInto<usize>) -> Option<&T> {
        let col = x.try_into().ok()?;
        let row = y.try_into().ok()?;
        let index = self.raw_index(row, col)?;
        self.data.get(index)
    }
    /// A mutable reference to the cell in column `x`, row `y`, or `None`
    /// outside the grid. See [`get`](Grid::get).
    pub fn get_mut(&mut self, x: impl TryInto<usize>, y: impl TryInto<usize>) -> Option<&mut T> {
        let col = x.try_into().ok()?;
        let row = y.try_into().ok()?;
        let index = self.raw_index(row, col)?;
        self.data.get_mut(index)
    }

    /// The cell at `pos`, or `None` outside the grid. Like
    /// [`get`](Grid::get), but with a position, as
    /// [`indexed_iter`](Grid::indexed_iter) yields them.
    pub fn get_at(&self, pos: Vec2<usize>) -> Option<&T> {
        let index = self.raw_index(*pos.y(), *pos.x())?;
        self.data.get(index)
    }
    /// A mutable reference to the cell at `pos`, or `None` outside the grid.
    /// See [`get_at`](Grid::get_at).
    pub fn get_at_mut(&mut self, pos: Vec2<usize>) -> Option<&mut T> {
        let index = self.raw_index(*pos.y(), *pos.x())?;
        self.data.get_mut(index)
    }

    /// The position `delta` away from `pos`, or `None` if it falls outside
    /// the grid, on any side.
    ///
    /// Moves on a grid without casting between `usize` and `isize`: pair it
    /// with [`Vec2::directions4`] or [`Vec2::directions8`] to visit neighbours.
    /// Only the result is checked, so `pos` itself may lie outside the grid.
    ///
    /// ```
    /// # use advent_utils::{Grid, math::{Vec2, Vector}};
    /// let grid = Grid::init(2, 3, '.');
    /// let corner = Vector([0, 0]);
    /// let inside: Vec<_> = Vec2::directions4()
    ///     .into_iter()
    ///     .filter_map(|d| grid.offset(corner, d))
    ///     .collect();
    /// assert_eq!(inside.len(), 2); // right and down; left and up fall off
    /// ```
    pub fn offset(&self, pos: Vec2<usize>, delta: Vec2<isize>) -> Option<Vec2<usize>> {
        let new_x = pos.x().checked_add_signed(*delta.x())?;
        let new_y = pos.y().checked_add_signed(*delta.y())?;
        (new_x < self.cols && new_y < self.rows).then_some(Vector([new_x, new_y]))
    }
    /// The cell `delta` away from `pos`, or `None` if that falls outside the
    /// grid. See [`offset`](Grid::offset).
    pub fn get_offset(&self, pos: Vec2<usize>, delta: Vec2<isize>) -> Option<&T> {
        let pos = self.offset(pos, delta)?;
        self.get_at(pos)
    }
    /// A mutable reference to the cell `delta` away from `pos`, or `None` if
    /// that falls outside the grid. See [`offset`](Grid::offset).
    pub fn get_offset_mut(&mut self, pos: Vec2<usize>, delta: Vec2<isize>) -> Option<&mut T> {
        let pos = self.offset(pos, delta)?;
        self.get_at_mut(pos)
    }

    /// The cells, in storage [`Order`].
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.data.iter()
    }
    /// The cells, mutably, in storage [`Order`].
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.data.iter_mut()
    }

    /// Each cell with its position, in storage [`Order`].
    pub fn indexed_iter(&self) -> impl Iterator<Item = (Vec2<usize>, &T)> {
        self.data
            .iter()
            .enumerate()
            .map(|(index, t)| (Self::position(index, self.rows, self.cols), t))
    }

    /// Each cell, mutably, with its position, in storage [`Order`].
    pub fn indexed_iter_mut(&mut self) -> impl Iterator<Item = (Vec2<usize>, &mut T)> {
        self.data
            .iter_mut()
            .enumerate()
            .map(|(index, t)| (Self::position(index, self.rows, self.cols), t))
    }

    /// A grid of the same shape, with `f` applied to each cell.
    pub fn map<F: Fn(T) -> U, U>(self, f: F) -> Grid<U, O> {
        Grid {
            data: self.data.into_iter().map(f).collect(),
            rows: self.rows,
            cols: self.cols,
            _order: PhantomData::<O>,
        }
    }

    /// A grid of the same shape, with `f` applied to a reference to each
    /// cell, leaving `self` as it is.
    pub fn map_ref<F: Fn(&T) -> U, U>(&self, f: F) -> Grid<U, O> {
        Grid {
            data: self.data.iter().map(f).collect(),
            rows: self.rows,
            cols: self.cols,
            _order: PhantomData::<O>,
        }
    }

    /// The cells of row `y`, left to right. Works in either [`Order`]; on a
    /// [`RowMajor`] grid, [`row`](Grid::row) gives the same cells as a slice.
    pub const fn iter_row(&self, y: usize) -> IterRow<'_, T, O> {
        IterRow::new(self, y)
    }
    /// The cells of column `x`, top to bottom. Works in either [`Order`]; on a
    /// [`ColMajor`] grid, [`col`](Grid::col) gives the same cells as a slice.
    pub const fn iter_col(&self, x: usize) -> IterCol<'_, T, O> {
        IterCol::new(self, x)
    }

    /// The cells as a `Vec`, in storage [`Order`].
    pub fn into_vec(self) -> Vec<T> {
        self.data
    }

    /// The grid flipped over its main diagonal: the cell at `(x, y)` moves to
    /// `(y, x)`, and a `rows` × `cols` grid becomes `cols` × `rows`.
    ///
    /// This is O(1): the cells stay where they are in memory and only the
    /// [`Order`] changes, which changes the type. Use
    /// [`into_order`](Grid::into_order) to get back to the original order, for
    /// example to assign the result to the same variable.
    pub fn transpose(self) -> Grid<T, O::Transposed> {
        Grid {
            data: self.data,
            rows: self.cols,
            cols: self.rows,
            _order: PhantomData::<O::Transposed>,
        }
    }

    /// The same grid stored in order `P`: every cell keeps its position, only
    /// the layout in memory changes.
    ///
    /// Free when `P` is already the order; otherwise it moves every cell once,
    /// in O(n), without needing `T: Clone`.
    ///
    /// ```
    /// # use advent_utils::{Grid, grid::{ColMajor, RowMajor}};
    /// let grid = Grid::from_vec(vec![1, 2, 3, 4, 5, 6], 3);
    /// let by_cols = grid.clone().into_order::<ColMajor>();
    /// assert_eq!(by_cols.col(0), [1, 4]);
    /// assert_eq!(by_cols.into_order::<RowMajor>(), grid);
    /// ```
    pub fn into_order<P: Order>(self) -> Grid<T, P> {
        if P::ROW_MAJOR == O::ROW_MAJOR {
            Grid {
                data: self.data,
                rows: self.rows,
                cols: self.cols,
                _order: PhantomData::<P>,
            }
        } else {
            let (rows, cols) = (self.rows, self.cols);
            let mut old_data: Vec<Option<T>> = self.data.into_iter().map(Some).collect();
            // Walk the new layout in storage order, taking each cell from where
            // the old layout keeps it.
            let new_data = (0..old_data.len())
                .map(|new_index| {
                    let Vector([col, row]) = Grid::<T, P>::position(new_index, rows, cols);
                    let old_index = Self::storage_index(row, col, rows, cols);
                    old_data[old_index]
                        .take()
                        .unwrap_or_else(|| unreachable!("each cell is moved exactly once"))
                })
                .collect();

            Grid {
                data: new_data,
                rows,
                cols,
                _order: PhantomData::<P>,
            }
        }
    }

    /// The grid turned a quarter turn clockwise as drawn (with `y` pointing
    /// down): the left column becomes the top row, and a `rows` × `cols` grid
    /// becomes `cols` × `rows`.
    ///
    /// On screen this is the opposite of [`Vec2::rot90_cw`], which assumes
    /// `y` points up. A [`transpose`](Grid::transpose) then
    /// [`flip_x`](Grid::flip_x), then [`into_order`](Grid::into_order) to keep
    /// the type, so it can be assigned back in a loop. O(n).
    pub fn rotate_90cw(self) -> Self {
        self.transpose().flip_x().into_order()
    }
    /// The grid turned a quarter turn counter-clockwise as drawn (with `y`
    /// pointing down): the right column becomes the top row. See
    /// [`rotate_90cw`](Grid::rotate_90cw); this one is a transpose then
    /// [`flip_y`](Grid::flip_y). O(n).
    pub fn rotate_90ccw(self) -> Self {
        self.transpose().flip_y().into_order()
    }
    /// The grid turned upside down: the cell at `(x, y)` moves to
    /// `(cols - 1 - x, rows - 1 - y)`. The same as
    /// [`flip_x`](Grid::flip_x) and [`flip_y`](Grid::flip_y) together, but a
    /// single reverse in either [`Order`]. O(n).
    pub fn rotate_180(mut self) -> Self {
        self.data.reverse();
        self
    }

    /// The grid mirrored left to right: the cell at `(x, y)` moves to
    /// `(cols - 1 - x, y)`, so each row reads backwards. O(n), in place.
    pub fn flip_x(mut self) -> Self {
        if !O::ROW_MAJOR {
            self.data.reverse();
        }
        self.reverse_lines();
        self
    }
    /// The grid mirrored top to bottom: the cell at `(x, y)` moves to
    /// `(x, rows - 1 - y)`, so the rows come in reverse order. O(n), in place.
    pub fn flip_y(mut self) -> Self {
        if O::ROW_MAJOR {
            self.data.reverse();
        }
        self.reverse_lines();
        self
    }

    /// Reverses each contiguous line: each row of a [`RowMajor`] grid, each
    /// column of a [`ColMajor`] one.
    fn reverse_lines(&mut self) {
        if self.data.is_empty() {
            return;
        }

        let chunk_size = if O::ROW_MAJOR { self.cols } else { self.rows };

        self.data
            .chunks_exact_mut(chunk_size)
            .for_each(<[T]>::reverse);
    }
}

impl<T> Grid<T, RowMajor> {
    /// Row `y`, left to right, as a slice.
    ///
    /// # Panics
    ///
    /// Panics if `y` is not less than [`rows`](Grid::rows).
    #[track_caller]
    pub fn row(&self, y: usize) -> &[T] {
        assert!(
            y < self.rows,
            "grid row {y} out of bounds: the grid has {} rows",
            self.rows,
        );
        &self.data[y * self.cols..(y + 1) * self.cols]
    }

    /// Each row, top to bottom, as a slice. A grid with rows but no columns
    /// yields that many empty slices.
    pub fn rows_iter(&self) -> impl Iterator<Item = &[T]> {
        (0..self.rows).map(|y| self.row(y))
    }
}

impl<T> Grid<T, ColMajor> {
    /// Column `x`, top to bottom, as a slice.
    ///
    /// # Panics
    ///
    /// Panics if `x` is not less than [`cols`](Grid::cols).
    #[track_caller]
    pub fn col(&self, x: usize) -> &[T] {
        assert!(
            x < self.cols,
            "grid column {x} out of bounds: the grid has {} cols",
            self.cols,
        );
        &self.data[x * self.rows..(x + 1) * self.rows]
    }

    /// Each column, left to right, as a slice. A grid with columns but no
    /// rows yields that many empty slices.
    pub fn cols_iter(&self) -> impl Iterator<Item = &[T]> {
        (0..self.cols).map(|x| self.col(x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `abc/def`: 2 rows × 3 cols, stored row by row.
    fn abc_def() -> Grid<char> {
        Grid::from_vec("abcdef".chars().collect(), 3)
    }

    #[test]
    fn transpose_swaps_axes() {
        let t = abc_def().transpose();
        assert_eq!((t.rows(), t.cols()), (3, 2));
        assert_eq!(t.to_string(), "ad\nbe\ncf");
        for (pos, &cell) in abc_def().indexed_iter() {
            assert_eq!(t[Vector([*pos.y(), *pos.x()])], cell);
        }
    }

    #[test]
    fn transpose_twice_is_the_original() {
        assert_eq!(abc_def().transpose().transpose(), abc_def());
    }

    #[test]
    fn into_order_keeps_every_position() {
        let by_cols = abc_def().into_order::<ColMajor>();
        assert_eq!(by_cols.data, "adbecf".chars().collect::<Vec<_>>());
        assert_eq!(by_cols.col(1), ['b', 'e']);
        for (pos, &cell) in abc_def().indexed_iter() {
            assert_eq!(by_cols[pos], cell);
        }
        assert_eq!(by_cols.into_order::<RowMajor>(), abc_def());
    }

    #[test]
    fn into_order_to_the_same_order_changes_nothing() {
        assert_eq!(abc_def().into_order::<RowMajor>(), abc_def());
    }

    #[test]
    fn rotating_in_a_loop_keeps_the_type() {
        // A transpose then back to row-major: the loop variable keeps its type.
        let mut grid = abc_def();
        for _ in 0..2 {
            grid = grid.transpose().into_order();
        }
        assert_eq!(grid, abc_def());
    }

    #[test]
    fn into_order_does_not_need_clone() {
        #[derive(Debug, PartialEq)]
        struct NoClone(u8);

        let grid = Grid::from_vec((0..6).map(NoClone).collect(), 2);
        let by_cols = grid.into_order::<ColMajor>();
        assert_eq!(by_cols[(1, 2)], NoClone(5));
        assert_eq!(
            by_cols.into_vec().iter().map(|c| c.0).collect::<Vec<_>>(),
            [0, 2, 4, 1, 3, 5]
        );
    }

    #[test]
    fn into_order_of_an_empty_grid() {
        let empty = Grid::<u8>::init(0, 0, 0).into_order::<ColMajor>();
        assert_eq!((empty.rows(), empty.cols()), (0, 0));
    }

    /// Flips and rotations of `abc/def` in order `O`, compared as drawn with
    /// `to_string()` so both orders share the expected strings.
    fn check_flips_and_rotations<O: Order>(grid: Grid<char, O>) {
        let drawn = |g: Grid<char, O>| g.to_string();

        assert_eq!(drawn(grid.clone().flip_x()), "cba\nfed");
        assert_eq!(drawn(grid.clone().flip_y()), "def\nabc");
        assert_eq!(drawn(grid.clone().rotate_180()), "fed\ncba");
        // On screen, with y pointing down.
        assert_eq!(drawn(grid.clone().rotate_90cw()), "da\neb\nfc");
        assert_eq!(drawn(grid.clone().rotate_90ccw()), "cf\nbe\nad");

        let rotated = grid.clone().rotate_90cw();
        assert_eq!((rotated.rows(), rotated.cols()), (3, 2));

        assert_eq!(grid.clone().flip_x().flip_x(), grid);
        assert_eq!(grid.clone().flip_y().flip_y(), grid);
        assert_eq!(grid.clone().flip_x().flip_y(), grid.clone().rotate_180());
        assert_eq!(grid.clone().rotate_90cw().rotate_90ccw(), grid);
        let mut turned = grid.clone();
        for _ in 0..4 {
            turned = turned.rotate_90cw();
        }
        assert_eq!(turned, grid);
    }

    #[test]
    fn flips_and_rotations_row_major() {
        check_flips_and_rotations(abc_def());
    }

    #[test]
    fn flips_and_rotations_col_major() {
        check_flips_and_rotations(abc_def().into_order::<ColMajor>());
    }

    #[test]
    fn flips_move_each_cell_to_its_mirror_position() {
        let grid = abc_def();
        let (w, h) = (grid.cols(), grid.rows());
        let by_x = grid.clone().flip_x();
        let by_y = grid.clone().flip_y();
        for (pos, &cell) in grid.indexed_iter() {
            let Vector([x, y]) = pos;
            assert_eq!(by_x[Vector([w - 1 - x, y])], cell);
            assert_eq!(by_y[Vector([x, h - 1 - y])], cell);
        }
    }

    #[test]
    fn flips_and_rotations_of_empty_grids() {
        let empty = Grid::<u8>::default();
        assert_eq!(empty.clone().flip_x().flip_y().rotate_90cw(), empty);

        // 2 rows × 0 cols: no cells, but a shape that rotation must swap.
        let flat = Grid::init(2, 0, 0u8).flip_x().flip_y().rotate_90cw();
        assert_eq!((flat.rows(), flat.cols()), (0, 2));
    }

    #[test]
    fn get_at_matches_indexing_in_both_orders() {
        let by_rows = abc_def();
        let by_cols = abc_def().into_order::<ColMajor>();
        for (pos, cell) in by_rows.indexed_iter() {
            assert_eq!(by_rows.get_at(pos), Some(cell));
            assert_eq!(by_cols.get_at(pos), Some(cell));
        }
        assert_eq!(by_rows.get_at(Vector([3, 0])), None);
        assert_eq!(by_cols.get_at(Vector([0, 2])), None);
    }

    #[test]
    fn offset_stops_at_every_edge() {
        let grid = abc_def(); // 3 cols × 2 rows
        let at = |x, y| Vector([x, y]);
        let by = |dx, dy| Vector([dx, dy]);

        assert_eq!(grid.offset(at(0, 0), by(-1, 0)), None); // left
        assert_eq!(grid.offset(at(0, 0), by(0, -1)), None); // top
        assert_eq!(grid.offset(at(2, 1), by(1, 0)), None); // right
        assert_eq!(grid.offset(at(2, 1), by(0, 1)), None); // bottom
        assert_eq!(grid.offset(at(1, 0), by(1, 1)), Some(at(2, 1)));
        assert_eq!(grid.offset(at(2, 1), by(-2, -1)), Some(at(0, 0)));
        assert_eq!(grid.offset(at(0, 0), by(isize::MIN, 0)), None);
        assert_eq!(grid.offset(at(usize::MAX, 0), by(1, 0)), None);
    }

    #[test]
    fn get_offset_reads_and_writes_neighbours() {
        let mut grid = abc_def();
        let e = Vector([1, 1]);
        let around: String = Vec2::directions8()
            .into_iter()
            .filter_map(|d| grid.get_offset(e, d))
            .collect();
        // From `e` on the bottom row, only the 5 neighbours above and beside it.
        assert_eq!(around.len(), 5);
        assert_eq!(grid.get_offset(e, Vector([0, -1])), Some(&'b'));

        *grid.get_offset_mut(e, Vector([1, 0])).unwrap() = 'F';
        assert_eq!(grid.to_string(), "abc\ndeF");
        assert_eq!(grid.get_offset_mut(e, Vector([0, 1])), None);
    }
}
