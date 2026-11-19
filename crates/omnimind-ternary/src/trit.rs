//! Native balanced-ternary `Trit` ({-1, 0, +1}) with Kleene TUF/TRMU logic
//! and balanced-ternary arithmetic.
//!
//! Matches the Tunguska ISA (`trit.cc`) semantics:
//! - `Neg (-1)` = False
//! - `Zero (0)` = Unknown / `TRMU` (first-class neutral/homeostatic state)
//! - `Pos (+1)` = True

use core::fmt;
use core::ops::{Add, Mul, Neg, Sub};

/// Balanced ternary digit: `-1` (False), `0` (Unknown/TRMU), `+1` (True).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[repr(i8)]
pub enum Trit {
    Neg = -1,
    #[default]
    Zero = 0,
    Pos = 1,
}

impl Trit {
    /// Converts a signed integer to `Trit` by clamping/mapping signum (`<0 -> Neg`, `0 -> Zero`, `>0 -> Pos`).
    #[inline]
    pub const fn from_i8_signum(v: i8) -> Self {
        if v < 0 {
            Self::Neg
        } else if v > 0 {
            Self::Pos
        } else {
            Self::Zero
        }
    }

    /// Exact conversion from `-1 | 0 | 1`.
    #[inline]
    pub const fn from_i8(v: i8) -> Option<Self> {
        match v {
            -1 => Some(Self::Neg),
            0 => Some(Self::Zero),
            1 => Some(Self::Pos),
            _ => None,
        }
    }

    /// Encodes `Trit` into 2-bit packed representation (`Neg=0b00`, `Zero=0b01`, `Pos=0b10`).
    #[inline]
    pub const fn to_bits(self) -> u8 {
        match self {
            Self::Neg => 0b00,
            Self::Zero => 0b01,
            Self::Pos => 0b10,
        }
    }

    /// Decodes 2-bit packed representation (`0b11` is reserved/invalid -> `None`).
    #[inline]
    pub const fn from_bits(bits: u8) -> Option<Self> {
        match bits & 0b11 {
            0b00 => Some(Self::Neg),
            0b01 => Some(Self::Zero),
            0b10 => Some(Self::Pos),
            _ => None,
        }
    }

    #[inline]
    pub const fn as_i8(self) -> i8 {
        self as i8
    }

    #[inline]
    pub const fn as_f32(self) -> f32 {
        (self as i8) as f32
    }

    #[inline]
    pub const fn as_f64(self) -> f64 {
        (self as i8) as f64
    }

    /// Kleene strong negation: `not(x) = -x` (`Zero` stays `Zero`).
    #[inline]
    pub const fn k_not(self) -> Self {
        match self {
            Self::Neg => Self::Pos,
            Self::Zero => Self::Zero,
            Self::Pos => Self::Neg,
        }
    }

    /// Kleene strong conjunction (`min(a, b)`): `False` dominates, `TRMU` propagates against `True`.
    #[inline]
    pub const fn k_and(self, rhs: Self) -> Self {
        if (self as i8) < (rhs as i8) {
            self
        } else {
            rhs
        }
    }

    /// Kleene strong disjunction (`max(a, b)`): `True` dominates, `TRMU` propagates against `False`.
    #[inline]
    pub const fn k_or(self, rhs: Self) -> Self {
        if (self as i8) > (rhs as i8) {
            self
        } else {
            rhs
        }
    }

    /// Tunguska `op_xor = -(a * b)` (equivalent to Kleene equivalence negated).
    #[inline]
    pub const fn t_xor(self, rhs: Self) -> Self {
        Self::from_i8_signum(-((self as i8) * (rhs as i8)))
    }

    /// Kleene material implication: `not(self) OR rhs`.
    #[inline]
    pub const fn k_imply(self, rhs: Self) -> Self {
        self.k_not().k_or(rhs)
    }

    /// Consensus operator: returns `self` if `self == rhs`, otherwise `Zero` (`TRMU`).
    #[inline]
    pub const fn consensus(self, rhs: Self) -> Self {
        if (self as i8) == (rhs as i8) {
            self
        } else {
            Self::Zero
        }
    }

    /// Balanced ternary single-trit full adder: returns `(sum_trit, carry_trit)`.
    #[inline]
    pub const fn full_add(self, rhs: Self, carry_in: Self) -> (Self, Self) {
        let s = (self as i8) + (rhs as i8) + (carry_in as i8);
        match s {
            -3 => (Self::Zero, Self::Neg),
            -2 => (Self::Pos, Self::Neg),
            -1 => (Self::Neg, Self::Zero),
            0 => (Self::Zero, Self::Zero),
            1 => (Self::Pos, Self::Zero),
            2 => (Self::Neg, Self::Pos),
            3 => (Self::Zero, Self::Pos),
            _ => unreachable!(),
        }
    }
}

impl Neg for Trit {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self::Output {
        self.k_not()
    }
}

impl Mul for Trit {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Self) -> Self::Output {
        Self::from_i8_signum((self as i8) * (rhs as i8))
    }
}

impl Add for Trit {
    type Output = (Self, Self);
    #[inline]
    fn add(self, rhs: Self) -> Self::Output {
        self.full_add(rhs, Self::Zero)
    }
}

impl Sub for Trit {
    type Output = (Self, Self);
    #[inline]
    fn sub(self, rhs: Self) -> Self::Output {
        self.full_add(rhs.k_not(), Self::Zero)
    }
}

impl fmt::Display for Trit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Neg => write!(f, "-"),
            Self::Zero => write!(f, "0"),
            Self::Pos => write!(f, "+"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kleene_truth_table() {
        use Trit::{Neg as F, Pos as T, Zero as U};
        assert_eq!(T.k_and(U), U);
        assert_eq!(F.k_and(U), F);
        assert_eq!(T.k_or(U), T);
        assert_eq!(F.k_or(U), U);
        assert_eq!(U.k_not(), U);
        assert_eq!(T.t_xor(T), F);
        assert_eq!(T.t_xor(F), T);
        assert_eq!(T.t_xor(U), U);
    }

    #[test]
    fn test_full_add_all_combinations() {
        let vals = [Trit::Neg, Trit::Zero, Trit::Pos];
        for &a in &vals {
            for &b in &vals {
                for &c in &vals {
                    let (sum, carry) = a.full_add(b, c);
                    let total = a.as_i8() + b.as_i8() + c.as_i8();
                    assert_eq!(sum.as_i8() + 3 * carry.as_i8(), total);
                }
            }
        }
    }
}
