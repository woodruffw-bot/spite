//! Arithmetic and resource errors for arbitrary-precision integers.

use std::fmt;

/// An arithmetic or resource failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// Radix is outside 2 through 36.
    InvalidRadix,
    /// Input is empty or contains a character outside the requested radix.
    InvalidDigit,
    /// Division or remainder by zero.
    DivisionByZero,
    /// Exponentiation requires a non-negative exponent.
    NegativeExponent,
    /// An operation exceeds its size or work budget.
    Limit,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidRadix => "invalid integer radix",
            Self::InvalidDigit => "invalid integer digit",
            Self::DivisionByZero => "integer division by zero",
            Self::NegativeExponent => "negative integer exponent",
            Self::Limit => "integer resource limit exceeded",
        })
    }
}
impl std::error::Error for Error {}
