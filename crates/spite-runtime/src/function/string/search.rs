//! UTF-16 substring search and predicates (22.1.3.7–9/11/24, 6.1.4.1–2).

use super::StringBuiltin;
use crate::{Error, ExceptionKind, Realm, Value};
use spite_core::{JsString, Span, WellKnownSymbol};

impl Realm {
    pub(crate) fn string_index_of(
        &mut self,
        receiver: Value,
        search: Value,
        position: Value,
        backwards: bool,
        span: Span,
    ) -> Result<Value, Error> {
        Self::require_object_coercible(&receiver, span)?;
        let string = self.string(receiver, span)?;
        let search = self.string(search, span)?;
        let number = self.number(position, span)?;
        // lastIndexOf explicitly maps NaN (including undefined) to +Infinity;
        // indexOf instead uses ToIntegerOrInfinity's zero result.
        let position = if number.is_nan() {
            if backwards { f64::INFINITY } else { 0.0 }
        } else {
            number.trunc()
        };
        let start = clamp_position(position, string.len());
        let result = self.find_string(&string, &search, start, backwards, span)?;
        Ok(Value::Number(result.map_or(-1.0, |index| index as f64)))
    }

    pub(super) fn string_search_predicate(
        &mut self,
        builtin: StringBuiltin,
        receiver: Value,
        search: Value,
        position: Value,
        span: Span,
    ) -> Result<Value, Error> {
        Self::require_object_coercible(&receiver, span)?;
        let string = self.string(receiver, span)?;
        // IsRegExp precedes conversion of the search string and position, even
        // when the result could otherwise be determined without searching.
        if self.is_regexp(&search, span)? {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "String search predicate does not accept a regular expression",
            ));
        }
        let search = self.string(search, span)?;
        let position =
            if matches!(builtin, StringBuiltin::EndsWith) && matches!(position, Value::Undefined) {
                string.len()
            } else {
                let number = self.number(position, span)?;
                let integer = if number.is_nan() { 0.0 } else { number.trunc() };
                clamp_position(integer, string.len())
            };
        if matches!(builtin, StringBuiltin::Includes) {
            return self
                .find_string(&string, &search, position, false, span)
                .map(|result| Value::Boolean(result.is_some()));
        }
        let range = if matches!(builtin, StringBuiltin::EndsWith) {
            position
                .checked_sub(search.len())
                .map(|start| start..position)
        } else {
            position
                .checked_add(search.len())
                .filter(|&end| end <= string.len())
                .map(|end| position..end)
        };
        let Some(range) = range else {
            return Ok(Value::Boolean(false));
        };
        self.object_work(span, |_, budget| budget.charge(search.len()))?;
        Ok(Value::Boolean(
            &string.code_units()[range] == search.code_units(),
        ))
    }

    /// IsRegExp (7.2.6), including the observable Symbol.match override.
    pub(crate) fn is_regexp(&mut self, value: &Value, span: Span) -> Result<bool, Error> {
        let Value::Object(object) = value else {
            return Ok(false);
        };
        let matcher = self.get_property(object, &WellKnownSymbol::Match.symbol(), span)?;
        if !matches!(matcher, Value::Undefined) {
            return Ok(self.to_boolean(&matcher));
        }
        self.object_work(span, |objects, _| {
            Ok(objects.inspect(object)?.regexp_data().is_some())
        })
    }

    pub(super) fn find_string(
        &mut self,
        string: &JsString,
        search: &JsString,
        start: usize,
        backwards: bool,
        span: Span,
    ) -> Result<Option<usize>, Error> {
        let Some(last) = string.len().checked_sub(search.len()) else {
            return Ok(None);
        };
        let start = if backwards { start.min(last) } else { start };
        if search.is_empty() {
            return Ok(Some(start));
        }
        if start > last {
            return Ok(None);
        }
        // Without work accounting or an agent termination handle, this scan
        // has no observable per-candidate checks. Slice iterators let the
        // optimizer keep the UTF-16 comparison loop independent of the Realm.
        if self.agent.remaining_steps.is_none() && self.agent.atomic_waits.is_none() {
            let units = if backwards {
                &string.code_units()[..start + search.len()]
            } else {
                &string.code_units()[start..]
            };
            let mut candidates = units.windows(search.len());
            return Ok(if backwards {
                candidates.rposition(|candidate| candidate == search.code_units())
            } else {
                candidates
                    .position(|candidate| candidate == search.code_units())
                    .map(|offset| start + offset)
            });
        }
        let count = if backwards {
            start + 1
        } else {
            last - start + 1
        };
        for offset in 0..count {
            let index = if backwards {
                start - offset
            } else {
                start + offset
            };
            // The simple search is potentially quadratic. Charge each candidate
            // comparison before accessing its units, including failed matches.
            self.object_work(span, |_, budget| budget.charge(search.len()))?;
            if &string.code_units()[index..index + search.len()] == search.code_units() {
                return Ok(Some(index));
            }
        }
        Ok(None)
    }
}

fn clamp_position(position: f64, length: usize) -> usize {
    (position.max(0.0).min(length as f64) as usize).min(length)
}
