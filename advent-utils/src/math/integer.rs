use std::iter;

use super::traits::Num;

/// `|x|`, written with comparisons so it needs no [`Signed`](super::Signed) bound.
fn abs<T: Num + PartialOrd + Copy>(x: T) -> T {
    if x < T::zero() { T::zero() - x } else { x }
}

/// The greatest common divisor of `a` and `b`, which is never negative.
///
/// `gcd(0, 0)` is 0, and `gcd(a, 0)` is `|a|`.
pub fn gcd<T: Num + PartialOrd + Copy>(a: T, b: T) -> T {
    let (mut a, mut b) = (abs(a), abs(b));
    while !b.is_zero() {
        (a, b) = (b, a % b);
    }
    a
}

/// The least common multiple of `a` and `b`, which is never negative.
///
/// It is 0 if either of them is 0.
pub fn lcm<T: Num + PartialOrd + Copy>(a: T, b: T) -> T {
    if a.is_zero() || b.is_zero() {
        return T::zero();
    }
    // Divide before multiplying, to overflow as late as possible.
    abs(a) / gcd(a, b) * abs(b)
}

/// The digits of `n` in `base`, least significant first. `0` has the single
/// digit `0`.
///
/// # Panics
///
/// If `n` is negative or `base` is below 2.
pub fn digits_le<T: Num + PartialOrd + Copy>(n: T, base: T) -> impl Iterator<Item = T> {
    assert!(n >= T::zero(), "digits of a negative number");
    assert!(base > T::one(), "digits in a base below 2");

    let mut rest = Some(n);
    iter::from_fn(move || {
        let current = rest.take()?;
        let quotient = current / base;
        if !quotient.is_zero() {
            rest = Some(quotient);
        }
        Some(current % base)
    })
}

/// The number with the given digits in `base`, least significant first: the
/// inverse of [`digits_le`].
///
/// Digits are not checked against `base`: each one is simply multiplied by its
/// power of `base`, so a "digit" can be any value.
pub fn from_digits_le<T: Num + Copy>(digits: impl IntoIterator<Item = T>, base: T) -> T {
    let mut total = T::zero();
    // The power of `base` for the current digit, only computed when a digit
    // needs it: computing it ahead could overflow after the last digit.
    let mut place: Option<T> = None;
    for digit in digits {
        let p = place.map_or(T::one(), |p| p * base);
        total = total + digit * p;
        place = Some(p);
    }
    total
}

/// The number with the given digits in `base`, most significant first, such as
/// the digits read from left to right in the input.
///
/// Digits are not checked against `base`, as for [`from_digits_le`].
pub fn from_digits_be<T: Num + Copy>(digits: impl IntoIterator<Item = T>, base: T) -> T {
    digits
        .into_iter()
        .fold(T::zero(), |total, digit| total * base + digit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcd_values() {
        assert_eq!(gcd(12, 18), 6);
        assert_eq!(gcd(18, 12), 6);
        assert_eq!(gcd(7u32, 13), 1);
        assert_eq!(gcd(-12, 18), 6);
        assert_eq!(gcd(12, -18), 6);
        assert_eq!(gcd(0, 5), 5);
        assert_eq!(gcd(-5, 0), 5);
        assert_eq!(gcd(0, 0), 0);
    }

    #[test]
    fn lcm_values() {
        assert_eq!(lcm(4, 6), 12);
        assert_eq!(lcm(-4, 6), 12);
        assert_eq!(lcm(7u64, 3), 21);
        assert_eq!(lcm(0, 6), 0);
        // Usual Advent of Code use: when do several cycles line up?
        assert_eq!([2u64, 3, 4, 5].into_iter().fold(1, lcm), 60);
    }

    #[test]
    fn lcm_divides_before_multiplying() {
        // `big * big` would overflow an i64; dividing by the gcd first avoids it.
        let big = 1i64 << 62;
        assert_eq!(lcm(big, big), big);
    }

    #[test]
    fn digits_least_significant_first() {
        assert_eq!(digits_le(1234, 10).collect::<Vec<_>>(), [4, 3, 2, 1]);
        assert_eq!(digits_le(0u8, 10).collect::<Vec<_>>(), [0]);
        assert_eq!(digits_le(6u32, 2).collect::<Vec<_>>(), [0, 1, 1]);
        assert_eq!(digits_le(255u8, 16).collect::<Vec<_>>(), [15, 15]);
    }

    #[test]
    #[should_panic(expected = "base below 2")]
    fn digits_in_base_one_panics() {
        let _ = digits_le(5, 1);
    }

    #[test]
    #[should_panic(expected = "negative")]
    fn digits_of_a_negative_number_panics() {
        let _ = digits_le(-5, 10);
    }

    #[test]
    fn from_digits_round_trips() {
        for n in [0u32, 7, 10, 1234, 98765] {
            for base in [2, 8, 10, 16] {
                assert_eq!(from_digits_le(digits_le(n, base), base), n);
            }
        }
        assert_eq!(from_digits_be([1, 2, 3, 4], 10), 1234);
        assert_eq!(from_digits_be([1, 0, 1], 2), 5);
        assert_eq!(from_digits_be([], 10), 0);
    }

    #[test]
    fn from_digits_le_does_not_overflow_past_the_last_digit() {
        // 255 fits a u8, but 10^3 = 1000 doesn't: the place value for a fourth
        // digit must not be computed.
        assert_eq!(from_digits_le(digits_le(255u8, 10), 10), 255);
    }

    #[test]
    fn day5_buttons() {
        // advent2026 day 5's `[oct]`: the octal digits of n, read as decimal.
        let dec_to_oct = |n: usize| from_digits_le(digits_le(n, 8), 10);
        assert_eq!(dec_to_oct(8), 10);
        assert_eq!(dec_to_oct(63), 77);
        assert_eq!(dec_to_oct(0), 0);

        // `[a->b]`: replace every digit `a` with `b`, which may have more digits.
        let replace = |n: usize, a: usize, b: usize| {
            from_digits_le(digits_le(n, 10).map(|d| if d == a { b } else { d }), 10)
        };
        assert_eq!(replace(1213, 1, 9), 9293);
        assert_eq!(replace(0, 0, 5), 5);
        assert_eq!(replace(12, 2, 34), 44);
    }
}
