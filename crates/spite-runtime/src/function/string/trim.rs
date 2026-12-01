//! TrimString and its three mandatory methods (22.1.3.32–34).

use super::StringBuiltin;
use crate::{Error, Realm, Value};
use spite_core::Span;

impl Realm {
    pub(super) fn string_trim(
        &mut self,
        builtin: StringBuiltin,
        receiver: Value,
        span: Span,
    ) -> Result<Value, Error> {
        Self::require_object_coercible(&receiver, span)?;
        let string = self.string(receiver, span)?;
        self.object_work(span, |_, budget| budget.charge(string.len()))?;
        let mut units = string.code_units();
        if !matches!(builtin, StringBuiltin::TrimEnd) {
            let start = units
                .iter()
                .position(|&unit| !is_space(unit))
                .unwrap_or(units.len());
            units = &units[start..];
        }
        if !matches!(builtin, StringBuiltin::TrimStart) {
            let end = units
                .iter()
                .rposition(|&unit| !is_space(unit))
                .map_or(0, |last| last + 1);
            units = &units[..end];
        }
        let length = units.len();
        if length == string.len() {
            let value = Value::String(string);
            self.check_string(&value, span)?;
            self.object_work(span, |_, budget| budget.charge(length))?;
            return Ok(value);
        }
        self.copy_string_units(units, span)
    }
}

fn is_space(unit: u16) -> bool {
    // Every current WhiteSpace/LineTerminator code point is in the BMP.
    // Surrogates, whether paired or not, cannot form a trimmable code point.
    char::from_u32(u32::from(unit))
        .is_some_and(|ch| spite_core::is_whitespace(ch) || spite_core::is_line_terminator(ch))
}
