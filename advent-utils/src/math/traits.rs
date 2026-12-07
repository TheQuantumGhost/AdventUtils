use std::ops::{Add, Div, Mul, Neg, Rem, Sub};

/// A number: has [`Zero`], [`One`] and the arithmetic operators of [`NumOps`].
///
/// Implemented automatically for every type with those traits and `PartialEq`.
pub trait Num: PartialEq + Zero + One + NumOps {}

impl<T> Num for T where T: PartialEq + Zero + One + NumOps {}

/// `+`, `-`, `*`, `/` and `%`, all with the same right-hand side and output.
///
/// Implemented automatically for every type with those operators.
pub trait NumOps<Rhs = Self, Output = Self>:
    Add<Rhs, Output = Output>
    + Sub<Rhs, Output = Output>
    + Mul<Rhs, Output = Output>
    + Div<Rhs, Output = Output>
    + Rem<Rhs, Output = Output>
{
}

impl<T, Rhs, Output> NumOps<Rhs, Output> for T where
    T: Add<Rhs, Output = Output>
        + Sub<Rhs, Output = Output>
        + Mul<Rhs, Output = Output>
        + Div<Rhs, Output = Output>
        + Rem<Rhs, Output = Output>
{
}

/// A [`Num`] that can be negative.
pub trait Signed: Num + Neg<Output = Self> {
    /// The absolute value.
    fn abs(&self) -> Self;
    /// `-1`, `0` or `1` for integers. For floats, `1.0` or `-1.0` (including for
    /// zero), as [`f64::signum`] gives.
    fn signum(&self) -> Self;
}

/// A type with an additive identity: `x + zero() == x`.
pub trait Zero: Sized + Add<Self, Output = Self> {
    /// The additive identity.
    fn zero() -> Self;
    /// Whether `self` is zero.
    fn is_zero(&self) -> bool;

    /// Sets `self` to zero.
    fn set_zero(&mut self) {
        *self = Self::zero();
    }
}
/// A [`Zero`] whose zero is available as a constant.
pub trait ConstZero: Zero {
    /// The additive identity, as a constant.
    const ZERO: Self;
}

/// A type with a multiplicative identity: `x * one() == x`.
pub trait One: Sized + Mul<Self, Output = Self> {
    /// The multiplicative identity.
    fn one() -> Self;

    /// Sets `self` to one.
    fn set_one(&mut self) {
        *self = Self::one();
    }
    /// Whether `self` is one.
    fn is_one(&self) -> bool
    where
        Self: PartialEq,
    {
        *self == Self::one()
    }
}
/// A [`One`] whose one is available as a constant.
pub trait ConstOne: One {
    /// The multiplicative identity, as a constant.
    const ONE: Self;
}

macro_rules! impl_zero_one {
    ($zero:literal, $one:literal; $($t:ty),*) => {$(
        impl Zero for $t {
            #[inline]
            fn zero() -> Self {
                $zero
            }
            #[inline]
            fn is_zero(&self) -> bool {
                *self == $zero
            }
        }
        impl ConstZero for $t {
            const ZERO: Self = $zero;
        }
        impl One for $t {
            #[inline]
            fn one() -> Self {
                $one
            }
        }
        impl ConstOne for $t {
            const ONE: Self = $one;
        }
    )*};
}

impl_zero_one!(0, 1; u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);
impl_zero_one!(0.0, 1.0; f32, f64);

macro_rules! impl_signed {
    ($($t:ty),*) => {$(
        impl Signed for $t {
            #[inline]
            fn abs(&self) -> Self {
                <$t>::abs(*self)
            }
            #[inline]
            fn signum(&self) -> Self {
                <$t>::signum(*self)
            }
        }
    )*};
}

impl_signed!(i8, i16, i32, i64, i128, isize, f32, f64);

#[cfg(test)]
mod tests {
    use super::*;

    fn sum_all<T: Num + Copy>(xs: &[T]) -> T {
        xs.iter().fold(T::zero(), |acc, &x| acc + x)
    }

    #[test]
    fn primitives_are_num() {
        assert_eq!(sum_all(&[1u8, 2, 3]), 6);
        assert_eq!(sum_all(&[1.5f64, 2.5]), 4.0);
        assert!(0usize.is_zero());
        assert!(1i64.is_one());
        assert_eq!(i32::ZERO + i32::ONE, 1);
    }

    #[test]
    fn signed() {
        assert_eq!((-5isize).abs(), 5);
        assert_eq!((-5isize).signum(), -1);
        assert_eq!(0i32.signum(), 0);
        assert_eq!((-2.0f64).signum(), -1.0);
    }
}
