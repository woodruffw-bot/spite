//! Legacy Annex B built-ins.

use super::{Builtin, uri};
use crate::{Error, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Global {
    Escape,
    Unescape,
}

impl Global {
    const ALL: [Self; 2] = [Self::Escape, Self::Unescape];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Escape => "escape",
            Self::Unescape => "unescape",
        }
    }
}

impl Realm {
    pub(super) fn annex_b_global_intrinsics(
        &mut self,
        prototype: &ObjectHandle,
        span: Span,
    ) -> Result<[ObjectHandle; 2], Error> {
        Ok([
            self.new_builtin(prototype, Builtin::AnnexBGlobal(Global::Escape), span)?,
            self.new_builtin(prototype, Builtin::AnnexBGlobal(Global::Unescape), span)?,
        ])
    }

    pub(crate) fn define_annex_b_globals(
        &mut self,
        object: &ObjectHandle,
        span: Span,
    ) -> Result<(), Error> {
        let intrinsics = self.record.intrinsics.as_ref().expect("initialized");
        let functions = intrinsics.annex_b_globals.clone();
        for (method, function) in Global::ALL.into_iter().zip(functions) {
            self.define_builtin_property(
                object,
                method.name(),
                Value::Object(function),
                true,
                span,
            )?;
        }
        Ok(())
    }

    #[inline(never)]
    pub(super) fn annex_b_global(
        &mut self,
        method: Global,
        value: Value,
        span: Span,
    ) -> Result<Value, Error> {
        let string = self.string(value, span)?;
        let mut result = Vec::new();
        match method {
            // B.2.1.1 works on individual UTF-16 code units.
            Global::Escape => {
                for &unit in string.code_units() {
                    let mut escaped = [0; 6];
                    self.append_annex_b_units(&mut result, escape_unit(unit, &mut escaped), span)?;
                }
            }
            // B.2.1.2 copies malformed escapes verbatim and never rescans output.
            Global::Unescape => {
                let mut units = string.code_units();
                while let Some((&first, rest)) = units.split_first() {
                    let (unit, consumed) = if first == u16::from(b'%') {
                        decode_escape(rest).unwrap_or((first, 0))
                    } else {
                        (first, 0)
                    };
                    self.append_annex_b_units(&mut result, &[unit], span)?;
                    units = &rest[consumed..];
                }
            }
        }
        Ok(Value::String(JsString::from_code_units(result)))
    }

    pub(super) fn append_annex_b_units(
        &mut self,
        result: &mut Vec<u16>,
        units: &[u16],
        span: Span,
    ) -> Result<(), Error> {
        let capacity_error = || Error::Limit {
            span,
            message: "Annex B string output exceeds host or platform capacity".into(),
        };
        let length = result
            .len()
            .checked_add(units.len())
            .ok_or_else(capacity_error)?;
        if self
            .agent
            .limits
            .max_string_units
            .is_some_and(|limit| length > limit)
        {
            return Err(capacity_error());
        }
        let movement = if length > result.capacity() {
            result.len()
        } else {
            0
        };
        self.object_work(span, |_, budget| {
            budget.charge(movement)?;
            budget.charge(units.len())
        })?;
        result
            .try_reserve(units.len())
            .map_err(|_| capacity_error())?;
        result.extend_from_slice(units);
        Ok(())
    }
}

fn escape_unit(unit: u16, output: &mut [u16; 6]) -> &[u16] {
    if u8::try_from(unit)
        .is_ok_and(|byte| byte.is_ascii_alphanumeric() || b"_@*+-./".contains(&byte))
    {
        output[0] = unit;
        return &output[..1];
    }
    output[0] = u16::from(b'%');
    let digits = if unit <= 0xff {
        &mut output[1..3]
    } else {
        output[1] = u16::from(b'u');
        &mut output[2..]
    };
    let mut value = unit;
    for digit in digits.iter_mut().rev() {
        *digit = u16::from(uri::HEX[usize::from(value & 0xf)]);
        value >>= 4;
    }
    if unit <= 0xff { &output[..3] } else { output }
}

fn decode_escape(rest: &[u16]) -> Option<(u16, usize)> {
    let (hex, consumed) = match rest {
        [0x75, digits @ ..] if digits.len() >= 4 => (&digits[..4], 5),
        [_, _, ..] => (&rest[..2], 2),
        _ => return None,
    };
    let unit = hex.iter().try_fold(0, |value, &digit| {
        Some((value << 4) | u16::from(uri::hex_digit(digit)?))
    })?;
    Some((unit, consumed))
}

#[cfg(test)]
mod tests {
    use crate::{Error, Realm, Value};

    #[test]
    fn legacy_globals_use_utf16_units_and_preserve_malformed_escapes() {
        let mut realm = Realm::default();
        let result = realm.eval(r#"
            escape('@*_+-./Az09 #%é€😀\uD800') === '@*_+-./Az09%20%23%25%E9%u20AC%uD83D%uDE00%uD800' &&
            unescape('%uD800%00%fF%u20ac%u12Q4%U0000%2520%u123%2') ===
                '\uD800\0ÿ€%u12Q4%U0000%20%u123%2' &&
            escape() === 'undefined' && unescape() === 'undefined' &&
            escape.name === 'escape' && unescape.name === 'unescape' &&
            escape.length === 1 && unescape.length === 1
        "#);
        assert_eq!(result, Ok(Value::Boolean(true)));
        realm.agent.limits.max_string_units = Some(3);
        assert!(matches!(
            realm.eval("escape('€')"),
            Err(Error::Limit { .. })
        ));
    }
}
