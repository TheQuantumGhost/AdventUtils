use std::{cmp::Ordering, fmt, num::ParseIntError, ops, str::FromStr};

use thiserror::Error;

use super::{
    integer::gcd,
    traits::{ConstOne, ConstZero, One, Signed, Zero},
};

/// An exact rational number `numer / denom`, over `i128`.
///
/// Always kept in lowest terms with a positive denominator, so the derived
/// `PartialEq`, `Eq` and `Hash` compare values.
///
/// It is a [`Num`](super::Num), so it works in a [`Vector`](super::Vector):
/// `Vec2<Ratio>` is a point with exact rational coordinates.
///
/// Arithmetic panics on overflow in debug builds, like the integer types.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ratio {
    numer: i128,
    denom: i128,
}

impl Ratio {
    /// `numer / denom`, in lowest terms.
    ///
    /// # Panics
    ///
    /// If `denom` is zero.
    #[inline]
    pub fn new(numer: i128, denom: i128) -> Self {
        assert!(denom != 0, "Ratio with a zero denominator");
        let g = gcd(numer, denom);
        let sign = denom.signum();
        Self {
            numer: sign * numer / g,
            denom: sign * denom / g,
        }
    }

    /// The numerator, in lowest terms: negative if the ratio is.
    pub const fn numer(self) -> i128 {
        self.numer
    }

    /// The denominator, in lowest terms: always positive.
    pub const fn denom(self) -> i128 {
        self.denom
    }

    /// Whether the value is a whole number.
    pub const fn is_integer(self) -> bool {
        self.denom == 1
    }

    /// The value as an integer of type `T`, or `None` if it is fractional or
    /// doesn't fit in `T`.
    pub fn to_integer<T: TryFrom<i128>>(self) -> Option<T> {
        if self.is_integer() {
            T::try_from(self.numer).ok()
        } else {
            None
        }
    }

    /// `1 / self`.
    ///
    /// # Panics
    ///
    /// If `self` is zero.
    #[inline]
    pub fn recip(self) -> Self {
        Self::new(self.denom, self.numer)
    }
}

impl Zero for Ratio {
    fn zero() -> Self {
        Self::ZERO
    }

    fn is_zero(&self) -> bool {
        self.numer == 0
    }
}

impl ConstZero for Ratio {
    const ZERO: Self = Self { numer: 0, denom: 1 };
}

impl One for Ratio {
    fn one() -> Self {
        Self::ONE
    }
}

impl ConstOne for Ratio {
    const ONE: Self = Self { numer: 1, denom: 1 };
}

impl Signed for Ratio {
    fn abs(&self) -> Self {
        Self {
            numer: self.numer.abs(),
            denom: self.denom,
        }
    }

    /// `-1`, `0` or `1`.
    fn signum(&self) -> Self {
        Self {
            numer: self.numer.signum(),
            denom: 1,
        }
    }
}

impl Default for Ratio {
    fn default() -> Self {
        Self::ZERO
    }
}

macro_rules! impl_from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for Ratio {
            fn from(value: $t) -> Self {
                Self {
                    numer: i128::from(value),
                    denom: 1,
                }
            }
        }
    )*};
}

impl_from_int!(i8, i16, i32, i64, i128, u8, u16, u32, u64);

impl From<isize> for Ratio {
    fn from(value: isize) -> Self {
        // `isize` is at most 64 bits on every supported platform.
        Self {
            numer: value as i128,
            denom: 1,
        }
    }
}

impl From<usize> for Ratio {
    fn from(value: usize) -> Self {
        Self {
            numer: value as i128,
            denom: 1,
        }
    }
}

impl Ord for Ratio {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        // Both denominators are positive, so cross-multiplying keeps the order.
        (self.numer * other.denom).cmp(&(other.numer * self.denom))
    }
}

impl PartialOrd for Ratio {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Formats as `numer/denom`, or just `numer` for a whole number.
impl fmt::Display for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_integer() {
            write!(f, "{}", self.numer)
        } else {
            write!(f, "{}/{}", self.numer, self.denom)
        }
    }
}

/// The error from parsing a [`Ratio`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseRatioError {
    /// The numerator or denominator isn't an integer.
    #[error("invalid integer in ratio: {0}")]
    Int(#[from] ParseIntError),
    /// The denominator is zero.
    #[error("ratio with a zero denominator")]
    ZeroDenominator,
}

/// Parses `numer/denom` or a plain integer, with optional spaces around the `/`,
/// as [`Display`](fmt::Display) writes it.
impl FromStr for Ratio {
    type Err = ParseRatioError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().split_once('/') {
            None => Ok(Self::from(s.trim().parse::<i128>()?)),
            Some((numer, denom)) => {
                let numer = numer.trim().parse()?;
                let denom = denom.trim().parse()?;
                if denom == 0 {
                    return Err(ParseRatioError::ZeroDenominator);
                }
                Ok(Self::new(numer, denom))
            }
        }
    }
}

impl ops::Add for Ratio {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self::Output {
        Self::new(
            self.numer * rhs.denom + rhs.numer * self.denom,
            self.denom * rhs.denom,
        )
    }
}

impl ops::Sub for Ratio {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        self + -rhs
    }
}

impl ops::Mul for Ratio {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self::Output {
        Self::new(self.numer * rhs.numer, self.denom * rhs.denom)
    }
}

/// # Panics
///
/// If `rhs` is zero.
impl ops::Div for Ratio {
    type Output = Self;
    #[inline]
    fn div(self, rhs: Self) -> Self::Output {
        assert!(!rhs.is_zero(), "division of a Ratio by zero");
        Self::new(self.numer * rhs.denom, self.denom * rhs.numer)
    }
}

/// The remainder of the division truncated towards zero, like the integer `%`:
/// `a % b == a - b * trunc(a / b)`, with the sign of `a`.
///
/// # Panics
///
/// If `rhs` is zero.
impl ops::Rem for Ratio {
    type Output = Self;
    #[inline]
    fn rem(self, rhs: Self) -> Self::Output {
        let quotient = self / rhs;
        // `i128` division truncates towards zero.
        let truncated = Self::from(quotient.numer / quotient.denom);
        self - rhs * truncated
    }
}

impl ops::Neg for Ratio {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self::Output {
        Self {
            numer: -self.numer,
            denom: self.denom,
        }
    }
}

impl ops::AddAssign for Ratio {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl ops::SubAssign for Ratio {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl ops::MulAssign for Ratio {
    #[inline]
    fn mul_assign(&mut self, rhs: Self) {
        *self = *self * rhs;
    }
}

/// # Panics
///
/// If `rhs` is zero.
impl ops::DivAssign for Ratio {
    #[inline]
    fn div_assign(&mut self, rhs: Self) {
        *self = *self / rhs;
    }
}

/// The same remainder as [`%`](ops::Rem), in place.
///
/// # Panics
///
/// If `rhs` is zero.
impl ops::RemAssign for Ratio {
    #[inline]
    fn rem_assign(&mut self, rhs: Self) {
        *self = *self % rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{Num, Vec2, Vector};

    fn r(numer: i128, denom: i128) -> Ratio {
        Ratio::new(numer, denom)
    }

    #[test]
    fn normalisation() {
        assert_eq!(r(2, 4), r(1, 2));
        assert_eq!(r(1, -2), r(-1, 2));
        assert_eq!(r(-3, -6), r(1, 2));
        assert_eq!(r(0, -5), Ratio::ZERO);
        assert_eq!(Ratio::default(), Ratio::ZERO);
        assert_eq!((r(-6, 4).numer(), r(-6, 4).denom()), (-3, 2));
    }

    #[test]
    #[should_panic(expected = "zero denominator")]
    fn zero_denominator() {
        r(1, 0);
    }

    #[test]
    fn arithmetic() {
        assert_eq!(r(1, 2) + r(1, 3), r(5, 6));
        assert_eq!(r(1, 2) - r(1, 3), r(1, 6));
        assert_eq!(r(1, 3) - r(1, 2), r(-1, 6));
        assert_eq!(r(2, 3) * r(3, 4), r(1, 2));
        assert_eq!(r(1, 2) / r(-1, 4), r(-2, 1));
        assert_eq!(-r(1, 2), r(-1, 2));
        assert_eq!(r(-3, 4).recip(), r(-4, 3));

        let mut a = r(1, 2);
        a += r(1, 2);
        assert_eq!(a, Ratio::ONE);
        a -= r(3, 2);
        assert_eq!(a, r(-1, 2));
        a *= r(4, 1);
        assert_eq!(a, r(-2, 1));
        a /= r(-4, 1);
        assert_eq!(a, r(1, 2));
    }

    #[test]
    #[should_panic(expected = "by zero")]
    fn division_by_zero() {
        let _ = Ratio::ONE / Ratio::ZERO;
    }

    #[test]
    fn remainder_matches_integers() {
        for (a, b) in [(7, 3), (-7, 3), (7, -3), (-7, -3), (6, 3)] {
            assert_eq!(
                Ratio::from(a) % Ratio::from(b),
                Ratio::from(a % b),
                "{a} % {b}"
            );
        }
        // 7/2 = 1 * 5/2 + 1
        assert_eq!(r(7, 2) % r(5, 2), Ratio::ONE);

        let mut x = r(7, 2);
        x %= r(5, 2);
        assert_eq!(x, Ratio::ONE);
        let mut y = Ratio::from(-7);
        y %= Ratio::from(2);
        assert_eq!(y, Ratio::from(-1));
    }

    #[test]
    fn ordering() {
        assert!(r(1, 3) < r(1, 2));
        assert!(r(-1, 2) < r(-1, 3));
        assert!(r(5, 2) > Ratio::from(2));
        assert_eq!(r(2, 4).cmp(&r(1, 2)), Ordering::Equal);
        assert_eq!(
            [r(1, 2), r(-1, 1), r(1, 3)].into_iter().max(),
            Some(r(1, 2))
        );
    }

    #[test]
    fn signed() {
        assert_eq!(r(-3, 4).abs(), r(3, 4));
        assert_eq!(r(-3, 4).signum(), Ratio::from(-1));
        assert_eq!(Ratio::ZERO.signum(), Ratio::ZERO);
    }

    #[test]
    fn integers() {
        assert_eq!(Ratio::from(-7).to_integer::<isize>(), Some(-7));
        assert_eq!(r(6, 3).to_integer::<u8>(), Some(2));
        assert_eq!(r(-6, 3).to_integer::<u8>(), None);
        assert_eq!(r(1, 2).to_integer::<i64>(), None);
        assert!(r(4, 2).is_integer());
        assert!(!r(1, 3).is_zero());
    }

    #[test]
    fn display_and_parse() {
        assert_eq!(r(4, 2).to_string(), "2");
        assert_eq!(r(-1, 2).to_string(), "-1/2");

        assert_eq!("3/4".parse(), Ok(r(3, 4)));
        assert_eq!(" 6 / -8 ".parse(), Ok(r(-3, 4)));
        assert_eq!("-5".parse(), Ok(Ratio::from(-5)));
        assert_eq!(
            "1/0".parse::<Ratio>(),
            Err(ParseRatioError::ZeroDenominator)
        );
        assert!(matches!(
            "x/2".parse::<Ratio>(),
            Err(ParseRatioError::Int(_))
        ));

        let x = r(-7, 3);
        assert_eq!(x.to_string().parse(), Ok(x));
    }

    fn assert_num<T: Num>() {}

    #[test]
    fn ratio_vectors() {
        assert_num::<Ratio>();

        // advent2026 day 7's `RatPoint` is just a `Vec2<Ratio>`.
        let a: Vec2<Ratio> = Vector([4, -2]).map(Ratio::from);
        let b: Vec2<Ratio> = Vector([1, 1]).map(Ratio::from);

        assert_eq!(a + b, Vector([5, -1]).map(Ratio::from));
        assert_eq!(-a, Vector([-4, 2]).map(Ratio::from));
        assert_eq!(a * r(1, 2), Vector([2, -1]).map(Ratio::from));

        let half = b / Ratio::from(2);
        assert_eq!(half, Vector([r(1, 2), r(1, 2)]));
        assert_eq!(half.to_string(), "(1/2,1/2)");
        assert_eq!(half.try_map(|c| c.to_integer::<i32>().ok_or(())), Err(()));
        assert_eq!(
            (a / Ratio::from(2)).try_map(|c| c.to_integer::<i32>().ok_or(())),
            Ok(Vector([2, -1]))
        );
    }
}
