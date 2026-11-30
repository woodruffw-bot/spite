//! Optional magnitude and work limits for integer operations.

use crate::{BigInt, Error};

/// Limits integer result size and remaining arithmetic work.
#[derive(Clone, Debug)]
pub struct Budget {
    max_bits: Option<usize>,
    remaining_work: Option<usize>,
}

impl Budget {
    /// Sets the maximum result magnitude in bits and available work units.
    #[must_use]
    pub fn new(max_bits: usize, work: usize) -> Self {
        Self::with_work_limit(max_bits, Some(work))
    }

    /// Sets the maximum result magnitude and an optional work limit.
    /// `None` disables work accounting while retaining the result size limit.
    #[must_use]
    pub fn with_work_limit(max_bits: usize, work: Option<usize>) -> Self {
        Self::with_limits(Some(max_bits), work)
    }

    /// Sets optional result-magnitude and work limits. `None` disables a quota.
    #[must_use]
    pub fn with_limits(max_bits: Option<usize>, work: Option<usize>) -> Self {
        Self {
            max_bits,
            remaining_work: work,
        }
    }

    /// Returns the unspent work units, or `None` when work is unlimited.
    #[must_use]
    pub fn remaining_work(&self) -> Option<usize> {
        self.remaining_work
    }

    /// Reserves work before an operation, including caller-owned conversion work.
    pub fn charge(&mut self, work: usize) -> Result<(), Error> {
        if let Some(remaining) = &mut self.remaining_work {
            *remaining = remaining.checked_sub(work).ok_or(Error::Limit)?;
        }
        Ok(())
    }

    pub(super) fn max_bits(&self) -> Option<usize> {
        self.max_bits
    }

    pub(super) fn finish(&self, value: BigInt) -> Result<BigInt, Error> {
        if self
            .max_bits
            .is_some_and(|limit| value.bit_length() > limit)
        {
            Err(Error::Limit)
        } else if value.is_zero() {
            Ok(BigInt::default())
        } else {
            Ok(value)
        }
    }
}
