use std::{fmt, iter, mem, ops, str::FromStr};

use super::traits::{ConstZero, Num, Signed, Zero};

/// A vector with `N` numeric components, such as a position or an offset.
///
/// The components are the public array, so `Vector([x, y])` builds one and
/// `let Vector([x, y]) = v;` takes it apart.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Vector<T: Num, const N: usize>(pub [T; N]);

/// A two-dimensional [`Vector`].
pub type Vec2<T> = Vector<T, 2>;
/// A three-dimensional [`Vector`].
pub type Vec3<T> = Vector<T, 3>;

impl<T: Num> Vector<T, 3> {
    /// The first component.
    #[inline]
    pub const fn x(&self) -> &T {
        &self.0[0]
    }
    /// The second component.
    #[inline]
    pub const fn y(&self) -> &T {
        &self.0[1]
    }
    /// The third component.
    #[inline]
    pub const fn z(&self) -> &T {
        &self.0[2]
    }

    /// The cross product: a vector perpendicular to both `self` and `rhs`,
    /// following the right-hand rule, whose length is the area of the
    /// parallelogram they span.
    ///
    /// It's zero when the two are parallel, and `a.cross(b) == -b.cross(a)`.
    /// Requires [`Signed`] components: on unsigned ones most inputs would
    /// underflow.
    pub fn cross(self, rhs: Self) -> Self
    where
        T: Signed + Clone,
    {
        let Vector([x1, y1, z1]) = self;
        let Vector([x2, y2, z2]) = rhs;
        let x = y1.clone() * z2.clone() - z1.clone() * y2.clone();
        let y = z1 * x2.clone() - x1.clone() * z2;
        let z = x1 * y2 - y1 * x2;
        Vector([x, y, z])
    }

    /// The 6 unit steps along the axes: `+x`, `-x`, `+y`, `-y`, `+z`, `-z`.
    ///
    /// Each step is next to its opposite, so `d[i ^ 1] == -d[i]`. Unlike
    /// [`directions4`](Vector::directions4), they aren't in a turning order:
    /// 3D has no natural one.
    pub fn directions6() -> [Self; 6]
    where
        T: Signed,
    {
        let (o, i) = (T::zero, T::one);

        [
            Self([i(), o(), o()]),
            Self([-i(), o(), o()]),
            Self([o(), i(), o()]),
            Self([o(), -i(), o()]),
            Self([o(), o(), i()]),
            Self([o(), o(), -i()]),
        ]
    }

    /// The 26 steps to the cells around a cube, diagonals included: every
    /// offset with components in `{-1, 0, 1}` except zero.
    ///
    /// They're in lexicographic `(x, y, z)` order, from `(-1, -1, -1)` to
    /// `(1, 1, 1)`.
    pub fn directions26() -> [Self; 26]
    where
        T: Signed,
    {
        let d = |d| match d {
            0 => -T::one(),
            1 => T::zero(),
            _ => T::one(),
        };

        std::array::from_fn(|i| {
            let k = if i < 13 { i } else { i + 1 };
            let x = k / 9;
            let y = k / 3 % 3;
            let z = k % 3;

            Vector([d(x), d(y), d(z)])
        })
    }

    /// The 6 points one step away along the axes, in the order of
    /// [`directions6`](Self::directions6).
    ///
    /// Works as the `successors` of a [search](crate::graph::search) over
    /// unbounded space; filter it to stay inside a region.
    pub fn neighbours6(self) -> [Self; 6]
    where
        T: Signed + Clone,
    {
        Self::directions6().map(|d| self.clone() + d)
    }

    /// The 26 points around this one, diagonals included, in the order of
    /// [`directions26`](Self::directions26).
    pub fn neighbours26(self) -> [Self; 26]
    where
        T: Signed + Clone,
    {
        Self::directions26().map(|d| self.clone() + d)
    }
}

impl<T: Num> Vector<T, 2> {
    /// The first component.
    #[inline]
    pub const fn x(&self) -> &T {
        &self.0[0]
    }
    /// The second component.
    #[inline]
    pub const fn y(&self) -> &T {
        &self.0[1]
    }

    /// Quarter turn clockwise, with y pointing up: `(x, y) -> (y, -x)`.
    pub fn rot90_cw(self) -> Self
    where
        T: Signed,
    {
        let Vector([x, y]) = self;
        Vector([y, -x])
    }

    /// Quarter turn counter-clockwise, with y pointing up: `(x, y) -> (-y, x)`.
    pub fn rot90_ccw(self) -> Self
    where
        T: Signed,
    {
        let Vector([x, y]) = self;
        Vector([-y, x])
    }

    /// The vector under each of the 8 rotations and reflections, in the order of
    /// [`Orientation::ALL`].
    pub fn orientations(self) -> [Self; 8]
    where
        T: Signed + Clone,
    {
        Orientation::ALL.map(|o| o.apply(self.clone()))
    }

    /// The 4 unit steps along the axes, counter-clockwise from `+x` with y
    /// pointing up: `(1, 0)`, `(0, 1)`, `(-1, 0)`, `(0, -1)`.
    ///
    /// When y points down, as on a grid, the same order is clockwise on screen.
    pub fn directions4() -> [Self; 4]
    where
        T: Signed,
    {
        let (o, i) = (T::zero, T::one);
        [
            Vector([i(), o()]),
            Vector([o(), i()]),
            Vector([-i(), o()]),
            Vector([o(), -i()]),
        ]
    }

    /// The 8 unit steps including diagonals, counter-clockwise from `+x` with y
    /// pointing up: `(1, 0)`, `(1, 1)`, `(0, 1)`, `(-1, 1)`, and so on.
    ///
    /// When y points down, as on a grid, the same order is clockwise on screen.
    pub fn directions8() -> [Self; 8]
    where
        T: Signed,
    {
        let (o, i) = (T::zero, T::one);
        [
            Vector([i(), o()]),
            Vector([i(), i()]),
            Vector([o(), i()]),
            Vector([-i(), i()]),
            Vector([-i(), o()]),
            Vector([-i(), -i()]),
            Vector([o(), -i()]),
            Vector([i(), -i()]),
        ]
    }

    /// The 4 points one step away along the axes, in the order of
    /// [`directions4`](Self::directions4).
    ///
    /// Works as the `successors` of a [search](crate::graph::search) over an
    /// unbounded plane; filter it to stay inside a grid.
    pub fn neighbours4(self) -> [Self; 4]
    where
        T: Signed + Clone,
    {
        Self::directions4().map(|d| self.clone() + d)
    }

    /// The 8 points one step away, diagonals included, in the order of
    /// [`directions8`](Self::directions8).
    pub fn neighbours8(self) -> [Self; 8]
    where
        T: Signed + Clone,
    {
        Self::directions8().map(|d| self.clone() + d)
    }
}

impl<T: Num + ConstZero, const N: usize> Vector<T, N> {
    /// The zero vector, as a constant: `const ORIGIN: Vec3<i64> = Vec3::ZERO;`.
    ///
    /// The same value as [`Zero::zero`], for components whose zero is a
    /// [`ConstZero`]. `[T::ZERO; N]` needs no `T: Copy`, because a constant
    /// can be repeated.
    pub const ZERO: Self = Vector([T::ZERO; N]);
}

impl<T: Num, const N: usize> Vector<T, N> {
    /// Applies `f` to each component.
    #[inline]
    pub fn map<U: Num, F: FnMut(T) -> U>(self, f: F) -> Vector<U, N> {
        Vector(self.0.map(f))
    }

    /// Like [`map`](Self::map), but stops at the first error and returns it.
    ///
    /// # Errors
    ///
    /// Returns the first error from `f`; `f` isn't called on the components
    /// after it.
    pub fn try_map<U: Num, E, F: FnMut(T) -> Result<U, E>>(self, f: F) -> Result<Vector<U, N>, E> {
        try_map_array(self.0, f).map(Vector)
    }

    /// Converts each component with [`From`], such as `i32` to `i64`, or an
    /// integer to a [`Ratio`](super::Ratio).
    ///
    /// This is a method rather than a `From` impl between vectors, because a
    /// generic `impl From<Vector<U, N>> for Vector<T, N>` would clash with
    /// core's `impl<T> From<T> for T` when `U` is `T`. For the same reason
    /// there's [`try_cast`](Self::try_cast) instead of a `TryFrom` impl.
    pub fn cast<U: Num + From<T>>(self) -> Vector<U, N> {
        self.map(U::from)
    }

    /// Converts each component with [`TryFrom`], such as `usize` to `isize`,
    /// which std only offers as `TryFrom`.
    ///
    /// # Errors
    ///
    /// Returns the error of the first component that doesn't convert; the
    /// components after it aren't tried.
    pub fn try_cast<U: Num + TryFrom<T>>(self) -> Result<Vector<U, N>, U::Error> {
        self.try_map(U::try_from)
    }

    /// The dot product: the sum of the products of matching components.
    #[inline]
    pub fn dot(self, rhs: Self) -> T {
        self.0
            .into_iter()
            .zip(rhs.0)
            .fold(T::zero(), |acc, (a, b)| acc + a * b)
    }

    /// Sum of the absolute differences between the components.
    ///
    /// Computes `|a - b|` as `a - b` or `b - a`, whichever is non-negative, so it
    /// also works for unsigned components.
    pub fn manhattan(self, rhs: Self) -> T
    where
        T: PartialOrd,
    {
        self.0
            .into_iter()
            .zip(rhs.0)
            .fold(T::zero(), |acc, (a, b)| acc + abs_dif(a, b))
    }

    /// The squared length: the sum of the squared components, or
    /// `self.dot(self)`.
    ///
    /// It's [`dist_sq`](Self::dist_sq) from the origin, and has the same
    /// overflow caveat.
    pub fn norm_sq(self) -> T
    where
        T: Clone,
    {
        self.clone().dot(self)
    }

    /// The squared straight-line (Euclidean) distance: the sum of the squared
    /// differences between the components.
    ///
    /// Comparing squared distances orders points the same way as comparing the
    /// distances themselves, and stays exact for integers, so this is what to
    /// sort or compare by. For the distance itself, take the square root at
    /// the call site, as in `(d as f64).sqrt()`.
    ///
    /// Each difference is computed as in [`manhattan`](Self::manhattan) before
    /// being squared, so this also works for unsigned components.
    ///
    /// # Overflow
    ///
    /// Every squared difference, and their sum, must fit in `T`. With
    /// coordinates up to about 10⁵ in 3D, the sum reaches about 3×10¹⁰, which
    /// is more than `i32::MAX` and `u32::MAX`: use `i64` or `u64`. In a debug
    /// build an overflow panics; in a release build it wraps silently.
    pub fn dist_sq(self, rhs: Self) -> T
    where
        T: Clone + PartialOrd,
    {
        self.0
            .into_iter()
            .zip(rhs.0)
            .fold(T::zero(), |acc, (a, b)| {
                let d = abs_dif(a, b);
                acc + d.clone() * d
            })
    }

    /// The largest absolute difference between matching components: the
    /// number of king moves between two points, or of
    /// [`neighbours8`](Vector::neighbours8) steps in 2D.
    ///
    /// Each difference is computed as in [`manhattan`](Self::manhattan), so
    /// this also works for unsigned components. A vector with no components
    /// (`N == 0`) gives zero.
    pub fn chebyshev(self, rhs: Self) -> T
    where
        T: PartialOrd,
    {
        self.0
            .into_iter()
            .zip(rhs.0)
            .fold(T::zero(), |acc, (a, b)| {
                let d = abs_dif(a, b);
                if d > acc { d } else { acc }
            })
    }
}

/// `<[T; N]>::map`, but `f` can fail: stops calling it at the first error,
/// which it returns.
fn try_map_array<T, U, E, const N: usize>(
    items: [T; N],
    mut f: impl FnMut(T) -> Result<U, E>,
) -> Result<[U; N], E> {
    let mut items = items.into_iter();
    try_array_from_fn(|_| f(items.next().expect("the array has N items")))
}

/// `std::array::from_fn`, but `f` can fail: stops calling it at the first error,
/// which it returns.
fn try_array_from_fn<T, E, const N: usize>(
    mut f: impl FnMut(usize) -> Result<T, E>,
) -> Result<[T; N], E> {
    let mut error = None;
    let out: [Option<T>; N] = std::array::from_fn(|i| {
        if error.is_some() {
            return None;
        }
        f(i).map_err(|e| error = Some(e)).ok()
    });

    match error {
        Some(e) => Err(e),
        None => Ok(out.map(|t| t.expect("no error, so every element was built"))),
    }
}

/// `|a - b|`, computed as whichever of `a - b` and `b - a` is non-negative, so
/// it also works for unsigned numbers.
fn abs_dif<T: Num + PartialOrd>(a: T, b: T) -> T {
    if a > b { a - b } else { b - a }
}

/// One of the 8 symmetries of the square: an optional mirror (`y -> -y`), then a
/// number of counter-clockwise quarter turns. y points up, as for
/// [`Vector::rot90_ccw`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Orientation {
    mirrored: bool,
    quarter_turns: u8,
}

impl Orientation {
    /// Leaves vectors unchanged.
    pub const IDENTITY: Self = Self::new(false, 0);

    /// The 4 rotations, then the same 4 rotations after mirroring.
    pub const ALL: [Self; 8] = [
        Self::new(false, 0),
        Self::new(false, 1),
        Self::new(false, 2),
        Self::new(false, 3),
        Self::new(true, 0),
        Self::new(true, 1),
        Self::new(true, 2),
        Self::new(true, 3),
    ];

    /// Mirrors first if `mirrored`, then turns `quarter_turns` times
    /// counter-clockwise (taken modulo 4).
    pub const fn new(mirrored: bool, quarter_turns: u8) -> Self {
        Self {
            mirrored,
            quarter_turns: quarter_turns % 4,
        }
    }

    /// Whether vectors are mirrored (`y -> -y`) before being turned.
    pub const fn mirrored(self) -> bool {
        self.mirrored
    }

    /// How many counter-clockwise quarter turns are applied, from 0 to 3.
    pub const fn quarter_turns(self) -> u8 {
        self.quarter_turns
    }

    /// Transforms `v`: mirrors it if [`mirrored`](Self::mirrored), then turns it.
    pub fn apply<T: Signed>(self, v: Vec2<T>) -> Vec2<T> {
        let Vector([x, y]) = v;
        let v = if self.mirrored {
            Vector([x, -y])
        } else {
            Vector([x, y])
        };

        match self.quarter_turns {
            0 => v,
            1 => v.rot90_ccw(),
            2 => -v,
            3 => v.rot90_cw(),
            _ => unreachable!("quarter_turns is kept below 4"),
        }
    }
}

impl<T: Num, const N: usize> Zero for Vector<T, N> {
    fn zero() -> Self {
        Vector(std::array::from_fn(|_| T::zero()))
    }

    fn is_zero(&self) -> bool {
        self.0.iter().all(T::is_zero)
    }
}

impl<T: Num, const N: usize> Default for Vector<T, N> {
    fn default() -> Self {
        Self::zero()
    }
}

impl<T: Num, const N: usize> ops::Add for Vector<T, N> {
    type Output = Self;
    fn add(self, rhs: Self) -> Self::Output {
        let mut rhs = rhs.0.into_iter();
        Vector(self.0.map(|a| a + rhs.next().expect("same length N")))
    }
}

impl<T: Num, const N: usize> ops::AddAssign for Vector<T, N> {
    fn add_assign(&mut self, rhs: Self) {
        for (a, b) in self.0.iter_mut().zip(rhs.0) {
            // `Num` has no `AddAssign`: move the value out, add, and put it back.
            *a = mem::replace(a, T::zero()) + b;
        }
    }
}

impl<T: Num, const N: usize> ops::Sub for Vector<T, N> {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self::Output {
        let mut rhs = rhs.0.into_iter();
        Vector(self.0.map(|a| a - rhs.next().expect("same length N")))
    }
}

impl<T: Num, const N: usize> ops::SubAssign for Vector<T, N> {
    fn sub_assign(&mut self, rhs: Self) {
        for (a, b) in self.0.iter_mut().zip(rhs.0) {
            *a = mem::replace(a, T::zero()) - b;
        }
    }
}

impl<T: Signed, const N: usize> ops::Neg for Vector<T, N> {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Vector(self.0.map(|t| -t))
    }
}

impl<T: Num + Clone, const N: usize> ops::Mul<T> for Vector<T, N> {
    type Output = Self;
    fn mul(self, rhs: T) -> Self::Output {
        Vector(self.0.map(|a| a * rhs.clone()))
    }
}

impl<T: Num + Clone, const N: usize> ops::Div<T> for Vector<T, N> {
    type Output = Self;
    fn div(self, rhs: T) -> Self::Output {
        Vector(self.0.map(|a| a / rhs.clone()))
    }
}

impl<T: Num, const N: usize> iter::Sum for Vector<T, N> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Self::zero(), |acc, v| acc + v)
    }
}

impl<T: Num, const N: usize> From<[T; N]> for Vector<T, N> {
    fn from(value: [T; N]) -> Self {
        Self(value)
    }
}

impl<T: Num> From<(T, T)> for Vector<T, 2> {
    fn from(value: (T, T)) -> Self {
        Self([value.0, value.1])
    }
}
impl<T: Num> From<(T, T, T)> for Vector<T, 3> {
    fn from(value: (T, T, T)) -> Self {
        Self([value.0, value.1, value.2])
    }
}

/// Formats as `(x,y)`, `(x,y,z)`, … Format options such as width apply to each
/// component.
impl<T: Num + fmt::Display, const N: usize> fmt::Display for Vector<T, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(")?;
        for (i, t) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            t.fmt(f)?;
        }
        f.write_str(")")
    }
}

/// The error from parsing a [`Vector`]; `E` is the components' parse error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseVectorError<E> {
    /// The input didn't have `N` components.
    #[error("expected {expected} comma-separated components, found {found}")]
    WrongLength {
        /// `N`, the number of components the vector has.
        expected: usize,
        /// The number of comma-separated parts in the input.
        found: usize,
    },
    /// A component failed to parse.
    #[error("invalid component: {0}")]
    Component(#[source] E),
}

/// Parses `N` comma-separated components, each trimmed, such as `x,y` or
/// `x, y, z`. Surrounding parentheses are optional, so the [`Display`](fmt::Display)
/// output parses back.
impl<T: Num + FromStr, const N: usize> FromStr for Vector<T, N> {
    type Err = ParseVectorError<T::Err>;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim();
        let s = s
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .unwrap_or(s);

        let found = s.split(',').count();
        if found != N {
            return Err(ParseVectorError::WrongLength { expected: N, found });
        }

        let mut parts = s.split(',');
        try_array_from_fn(|_| parts.next().expect("counted N parts").trim().parse())
            .map(Vector)
            .map_err(ParseVectorError::Component)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display() {
        assert_eq!(Vector([1, -2]).to_string(), "(1,-2)");
        assert_eq!(Vector([1, 2, 3]).to_string(), "(1,2,3)");
        assert_eq!(format!("{:>2}", Vector([1, 2])), "( 1, 2)");
    }

    #[test]
    fn parse() {
        assert_eq!("3,4".parse(), Ok(Vector([3, 4])));
        assert_eq!(" 1, 2 , 3 ".parse(), Ok(Vector([1, 2, 3])));
        assert_eq!("+17,-161".parse(), Ok(Vector([17isize, -161])));
        assert_eq!("(5,6)".parse(), Ok(Vector([5, 6])));
        assert_eq!("0.5,2".parse(), Ok(Vector([0.5f64, 2.0])));

        let v = Vector([7, -8]);
        assert_eq!(v.to_string().parse(), Ok(v));
    }

    #[test]
    fn parse_errors() {
        assert_eq!(
            "1,2,3".parse::<Vec2<i32>>(),
            Err(ParseVectorError::WrongLength {
                expected: 2,
                found: 3
            })
        );
        assert!(matches!(
            "1,x".parse::<Vec2<i32>>(),
            Err(ParseVectorError::Component(_))
        ));
        assert!(matches!(
            "".parse::<Vec2<i32>>(),
            Err(ParseVectorError::WrongLength { found: 1, .. })
        ));
    }

    #[test]
    fn try_map_stops_at_first_error() {
        let mut calls = 0;
        let result = Vector([1, -1, 2]).try_map(|n: i32| {
            calls += 1;
            u32::try_from(n)
        });
        assert!(result.is_err());
        assert_eq!(calls, 2);

        assert_eq!(Vector([1, 2]).try_map(u32::try_from), Ok(Vector([1u32, 2])));
    }

    #[test]
    fn arithmetic() {
        let mut v = Vector([1, -2]);
        assert_eq!(v + Vector([2, 2]), Vector([3, 0]));
        assert_eq!(v - Vector([2, 2]), Vector([-1, -4]));
        assert_eq!(-v, Vector([-1, 2]));

        v += Vector([10, 10]);
        assert_eq!(v, Vector([11, 8]));
        v -= Vector([1, 1]);
        assert_eq!(v, Vector([10, 7]));
    }

    #[test]
    fn scalar_ops() {
        assert_eq!(Vector([1, -2]) * 3, Vector([3, -6]));
        assert_eq!(Vector([6, -9]) / 3, Vector([2, -3]));
    }

    #[test]
    fn zero_sum_dot() {
        assert_eq!(Vec2::<i64>::zero(), Vector([0, 0]));
        assert_eq!(Vec2::<i64>::default(), Vector([0, 0]));
        assert!(Vector([0u8, 0, 0]).is_zero());
        assert!(!Vector([0, 1]).is_zero());

        let total: Vec2<i32> = [Vector([1, 2]), Vector([3, 4])].into_iter().sum();
        assert_eq!(total, Vector([4, 6]));

        assert_eq!(Vector([1, 2, 3]).dot(Vector([4, -5, 6])), 12);
    }

    #[test]
    fn manhattan() {
        assert_eq!(Vector([1, 5]).manhattan(Vector([4, 1])), 7);
        assert_eq!(Vector([1u32, 5, 0]).manhattan(Vector([4, 1, 2])), 9);
    }

    #[test]
    fn dist_sq() {
        // 3² + 4² + 0²
        assert_eq!(Vector([1, 2, 3]).dist_sq(Vector([4, 6, 3])), 25);
        // Unsigned, with a > b on one axis and a < b on the other: neither
        // difference may underflow.
        assert_eq!(Vector([4u32, 2]).dist_sq(Vector([1, 6])), 25);
        assert_eq!(Vector([7, -2]).dist_sq(Vector([7, -2])), 0);
    }

    #[test]
    fn dist_sq_fits_day_8_sized_coordinates_in_i64() {
        // About 3×10¹⁰: more than u32::MAX, so this only works in a 64-bit type.
        let far = Vector([100_000i64, 100_000, 100_000]);
        assert_eq!(Vector::zero().dist_sq(far), 30_000_000_000);
    }

    #[test]
    fn chebyshev() {
        assert_eq!(Vector([1, 5]).chebyshev(Vector([4, 1])), 4);
        assert_eq!(Vector([0, 0, 0]).chebyshev(Vector([-2, 7, 3])), 7);
        assert_eq!(Vector([4u32, 2]).chebyshev(Vector([1, 6])), 4);
        assert_eq!(Vector::<i32, 0>([]).chebyshev(Vector([])), 0);
    }

    #[test]
    fn chebyshev_counts_neighbours8_steps() {
        let p = Vector([3, -1]);
        assert!(p.neighbours8().iter().all(|&q| q.chebyshev(p) == 1));
    }

    #[test]
    fn norm_sq() {
        assert_eq!(Vector([3, 4]).norm_sq(), 25);
        assert_eq!(Vector([-3, 4]).norm_sq(), 25);
        assert_eq!(Vector([2u8, 1, 2]).norm_sq(), 9);

        let v = Vector([5, -7, 2]);
        assert_eq!(v.norm_sq(), Vector::zero().dist_sq(v));
    }

    #[test]
    fn distances_are_symmetric() {
        let pairs = [
            (Vector([1, 5, -3]), Vector([4, 1, 2])),
            (Vector([0, 0, 0]), Vector([-6, 2, 9])),
            (Vector([2, 2, 2]), Vector([2, 2, 2])),
        ];
        for (a, b) in pairs {
            assert_eq!(a.manhattan(b), b.manhattan(a));
            assert_eq!(a.dist_sq(b), b.dist_sq(a));
            assert_eq!(a.chebyshev(b), b.chebyshev(a));
        }
    }

    #[test]
    fn orientations() {
        // Same order as the matrices in advent2026 day 6.
        let Vector([x, y]) = Vector([2, 3]);
        assert_eq!(
            Vector([x, y]).orientations(),
            [
                Vector([x, y]),
                Vector([-y, x]),
                Vector([-x, -y]),
                Vector([y, -x]),
                Vector([x, -y]),
                Vector([y, x]),
                Vector([-x, y]),
                Vector([-y, -x]),
            ]
        );
    }

    #[test]
    fn orientation_turns_wrap() {
        assert_eq!(Orientation::new(true, 5), Orientation::new(true, 1));
        assert_eq!(Orientation::IDENTITY.apply(Vector([1, 2])), Vector([1, 2]));
    }

    #[test]
    fn directions_are_unit_steps_counter_clockwise() {
        let d4 = Vec2::<i32>::directions4();
        assert_eq!(
            d4,
            [
                Vector([1, 0]),
                Vector([0, 1]),
                Vector([-1, 0]),
                Vector([0, -1])
            ]
        );
        // Each one is the previous one turned a quarter counter-clockwise.
        for pair in d4.windows(2) {
            assert_eq!(pair[0].rot90_ccw(), pair[1]);
        }

        let d8 = Vec2::<i32>::directions8();
        assert_eq!(d8.len(), 8);
        assert!(
            d8.iter()
                .all(|d| d.0 != [0, 0] && d.0.iter().all(|c| c.abs() <= 1))
        );
        // Every other one is an axis step, in the same order as `directions4`.
        assert_eq!([d8[0], d8[2], d8[4], d8[6]], d4);
    }

    #[test]
    fn neighbours() {
        let p = Vector([5i64, -3]);
        assert_eq!(
            p.neighbours4(),
            [
                Vector([6, -3]),
                Vector([5, -2]),
                Vector([4, -3]),
                Vector([5, -4])
            ]
        );
        assert!(
            p.neighbours8()
                .iter()
                .all(|q| (*q - p).manhattan(Vector([0, 0])) <= 2)
        );
        assert!(!p.neighbours8().contains(&p));
    }

    #[test]
    fn neighbours_as_search_successors() {
        // Every point within 2 steps of the origin, staying in x, y >= 0. The
        // quarter plane is infinite, so only the lazy `bfs_layers` can be used
        // without a bound: `bfs_distances` would never return.
        let close: usize = crate::graph::search::bfs_layers(Vector([0i32, 0]), |p| {
            p.neighbours4()
                .into_iter()
                .filter(|q| q.0.iter().all(|&c| c >= 0))
        })
        .take(3)
        .map(|layer| layer.len())
        .sum();
        // (0,0); (1,0), (0,1); (2,0), (1,1), (0,2)
        assert_eq!(close, 6);
    }

    // `const` items, so that `Vector::ZERO` and `Orientation::new` stop
    // compiling here if they ever stop being usable in constants.
    const ORIGIN: Vec3<i64> = Vec3::ZERO;
    const QUARTER_TURN: Orientation = Orientation::new(false, 1);

    #[test]
    fn const_items() {
        assert_eq!(ORIGIN, Vec3::zero());
        assert_eq!(Vec2::<u8>::ZERO, Vector([0, 0]));
        assert_eq!(QUARTER_TURN.apply(Vector([1, 0])), Vector([0, 1]));
    }

    #[test]
    fn vec3_from_tuple_and_parse() {
        assert_eq!(Vec3::from((1, 2, 3)), Vector([1, 2, 3]));
        // A line in the format of 2025 day 8.
        assert_eq!(
            "162,817,812".parse::<Vec3<i64>>(),
            Ok(Vector([162, 817, 812]))
        );
    }

    #[test]
    fn cross_of_the_axes() {
        let [x, y, z] = [Vector([1, 0, 0]), Vector([0, 1, 0]), Vector([0, 0, 1])];
        assert_eq!(x.cross(y), z);
        assert_eq!(y.cross(z), x);
        assert_eq!(z.cross(x), y);
    }

    #[test]
    fn cross_is_anticommutative_and_perpendicular() {
        let a = Vector([2i64, -3, 5]);
        let b = Vector([-1, 4, 7]);
        let c = a.cross(b);

        assert_eq!(c, Vector([-41, -19, 5]));
        assert_eq!(b.cross(a), -c);
        assert_eq!(c.dot(a), 0);
        assert_eq!(c.dot(b), 0);
        // Parallel vectors give zero.
        assert!(a.cross(a * 3).is_zero());
    }

    #[test]
    fn directions6_are_the_axis_steps_in_opposite_pairs() {
        let d6 = Vec3::<i32>::directions6();
        let zero = Vec3::zero();

        for (i, d) in d6.iter().enumerate() {
            assert_eq!(d.manhattan(zero), 1);
            assert_eq!(d6[i ^ 1], -*d);
            assert_eq!(d6.iter().filter(|e| *e == d).count(), 1);
        }
        assert_eq!(d6[0], Vector([1, 0, 0]));
        assert_eq!(d6[2], Vector([0, 1, 0]));
        assert_eq!(d6[4], Vector([0, 0, 1]));
    }

    #[test]
    fn directions26_surround_a_cube() {
        let d26 = Vec3::<i32>::directions26();
        let zero = Vec3::zero();

        assert!(d26.iter().all(|d| !d.is_zero() && d.chebyshev(zero) == 1));
        // Strictly increasing, so sorted and distinct.
        assert!(d26.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(d26[0], Vector([-1, -1, -1]));
        assert_eq!(d26[25], Vector([1, 1, 1]));
        assert!(Vec3::directions6().iter().all(|d| d26.contains(d)));
    }

    #[test]
    fn neighbours3d() {
        let p = Vector([5i64, -3, 0]);
        assert_eq!(p.neighbours6()[3], Vector([5, -4, 0]));
        assert!(p.neighbours6().iter().all(|&q| q.manhattan(p) == 1));
        assert!(p.neighbours26().iter().all(|&q| q.chebyshev(p) == 1));
        assert!(!p.neighbours26().contains(&p));
    }

    #[test]
    fn cast() {
        assert_eq!(Vector([1i32, -2]).cast::<i64>(), Vector([1i64, -2]));
        assert_eq!(Vector([3u8, 4]).cast::<usize>(), Vector([3usize, 4]));
        assert_eq!(
            Vector([1, -2]).cast::<crate::math::Ratio>(),
            Vector([crate::math::Ratio::from(1), crate::math::Ratio::from(-2)])
        );
    }

    #[test]
    fn try_cast() {
        assert_eq!(
            Vector([3usize, 4]).try_cast::<isize>(),
            Ok(Vector([3isize, 4]))
        );
        assert!(Vector([2isize, -1]).try_cast::<usize>().is_err());
        assert!(Vector([7i64, 300]).try_cast::<u8>().is_err());

        // The target type can come from the context instead of a turbofish.
        let p: Result<Vec2<isize>, _> = Vector([1usize, 2]).try_cast();
        assert_eq!(p, Ok(Vector([1, 2])));
    }

    #[test]
    #[expect(
        clippy::unnecessary_fallible_conversions,
        reason = "the point is to call TryFrom::try_from through the type"
    )]
    fn try_cast_does_not_hide_try_from() {
        // An inherent method named `try_from` would make this call resolve to it
        // and fail to compile.
        let v: Result<Vec2<i32>, _> = Vector::try_from([1, 2]);
        assert_eq!(v, Ok(Vector([1, 2])));
    }
}
