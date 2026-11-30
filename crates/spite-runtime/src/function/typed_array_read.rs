//! TypedArray indexed access, searches, reductions, and strings (23.2.3).

use super::indexed_search::IndexedSearch;
use super::typed_array_methods::Method;
use crate::{Error, ExceptionKind, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};

impl Realm {
    pub(super) fn typed_array_read_method(
        &mut self,
        method: Method,
        receiver: Value,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        // ValidateTypedArray precedes every argument conversion and callback
        // check. Later user code may invalidate indices in the captured range.
        let witness = self.typed_array_validate(receiver, span)?;
        match method {
            Method::At => self.typed_array_read_at(
                &witness.object,
                witness.length,
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            Method::Includes | Method::IndexOf | Method::LastIndexOf => {
                let kind = match method {
                    Method::Includes => IndexedSearch::Includes,
                    Method::IndexOf => IndexedSearch::IndexOf,
                    Method::LastIndexOf => IndexedSearch::LastIndexOf,
                    _ => unreachable!("only TypedArray search methods reach this dispatch"),
                };
                self.indexed_search(
                    &witness.object,
                    witness.length,
                    kind,
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next(),
                    span,
                )
            }
            Method::Reduce | Method::ReduceRight => self.typed_array_read_reduce(
                &witness.object,
                witness.length,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next(),
                matches!(method, Method::ReduceRight),
                span,
            ),
            Method::Join | Method::ToLocaleString => {
                let locale = matches!(method, Method::ToLocaleString);
                let separator = if locale {
                    // The existing non-402 host uses comma. Reserved locale
                    // arguments are neither converted nor forwarded.
                    JsString::from(",")
                } else {
                    let separator = arguments.next().unwrap_or(Value::Undefined);
                    if matches!(separator, Value::Undefined) {
                        JsString::from(",")
                    } else {
                        // Even an empty TypedArray converts its separator.
                        self.string(separator, span)?
                    }
                };
                self.typed_array_read_string(
                    &witness.object,
                    witness.length,
                    &separator,
                    locale,
                    span,
                )
            }
            _ => unreachable!("TypedArray callback methods have their own dispatch"),
        }
    }

    fn typed_array_read_at(
        &mut self,
        object: &ObjectHandle,
        length: u64,
        index: Value,
        span: Span,
    ) -> Result<Value, Error> {
        // 23.2.3.1: use the captured length, then Get the live indexed value.
        let relative = self.integer_or_infinity(index, span)?;
        let index = if relative >= 0.0 {
            relative
        } else {
            length as f64 + relative
        };
        if index < 0.0 || index >= length as f64 {
            return Ok(Value::Undefined);
        }
        // The witness bounds finite integral indices below 2^53 - 1.
        self.get_property(object, &JsString::from_index(index as u64), span)
    }

    fn typed_array_read_reduce(
        &mut self,
        object: &ObjectHandle,
        length: u64,
        callback: Value,
        mut accumulator: Option<Value>,
        backwards: bool,
        span: Span,
    ) -> Result<Value, Error> {
        // 23.2.3.23/.24 validate callability before the empty/no-initial case.
        if !self.is_callable(&callback, span)? {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "TypedArray reducer is not callable",
            ));
        }
        let Value::Object(callback) = callback else {
            unreachable!("callable object");
        };
        for offset in 0..length {
            self.tick(span)?;
            let index = if backwards {
                length - 1 - offset
            } else {
                offset
            };
            // TypedArray reduction never performs HasProperty, including after
            // a callback has detached the buffer or shrunk the view out of bounds.
            let value = self.get_property(object, &JsString::from_index(index), span)?;
            accumulator = Some(match accumulator {
                None => value,
                Some(previous) => self.call(
                    Value::Object(callback.clone()),
                    Value::Undefined,
                    vec![
                        previous,
                        value,
                        Value::Number(index as f64),
                        Value::Object(object.clone()),
                    ],
                    span,
                )?,
            });
        }
        accumulator.ok_or_else(|| {
            Self::exception(
                ExceptionKind::TypeError,
                span,
                "TypedArray reduction has no initial value or element",
            )
        })
    }

    fn typed_array_read_string(
        &mut self,
        object: &ObjectHandle,
        length: u64,
        separator: &JsString,
        locale: bool,
        span: Span,
    ) -> Result<Value, Error> {
        // 23.2.3.18/.31: keep the entry range and observe each value anew.
        let mut result = Vec::new();
        for index in 0..length {
            self.tick(span)?;
            if index > 0 {
                self.append_budgeted_string(&mut result, separator, span)?;
            }
            let element = self.get_property(object, &JsString::from_index(index), span)?;
            if matches!(element, Value::Undefined) || (locale && matches!(element, Value::Null)) {
                continue;
            }
            let string = if locale {
                self.object_work(span, |_, budget| budget.value(&element))?;
                let method =
                    self.get_property_value(&element, &JsString::from("toLocaleString"), span)?;
                // Invoke uses the primitive Number/BigInt receiver and no
                // reserved locale/options arguments in this non-402 host.
                let value = self.call(method, element, Vec::new(), span)?;
                self.string(value, span)?
            } else {
                self.string(element, span)?
            };
            self.append_budgeted_string(&mut result, &string, span)?;
        }
        Ok(Value::String(JsString::from_code_units(result)))
    }
}
