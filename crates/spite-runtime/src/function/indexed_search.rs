//! Element searches shared by Array and TypedArray (23.1.3 and 23.2.3).

use crate::{Error, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};

#[derive(Clone, Copy)]
pub(super) enum IndexedSearch {
    Includes,
    IndexOf,
    LastIndexOf,
}

impl Realm {
    pub(super) fn indexed_search(
        &mut self,
        object: &ObjectHandle,
        length: u64,
        kind: IndexedSearch,
        search: Value,
        from: Option<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let includes = matches!(kind, IndexedSearch::Includes);
        let backwards = matches!(kind, IndexedSearch::LastIndexOf);
        let missing = if includes {
            Value::Boolean(false)
        } else {
            Value::Number(-1.0)
        };
        // Empty receivers do not coerce fromIndex. For lastIndexOf only an
        // absent argument defaults to length - 1; explicit undefined means 0.
        if length == 0 {
            return Ok(missing);
        }
        let integer = match from {
            None if backwards => (length - 1) as f64,
            value => self.integer_or_infinity(value.unwrap_or(Value::Undefined), span)?,
        };
        let start = if integer >= 0.0 {
            if backwards {
                integer.min((length - 1) as f64)
            } else {
                integer
            }
        } else if backwards {
            length as f64 + integer
        } else {
            (length as f64 + integer).max(0.0)
        };
        if start < 0.0 || start >= length as f64 {
            return Ok(missing);
        }
        // The captured length bounds every visited index below 2^53 - 1.
        let start = start as u64;
        let count = if backwards { start + 1 } else { length - start };
        for offset in 0..count {
            self.tick(span)?;
            let index = if backwards {
                start - offset
            } else {
                start + offset
            };
            let key = JsString::from_index(index);
            // includes uses Get even for absent indices. The other searches
            // call HasProperty first. The receiver supplies the internal methods.
            if !includes && !self.has_property(object, &key, span)? {
                continue;
            }
            let element = self.get_property(object, &key, span)?;
            let equal = self.object_work(span, |_, budget| {
                budget.value(&search)?;
                budget.value(&element)?;
                Ok(match (&search, &element) {
                    (Value::Number(a), Value::Number(b)) if includes => {
                        a == b || (a.is_nan() && b.is_nan())
                    }
                    _ => search.strictly_equal(&element),
                })
            })?;
            if equal {
                return Ok(if includes {
                    Value::Boolean(true)
                } else {
                    Value::Number(index as f64)
                });
            }
        }
        Ok(missing)
    }
}
