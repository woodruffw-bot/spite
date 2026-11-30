//! Signed arbitrary-precision arithmetic and conversions.

use crate::{Budget, Error};
use std::cmp::Ordering;
use std::fmt;

/// An operation on infinitely sign-extended two's complement integers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BitwiseOp {
    /// Set bits present in both operands.
    And,
    /// Set bits present in either operand.
    Or,
    /// Set bits present in exactly one operand.
    Xor,
}

/// A signed integer with no fixed precision.
///
/// Magnitudes use normalized little-endian 32-bit words. Zero is non-negative.
#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub struct BigInt {
    negative: bool,
    words: Vec<u32>,
}

impl BigInt {
    /// Converts a finite, integral binary64 value to its exact integer value.
    /// Returns `None` for nonfinite values or values with a fractional part.
    pub fn from_f64(number: f64, budget: &mut Budget) -> Result<Option<Self>, Error> {
        budget.charge(1)?;
        if !number.is_finite() || number.trunc() != number {
            return Ok(None);
        }
        if number == 0.0 {
            return budget.finish(Self::default()).map(Some);
        }
        // Every nonzero integral binary64 value is normal, with exponent >= 0.
        // Decode its significand directly; decimal formatting is unnecessary.
        let bits = number.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as usize - 1023;
        let significand = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
        let (significand, shift) = if exponent < 52 {
            (significand >> (52 - exponent), 0)
        } else {
            (significand, exponent - 52)
        };
        let length = exponent + 1;
        if budget.max_bits().is_some_and(|limit| length > limit) {
            return Err(Error::Limit);
        }
        let words = length.div_ceil(32);
        let significant_bits = (64 - significand.leading_zeros()) as usize;
        budget.charge(words + significant_bits)?;
        let mut magnitude = Self::zero_words(words)?;
        for bit in 0..significant_bits {
            if significand & (1u64 << bit) != 0 {
                let position = bit + shift;
                magnitude[position / 32] |= 1u32 << (position % 32);
            }
        }
        budget
            .finish(Self::normalized(number.is_sign_negative(), magnitude))
            .map(Some)
    }

    /// Constructs an exact unsigned integer, checking result size and work limits.
    pub fn from_u64(value: u64, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(1)?;
        let bits = (u64::BITS - value.leading_zeros()) as usize;
        if budget.max_bits().is_some_and(|limit| bits > limit) {
            return Err(Error::Limit);
        }
        let count = bits.div_ceil(32);
        budget.charge(count)?;
        let mut words = Self::zero_words(count)?;
        if let Some(low) = words.first_mut() {
            *low = value as u32;
        }
        if let Some(high) = words.get_mut(1) {
            *high = (value >> 32) as u32;
        }
        Ok(Self {
            negative: false,
            words,
        })
    }

    /// Constructs an exact signed integer, including the minimum native value.
    /// Size limits apply to the result's magnitude rather than its raw encoding.
    pub fn from_i64(value: i64, budget: &mut Budget) -> Result<Self, Error> {
        let mut result = Self::from_u64(value.unsigned_abs(), budget)?;
        result.negative = value < 0;
        Ok(result)
    }

    /// Returns the non-negative residue modulo 2^64 without allocating.
    /// Only the low two magnitude words contribute, even for very large inputs.
    /// The native result does not consume the BigInt result-size allowance.
    pub fn modulo_u64(&self, budget: &mut Budget) -> Result<u64, Error> {
        budget.charge(1 + self.words.len().min(2))?;
        let low = u64::from(self.words.first().copied().unwrap_or(0));
        let high = u64::from(self.words.get(1).copied().unwrap_or(0));
        let value = low | (high << 32);
        Ok(if self.negative {
            value.wrapping_neg()
        } else {
            value
        })
    }

    /// Parses unsigned digits without whitespace, a sign, prefixes, or separators.
    pub fn parse_digits(digits: &str, radix: u32, budget: &mut Budget) -> Result<Self, Error> {
        if !(2..=36).contains(&radix) {
            return Err(Error::InvalidRadix);
        }
        if digits.is_empty() {
            return Err(Error::InvalidDigit);
        }
        budget.charge(1)?;
        let mut value = Self::default();
        // Leave short inputs and explicit quotas on the per-digit path. Large
        // unaccounted inputs can multiply by an entire u32-sized digit group.
        if digits.len() > u32::BITS as usize
            && budget.max_bits().is_none()
            && budget.remaining_work().is_none()
        {
            if radix.is_power_of_two() {
                return Self::parse_power_of_two_digits(digits, radix);
            }
            let width = u32::MAX.ilog(radix) as usize;
            for group in digits.as_bytes().chunks(width) {
                let mut addend = 0;
                for &byte in group {
                    let digit = char::from(byte)
                        .to_digit(radix)
                        .ok_or(Error::InvalidDigit)?;
                    addend = addend * radix + digit;
                }
                value.words.try_reserve(1).map_err(|_| Error::Limit)?;
                value.multiply_add_small(radix.pow(group.len() as u32), addend);
            }
            return Ok(value);
        }
        for byte in digits.bytes() {
            let digit = char::from(byte)
                .to_digit(radix)
                .ok_or(Error::InvalidDigit)?;
            budget.charge(value.words.len().max(1))?;
            value.multiply_add_small(radix, digit);
            if budget
                .max_bits()
                .is_some_and(|limit| value.bit_length() > limit)
            {
                return Err(Error::Limit);
            }
        }
        Ok(value)
    }

    // Unaccounted inputs only: validate before reserving the complete magnitude,
    // then pack fixed-width digits directly into little-endian words.
    fn parse_power_of_two_digits(digits: &str, radix: u32) -> Result<Self, Error> {
        let digits = digits.trim_start_matches('0');
        if digits.is_empty() {
            return Ok(Self::default());
        }
        for byte in digits.bytes() {
            char::from(byte)
                .to_digit(radix)
                .ok_or(Error::InvalidDigit)?;
        }
        let width = radix.trailing_zeros() as usize;
        let bits = digits.len().checked_mul(width).ok_or(Error::Limit)?;
        let mut words = Self::zero_words(bits.div_ceil(32))?;
        for (index, byte) in digits.bytes().rev().enumerate() {
            let digit = char::from(byte)
                .to_digit(radix)
                .expect("validated radix digit");
            let bit = index * width;
            let offset = bit % 32;
            words[bit / 32] |= digit << offset;
            if offset + width > 32 {
                words[bit / 32 + 1] |= digit >> (32 - offset);
            }
        }
        Ok(Self::normalized(false, words))
    }

    /// Formats the integer using lowercase digits in radix 2 through 36.
    pub fn to_radix(&self, radix: u32, budget: &mut Budget) -> Result<String, Error> {
        if !(2..=36).contains(&radix) {
            return Err(Error::InvalidRadix);
        }
        budget.charge(self.words.len() + 1)?;
        if self.is_zero() {
            return Ok("0".into());
        }
        if radix.is_power_of_two() {
            let width = radix.trailing_zeros() as usize;
            let count = self.bit_length().div_ceil(width);
            budget.charge(count.checked_mul(2).ok_or(Error::Limit)?)?;
            let capacity = count
                .checked_add(usize::from(self.negative))
                .ok_or(Error::Limit)?;
            let mut digits = Vec::new();
            digits
                .try_reserve_exact(capacity)
                .map_err(|_| Error::Limit)?;
            if self.negative {
                digits.push(b'-');
            }
            for index in (0..count).rev() {
                let bit = index * width;
                let word = bit / 32;
                // A digit spans at most two words, including octal/base32
                // digits that cross a 32-bit magnitude boundary.
                let window = u64::from(self.words[word])
                    | (u64::from(self.words.get(word + 1).copied().unwrap_or(0)) << 32);
                let digit = ((window >> (bit % 32)) & u64::from(radix - 1)) as u32;
                digits.push(char::from_digit(digit, radix).expect("valid radix digit") as u8);
            }
            return Ok(String::from_utf8(digits).expect("radix digits are ASCII"));
        }
        // Extract the largest digit group that fits a magnitude word. Keep
        // one-word inputs on the existing single-digit path.
        let group_width = if self.words.len() == 1 {
            1
        } else {
            u32::MAX.ilog(radix)
        };
        let group_radix = radix.pow(group_width);
        let mut magnitude = Vec::new();
        magnitude
            .try_reserve_exact(self.words.len())
            .map_err(|_| Error::Limit)?;
        magnitude.extend_from_slice(&self.words);
        let mut digits = Vec::new();
        while !magnitude.is_empty() {
            budget.charge(magnitude.len())?;
            let mut remainder = 0u64;
            for word in magnitude.iter_mut().rev() {
                let n = (remainder << 32) | u64::from(*word);
                *word = (n / u64::from(group_radix)) as u32;
                remainder = n % u64::from(group_radix);
            }
            while magnitude.last() == Some(&0) {
                magnitude.pop();
            }
            digits
                .try_reserve(group_width as usize)
                .map_err(|_| Error::Limit)?;
            if group_width == 1 {
                digits.push(
                    char::from_digit(remainder as u32, radix).expect("valid radix digit") as u8,
                );
                continue;
            }
            let pad = !magnitude.is_empty();
            let mut chunk = remainder as u32;
            for index in 0..group_width {
                if index != 0 {
                    budget.charge(1)?;
                }
                digits
                    .push(char::from_digit(chunk % radix, radix).expect("valid radix digit") as u8);
                chunk /= radix;
                // Lower groups retain zeroes; the highest group is minimal.
                if chunk == 0 && !pad {
                    break;
                }
            }
        }
        if self.negative {
            digits.try_reserve(1).map_err(|_| Error::Limit)?;
            digits.push(b'-');
        }
        digits.reverse();
        Ok(String::from_utf8(digits).expect("radix digits are ASCII"))
    }

    /// Returns whether the integer is zero.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.words.is_empty()
    }

    /// Returns whether the integer is less than zero.
    #[must_use]
    pub fn is_negative(&self) -> bool {
        self.negative
    }

    /// Returns the number of bits in the magnitude, or zero for zero.
    #[must_use]
    pub fn bit_length(&self) -> usize {
        self.words.last().map_or(0, |word| {
            (self.words.len() - 1) * 32 + (32 - word.leading_zeros()) as usize
        })
    }

    /// Returns whether the integer is odd, regardless of its sign.
    #[must_use]
    pub fn is_odd(&self) -> bool {
        self.words.first().is_some_and(|word| word & 1 != 0)
    }

    /// Converts a non-negative integer to a host index when it fits exactly.
    #[must_use]
    pub fn to_usize(&self) -> Option<usize> {
        (!self.negative)
            .then(|| self.magnitude_to_usize())
            .flatten()
    }

    /// Rounds to binary64 using nearest, ties to even, including signed overflow.
    ///
    /// This implements the mathematical integer-to-Number conversion used by
    /// ECMA-262 21.1.1.1. It does not round intermediate words or allocate a copy.
    pub fn to_f64(&self, budget: &mut Budget) -> Result<f64, Error> {
        budget.charge(1)?;
        let mut length = self.bit_length();
        let sign = u64::from(self.negative) << 63;
        if length == 0 {
            return Ok(0.0);
        }
        if length > 1024 {
            return Ok(f64::from_bits(sign | f64::INFINITY.to_bits()));
        }
        budget.charge(length)?;
        let kept = length.min(53);
        let discarded = length - kept;
        let bit = |index: usize| (self.words[index / 32] >> (index % 32)) & 1;
        let mut significand = 0u64;
        for index in (discarded..length).rev() {
            significand = (significand << 1) | u64::from(bit(index));
        }
        if discarded > 0 {
            let guard = bit(discarded - 1) != 0;
            if guard && (significand & 1 != 0 || (0..discarded - 1).any(|index| bit(index) != 0)) {
                significand += 1;
                if significand == 1u64 << 53 {
                    significand >>= 1;
                    length += 1;
                }
            }
        }
        if length > 1024 {
            return Ok(f64::from_bits(sign | f64::INFINITY.to_bits()));
        }
        let exponent = (length as u64 - 1 + 1023) << 52;
        let fraction = (significand << (53 - kept)) & ((1u64 << 52) - 1);
        Ok(f64::from_bits(sign | exponent | fraction))
    }

    /// Compares mathematical values exactly, without rounding this integer to binary64.
    ///
    /// NaN is unordered. Infinities and fractional finite numbers are supported.
    pub fn cmp_f64(&self, number: f64, budget: &mut Budget) -> Result<Option<Ordering>, Error> {
        budget.charge(1)?;
        if number.is_nan() {
            return Ok(None);
        }
        if number.is_infinite() {
            return Ok(Some(if number.is_sign_positive() {
                Ordering::Less
            } else {
                Ordering::Greater
            }));
        }
        if self.is_zero() {
            return Ok(0.0f64.partial_cmp(&number));
        }
        if number == 0.0 || self.negative != number.is_sign_negative() {
            return Ok(Some(if self.negative {
                Ordering::Less
            } else {
                Ordering::Greater
            }));
        }
        let exponent = ((number.to_bits() >> 52) & 0x7ff) as i32 - 1023;
        let magnitude_order = if exponent < 0 {
            // Every nonzero integer has magnitude at least one.
            Ordering::Greater
        } else {
            let length = exponent as usize + 1;
            let mut order = self.bit_length().cmp(&length);
            if order.is_eq() {
                budget.charge(length)?;
                let significand = (number.to_bits() & ((1u64 << 52) - 1)) | (1u64 << 52);
                for bit in (0..length).rev() {
                    let integer_bit = (self.words[bit / 32] >> (bit % 32)) & 1;
                    let significand_bit = bit as i32 - (exponent - 52);
                    let number_bit = if (0..53).contains(&significand_bit) {
                        ((significand >> significand_bit) & 1) as u32
                    } else {
                        0
                    };
                    order = integer_bit.cmp(&number_bit);
                    if !order.is_eq() {
                        break;
                    }
                }
                if order.is_eq()
                    && exponent < 52
                    && significand & ((1u64 << (52 - exponent)) - 1) != 0
                {
                    order = Ordering::Less;
                }
            }
            order
        };
        Ok(Some(if self.negative {
            magnitude_order.reverse()
        } else {
            magnitude_order
        }))
    }

    /// Returns the negated integer.
    pub fn neg(&self, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(self.words.len() + 1)?;
        budget.finish(Self::normalized(!self.negative, self.words.clone()))
    }

    /// Adds two integers.
    pub fn add(&self, other: &Self, budget: &mut Budget) -> Result<Self, Error> {
        self.add_signed(other, other.negative, budget)
    }

    /// Subtracts another integer.
    pub fn sub(&self, other: &Self, budget: &mut Budget) -> Result<Self, Error> {
        self.add_signed(other, !other.negative, budget)
    }

    /// Multiplies two integers.
    pub fn mul(&self, other: &Self, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(1)?;
        if self.is_zero() || other.is_zero() {
            return Ok(Self::default());
        }
        let minimum_bits = self
            .bit_length()
            .checked_add(other.bit_length())
            .and_then(|n| n.checked_sub(1))
            .ok_or(Error::Limit)?;
        if budget.max_bits().is_some_and(|limit| minimum_bits > limit) {
            return Err(Error::Limit);
        }
        let work = self
            .words
            .len()
            .checked_mul(other.words.len())
            .and_then(|n| n.checked_add(self.words.len()))
            .ok_or(Error::Limit)?;
        budget.charge(work)?;
        // Unit magnitudes need only a signed copy after the ordinary work debit.
        let left_unit = self.words == [1];
        if left_unit || other.words == [1] {
            let mut result = if left_unit {
                other.clone()
            } else {
                self.clone()
            };
            result.negative = self.negative != other.negative;
            return budget.finish(result);
        }
        let length = self
            .words
            .len()
            .checked_add(other.words.len())
            .ok_or(Error::Limit)?;
        let mut words = Self::zero_words(length)?;
        for (i, a) in self.words.iter().enumerate() {
            let mut carry = 0u64;
            for (j, b) in other.words.iter().enumerate() {
                // The product, destination word, and carry sum to at most u64::MAX.
                let n = u64::from(*a) * u64::from(*b) + u64::from(words[i + j]) + carry;
                words[i + j] = n as u32;
                carry = n >> 32;
            }
            words[i + other.words.len()] = carry as u32;
        }
        budget.finish(Self::normalized(self.negative != other.negative, words))
    }

    /// Divides with truncation toward zero, returning quotient and remainder.
    ///
    /// The remainder is zero or has the dividend's sign (ECMA-262 6.1.6.2.5–6).
    pub fn div_rem(&self, other: &Self, budget: &mut Budget) -> Result<(Self, Self), Error> {
        budget.charge(self.words.len() + 1)?;
        if other.is_zero() {
            return Err(Error::DivisionByZero);
        }
        if self.cmp_magnitude(other).is_lt() {
            return Ok((Self::default(), budget.finish(self.clone())?));
        }
        // Accounted division retains its per-word charges and partial refusals.
        if other.words == [1] && budget.remaining_work().is_none() {
            let mut quotient = self.clone();
            quotient.negative = self.negative != other.negative;
            return Ok((budget.finish(quotient)?, Self::default()));
        }
        let mut quotient = Self::zero_words(self.words.len())?;
        if other.words.len() == 1 {
            let divisor = u64::from(other.words[0]);
            let mut remainder = 0u64;
            for (word, output) in self.words.iter().zip(&mut quotient).rev() {
                budget.charge(4)?;
                // remainder < divisor <= u32::MAX: the combined dividend
                // fits u64, and its quotient fits the next u32 output word.
                let dividend = (remainder << 32) | u64::from(*word);
                *output = (dividend / divisor) as u32;
                remainder = dividend % divisor;
            }
            let remainder = if self.negative {
                -(remainder as i64)
            } else {
                remainder as i64
            };
            return Ok((
                budget.finish(Self::normalized(self.negative != other.negative, quotient))?,
                budget.finish(Self::from(remainder))?,
            ));
        }
        if other.words.len() == 2
            && budget.max_bits().is_none()
            && budget.remaining_work().is_none()
        {
            let divisor = (u128::from(other.words[1]) << 32) | u128::from(other.words[0]);
            let mut remainder = 0u128;
            for (word, output) in self.words.iter().zip(&mut quotient).rev() {
                // remainder < divisor <= u64::MAX, so this dividend fits
                // 96 bits and its quotient fits one u32 magnitude word.
                let dividend = (remainder << 32) | u128::from(*word);
                *output = (dividend / divisor) as u32;
                remainder = dividend % divisor;
            }
            let mut remainder = Self::from_u64(remainder as u64, budget)?;
            remainder.negative = self.negative && !remainder.is_zero();
            return Ok((
                budget.finish(Self::normalized(self.negative != other.negative, quotient))?,
                budget.finish(remainder)?,
            ));
        }
        let mut remainder = Self::default();
        let step_work = other
            .words
            .len()
            .checked_add(1)
            .and_then(|n| n.checked_mul(4))
            .ok_or(Error::Limit)?;
        // Binary long division maintains 0 <= remainder < divisor after each bit.
        for bit in (0..self.bit_length()).rev() {
            budget.charge(step_work)?;
            remainder.multiply_add_small(2, (self.words[bit / 32] >> (bit % 32)) & 1);
            if !remainder.cmp_magnitude(other).is_lt() {
                remainder =
                    Self::normalized(false, Self::sub_magnitudes(&remainder.words, &other.words));
                quotient[bit / 32] |= 1 << (bit % 32);
            }
        }
        let quotient =
            budget.finish(Self::normalized(self.negative != other.negative, quotient))?;
        remainder.negative = self.negative && !remainder.is_zero();
        Ok((quotient, budget.finish(remainder)?))
    }

    /// Raises this integer to a non-negative integer power (ECMA-262 6.1.6.2.3).
    pub fn pow(&self, exponent: &Self, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(self.words.len() + 1)?;
        if exponent.negative {
            return Err(Error::NegativeExponent);
        }
        if exponent.is_zero() {
            return budget.finish(Self::from(1));
        }
        if self.is_zero() {
            return Ok(Self::default());
        }
        if self.words == [1] {
            return budget.finish(Self::from(if self.negative && exponent.is_odd() {
                -1
            } else {
                1
            }));
        }
        let mut exponent = exponent.to_usize().ok_or(Error::Limit)?;
        let minimum_bits = (self.bit_length() - 1)
            .checked_mul(exponent)
            .and_then(|n| n.checked_add(1))
            .ok_or(Error::Limit)?;
        if budget.max_bits().is_some_and(|limit| minimum_bits > limit) {
            return Err(Error::Limit);
        }
        let mut base = self.clone();
        let mut result = Self::from(1);
        while exponent != 0 {
            if exponent & 1 != 0 {
                result = result.mul(&base, budget)?;
            }
            exponent >>= 1;
            if exponent != 0 {
                base = base.mul(&base, budget)?;
            }
        }
        Ok(result)
    }

    /// Shifts left; negative counts shift right with rounding toward minus infinity.
    pub fn shl(&self, count: &Self, budget: &mut Budget) -> Result<Self, Error> {
        self.shift(count, count.negative, budget)
    }

    /// Shifts right with rounding toward minus infinity; negative counts shift left.
    pub fn shr(&self, count: &Self, budget: &mut Budget) -> Result<Self, Error> {
        self.shift(count, !count.negative, budget)
    }

    /// Complements every bit, including the infinite sign extension.
    pub fn bitnot(&self, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(self.words.len() + 1)?;
        if self.negative && self.words == [1] {
            return budget.finish(Self::default());
        }
        let words = if self.negative {
            Self::sub_magnitudes(&self.words, &[1])
        } else {
            Self::add_magnitudes(&self.words, &[1])
        };
        budget.finish(Self::normalized(!self.negative, words))
    }

    /// Combines infinitely sign-extended bits (ECMA-262 6.1.6.2.17).
    pub fn bitwise(&self, other: &Self, op: BitwiseOp, budget: &mut Budget) -> Result<Self, Error> {
        // An extra word preserves the sign after a finite two's complement operation.
        let width = self
            .words
            .len()
            .max(other.words.len())
            .checked_add(1)
            .ok_or(Error::Limit)?;
        budget.charge(width.checked_mul(6).ok_or(Error::Limit)?)?;
        if self.is_zero() || other.is_zero() {
            return budget.finish(match op {
                BitwiseOp::And => Self::default(),
                BitwiseOp::Or | BitwiseOp::Xor => {
                    if self.is_zero() {
                        other.clone()
                    } else {
                        self.clone()
                    }
                }
            });
        }
        if self == other {
            return budget.finish(match op {
                BitwiseOp::Xor => Self::default(),
                BitwiseOp::And | BitwiseOp::Or => self.clone(),
            });
        }
        let mut left = self.twos_complement(width)?;
        let right = other.twos_complement(width)?;
        for (a, b) in left.iter_mut().zip(right) {
            *a = match op {
                BitwiseOp::And => *a & b,
                BitwiseOp::Or => *a | b,
                BitwiseOp::Xor => *a ^ b,
            };
        }
        let negative = left[width - 1] >> 31 != 0;
        if negative {
            Self::negate_words(&mut left);
        }
        budget.finish(Self::normalized(negative, left))
    }

    /// Reduces modulo 2^bits, interpreting the result as a signed integer.
    pub fn as_int_n(&self, bits: u64, budget: &mut Budget) -> Result<Self, Error> {
        self.truncate_width(bits, true, budget)
    }

    /// Reduces modulo 2^bits, interpreting the result as an unsigned integer.
    pub fn as_uint_n(&self, bits: u64, budget: &mut Budget) -> Result<Self, Error> {
        self.truncate_width(bits, false, budget)
    }

    fn truncate_width(&self, bits: u64, signed: bool, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(1)?;
        if bits == 0 || self.is_zero() {
            return budget.finish(Self::default());
        }
        let length = self.bit_length() as u64;
        if (signed && length < bits) || (!signed && !self.negative && length <= bits) {
            // Huge widths need no width-sized allocation when the value fits.
            if budget
                .max_bits()
                .is_some_and(|limit| self.bit_length() > limit)
            {
                return Err(Error::Limit);
            }
            budget.charge(self.words.len())?;
            let mut words = Self::zero_words(self.words.len())?;
            words.copy_from_slice(&self.words);
            return budget.finish(Self {
                negative: self.negative,
                words,
            });
        }
        if !signed
            && self.negative
            && length < bits
            && budget.max_bits().is_some_and(|limit| bits > limit as u64)
        {
            // Here 2^bits - |value| has exactly bits magnitude bits. Reject an
            // opted-in size quota before reserving the potentially huge output.
            return Err(Error::Limit);
        }
        let count = usize::try_from(bits.div_ceil(32)).map_err(|_| Error::Limit)?;
        budget.charge(count)?;
        let mut words = Self::zero_words(count)?;
        let copied = count.min(self.words.len());
        budget.charge(copied)?;
        words[..copied].copy_from_slice(&self.words[..copied]);
        if self.negative {
            budget.charge(count)?;
            Self::negate_words(&mut words);
        }
        let mask = if bits.is_multiple_of(32) {
            u32::MAX
        } else {
            (1u32 << (bits % 32)) - 1
        };
        words[count - 1] &= mask;
        let negative = signed && words[count - 1] & (1u32 << ((bits - 1) % 32)) != 0;
        if negative {
            budget.charge(count)?;
            Self::negate_words(&mut words);
            words[count - 1] &= mask;
        }
        budget.charge(count)?;
        budget.finish(Self::normalized(negative, words))
    }

    fn shift(&self, count: &Self, right: bool, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(self.words.len() + 1)?;
        if self.is_zero() {
            return Ok(Self::default());
        }
        let count = count.magnitude_to_usize();
        if right && count.is_none_or(|count| count >= self.bit_length()) {
            return budget.finish(Self::from(if self.negative { -1 } else { 0 }));
        }
        let count = count.ok_or(Error::Limit)?;
        let whole = count / 32;
        let part = count % 32;
        if right {
            let discarded = self.negative
                && (self.words[..whole].iter().any(|&word| word != 0)
                    || (part != 0 && self.words[whole] & ((1 << part) - 1) != 0));
            let mut words = self.words[whole..].to_vec();
            if part != 0 {
                let mut carry = 0;
                for word in words.iter_mut().rev() {
                    let next = *word << (32 - part);
                    *word = (*word >> part) | carry;
                    carry = next;
                }
            }
            let mut result = Self::normalized(self.negative, words);
            if self.negative && discarded {
                result.multiply_add_small(1, 1);
                result.negative = true;
            }
            budget.finish(result)
        } else {
            let bits = self.bit_length().checked_add(count).ok_or(Error::Limit)?;
            if budget.max_bits().is_some_and(|limit| bits > limit) {
                return Err(Error::Limit);
            }
            let length = bits.div_ceil(32);
            budget.charge(length)?;
            let mut words = Self::zero_words(length)?;
            let mut carry = 0u64;
            for (i, &word) in self.words.iter().enumerate() {
                let shifted = (u64::from(word) << part) | carry;
                words[i + whole] = shifted as u32;
                carry = shifted >> 32;
            }
            if carry != 0 {
                words[whole + self.words.len()] = carry as u32;
            }
            budget.finish(Self::normalized(self.negative, words))
        }
    }

    fn magnitude_to_usize(&self) -> Option<usize> {
        if self.bit_length() > usize::BITS as usize {
            return None;
        }
        Some(
            self.words
                .iter()
                .enumerate()
                .fold(0, |n, (i, &word)| n | ((word as usize) << (i * 32))),
        )
    }

    fn zero_words(length: usize) -> Result<Vec<u32>, Error> {
        // Large shifts can request storage far beyond addressable memory even
        // without a host quota. Reject reservation failure before initializing.
        let mut words = Vec::new();
        words.try_reserve_exact(length).map_err(|_| Error::Limit)?;
        words.resize(length, 0);
        Ok(words)
    }

    fn twos_complement(&self, width: usize) -> Result<Vec<u32>, Error> {
        let mut words = Vec::new();
        words.try_reserve_exact(width).map_err(|_| Error::Limit)?;
        words.extend_from_slice(&self.words[..self.words.len().min(width)]);
        words.resize(width, 0);
        if self.negative {
            Self::negate_words(&mut words);
        }
        Ok(words)
    }

    fn negate_words(words: &mut [u32]) {
        let mut carry = true;
        for word in words {
            let (n, overflow) = (!*word).overflowing_add(u32::from(carry));
            *word = n;
            carry = overflow;
        }
    }

    fn add_signed(&self, other: &Self, negative: bool, budget: &mut Budget) -> Result<Self, Error> {
        budget.charge(self.words.len().max(other.words.len()) + 1)?;
        let (negative, words) = if self.negative == negative {
            (negative, Self::add_magnitudes(&self.words, &other.words))
        } else {
            match self.cmp_magnitude(other) {
                Ordering::Equal => (false, Vec::new()),
                Ordering::Greater => (
                    self.negative,
                    Self::sub_magnitudes(&self.words, &other.words),
                ),
                Ordering::Less => (negative, Self::sub_magnitudes(&other.words, &self.words)),
            }
        };
        budget.finish(Self::normalized(negative, words))
    }

    fn normalized(negative: bool, mut words: Vec<u32>) -> Self {
        while words.last() == Some(&0) {
            words.pop();
        }
        Self {
            negative: negative && !words.is_empty(),
            words,
        }
    }

    fn cmp_magnitude(&self, other: &Self) -> Ordering {
        self.words
            .len()
            .cmp(&other.words.len())
            .then_with(|| self.words.iter().rev().cmp(other.words.iter().rev()))
    }

    fn multiply_add_small(&mut self, multiplier: u32, addend: u32) {
        let mut carry = u64::from(addend);
        for word in &mut self.words {
            let n = u64::from(*word) * u64::from(multiplier) + carry;
            *word = n as u32;
            carry = n >> 32;
        }
        if carry != 0 {
            self.words.push(carry as u32);
        }
    }

    fn add_magnitudes(a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut result = Vec::with_capacity(a.len().max(b.len()) + 1);
        let mut carry = 0u64;
        for i in 0..a.len().max(b.len()) {
            let n = u64::from(a.get(i).copied().unwrap_or(0))
                + u64::from(b.get(i).copied().unwrap_or(0))
                + carry;
            result.push(n as u32);
            carry = n >> 32;
        }
        if carry != 0 {
            result.push(carry as u32);
        }
        result
    }

    // Requires a >= b. Each subtraction uses explicit unsigned borrow.
    fn sub_magnitudes(a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut result = Vec::with_capacity(a.len());
        let mut borrow = false;
        for (i, word) in a.iter().enumerate() {
            let (n, b1) = word.overflowing_sub(b.get(i).copied().unwrap_or(0));
            let (n, b2) = n.overflowing_sub(u32::from(borrow));
            result.push(n);
            borrow = b1 || b2;
        }
        debug_assert!(!borrow);
        result
    }
}

impl From<i64> for BigInt {
    fn from(value: i64) -> Self {
        if value == 0 {
            return Self::default();
        }
        let magnitude = value.unsigned_abs();
        Self::normalized(value < 0, vec![magnitude as u32, (magnitude >> 32) as u32])
    }
}

// Hexadecimal host formatting is linear, streaming, and does not perform division.
impl fmt::LowerHex for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negative {
            f.write_str("-")?;
        }
        if f.alternate() {
            f.write_str("0x")?;
        }
        let mut words = self.words.iter().rev();
        write!(f, "{:x}", words.next().unwrap_or(&0))?;
        for word in words {
            write!(f, "{word:08x}")?;
        }
        Ok(())
    }
}

impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.cmp_magnitude(other),
            (true, true) => other.cmp_magnitude(self),
        }
    }
}
impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
mod result_storage_tests {
    use super::{BigInt, BitwiseOp, Budget};

    #[test]
    fn returned_zero_releases_general_bitwise_result_storage() {
        let mut unlimited = Budget::with_limits(None, None);
        let high = BigInt::from(1)
            .shl(&BigInt::from(4096), &mut unlimited)
            .unwrap();
        let low = high.sub(&BigInt::from(1), &mut unlimited).unwrap();
        let work = (high.bit_length().div_ceil(32) + 1) * 6;
        let mut budget = Budget::new(0, work);
        let zero = high.bitwise(&low, BitwiseOp::And, &mut budget).unwrap();
        assert!(zero.is_zero());
        assert_eq!(zero.words.capacity(), 0);
        assert_eq!(budget.remaining_work(), Some(0));
    }
}
