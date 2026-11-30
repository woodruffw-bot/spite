//! BigInt width conversions with ordered ToIndex/ToBigInt (21.2.2.1–2).

use crate::{Error, Realm, Value};
use spite_core::Span;

impl Realm {
    pub(crate) fn bigint_width(
        &mut self,
        bits: Value,
        value: Value,
        signed: bool,
        span: Span,
    ) -> Result<Value, Error> {
        // Width conversion completes before any coercion of the integer value.
        let bits =
            self.index_from_value(bits, span, "BigInt width is outside the safe integer range")?;
        let value = self.bigint(value, span)?;
        self.integer_work(span, |budget| {
            if signed {
                value.as_int_n(bits, budget)
            } else {
                value.as_uint_n(bits, budget)
            }
        })
        .map(Value::BigInt)
    }
}
