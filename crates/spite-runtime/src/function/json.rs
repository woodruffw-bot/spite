//! JSON object, ParseJSON, and iterative reviver traversal (25.5.1).

use super::Builtin;
use crate::object::DataDescriptor;
use crate::{Error, ExceptionKind, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span, WellKnownSymbol};
use spite_parser::json::{self, JsonDocument, JsonKind};

mod raw;
mod reviver;
mod stringify;

#[derive(Debug)]
pub(crate) struct JsonIntrinsics {
    pub object: ObjectHandle,
    parse: ObjectHandle,
    raw: ObjectHandle,
    is_raw: ObjectHandle,
    stringify: ObjectHandle,
}

impl JsonIntrinsics {
    pub(super) fn roots(&self) -> impl Iterator<Item = &ObjectHandle> {
        [
            &self.object,
            &self.parse,
            &self.raw,
            &self.is_raw,
            &self.stringify,
        ]
        .into_iter()
    }
}

impl Realm {
    pub(super) fn json_intrinsics(
        &mut self,
        object_prototype: &ObjectHandle,
        function_prototype: &ObjectHandle,
        span: Span,
    ) -> Result<JsonIntrinsics, Error> {
        let object = self.object_work(span, |objects, _| objects.create(Some(object_prototype)))?;
        let parse = self.new_builtin(function_prototype, Builtin::JsonParse, span)?;
        self.define_builtin_property(&object, "parse", Value::Object(parse.clone()), true, span)?;
        let raw = self.new_builtin(function_prototype, Builtin::JsonRaw, span)?;
        let is_raw = self.new_builtin(function_prototype, Builtin::JsonIsRaw, span)?;
        self.define_builtin_property(&object, "rawJSON", Value::Object(raw.clone()), true, span)?;
        self.define_builtin_property(
            &object,
            "isRawJSON",
            Value::Object(is_raw.clone()),
            true,
            span,
        )?;
        let stringify = self.new_builtin(function_prototype, Builtin::JsonStringify, span)?;
        self.define_builtin_property(
            &object,
            "stringify",
            Value::Object(stringify.clone()),
            true,
            span,
        )?;
        self.object_work(span, |objects, budget| {
            objects.define(
                &object,
                WellKnownSymbol::ToStringTag.symbol(),
                DataDescriptor {
                    value: Some(Value::String(JsString::from("JSON"))),
                    writable: Some(false),
                    enumerable: Some(false),
                    configurable: Some(true),
                },
                budget,
            )
        })?;
        Ok(JsonIntrinsics {
            object,
            parse,
            raw,
            is_raw,
            stringify,
        })
    }

    pub(super) fn json_parse(
        &mut self,
        text: Value,
        reviver: Value,
        span: Span,
    ) -> Result<Value, Error> {
        let text = self.string(text, span)?;
        self.json_parse_text(&text, reviver, span)
    }

    pub(crate) fn json_parse_text(
        &mut self,
        text: &JsString,
        reviver: Value,
        span: Span,
    ) -> Result<Value, Error> {
        let document = self.json_document(text, span)?;
        let mut values: Vec<Value> = Vec::new();
        for node in &document.nodes {
            self.tick(span)?;
            let value = match &node.kind {
                JsonKind::Null => Value::Null,
                JsonKind::Boolean(value) => Value::Boolean(*value),
                JsonKind::Number(value) => Value::Number(*value),
                JsonKind::String(value) => {
                    self.check_json_string(value, span)?;
                    Value::String(value.clone())
                }
                JsonKind::Array(elements) => {
                    let array = self.create_intrinsic_array(0, span)?;
                    for (index, child) in elements.iter().enumerate() {
                        self.tick(span)?;
                        let value = values[*child].clone();
                        self.create_array_element(&array, index as u64, value, span)?;
                    }
                    Value::Object(array)
                }
                JsonKind::Object(entries) => {
                    let prototype = self.ensure_object_intrinsics(span)?;
                    let object =
                        self.object_work(span, |objects, _| objects.create(Some(&prototype)))?;
                    for (key, child) in entries {
                        self.tick(span)?;
                        self.check_json_string(key, span)?;
                        let value = values[*child].clone();
                        // Create own data properties, including __proto__, without
                        // inherited setters. Later duplicates replace earlier values.
                        self.define_property_or_throw(
                            &object,
                            key.clone(),
                            DataDescriptor {
                                value: Some(value),
                                writable: Some(true),
                                enumerable: Some(true),
                                configurable: Some(true),
                            }
                            .into(),
                            span,
                        )?;
                    }
                    Value::Object(object)
                }
            };
            values.try_reserve(1).map_err(|_| Error::Limit {
                span,
                message: "JSON value tree exceeds platform capacity".into(),
            })?;
            values.push(value);
        }
        let value = values[document.root].clone();
        if !self.is_callable(&reviver, span)? {
            return Ok(value);
        }
        self.json_revive(text, &document, &values, reviver, span)
    }

    fn json_document(&mut self, text: &JsString, span: Span) -> Result<JsonDocument, Error> {
        let mut abort = None;
        let result = json::parse_json_with_work(text, |work| {
            match self.object_work(span, |_, budget| budget.charge(work)) {
                Ok(()) => true,
                Err(error) => {
                    abort = Some(error);
                    false
                }
            }
        });
        if let Some(error) = abort {
            return Err(error);
        }
        result.map_err(|error| {
            if error.limit {
                Error::Limit {
                    span,
                    message: error.to_string(),
                }
            } else {
                Self::exception(ExceptionKind::SyntaxError, span, error.to_string())
            }
        })
    }

    fn check_json_string(&self, string: &JsString, span: Span) -> Result<(), Error> {
        if self
            .agent
            .limits
            .max_string_units
            .is_some_and(|limit| string.len() > limit)
        {
            return Err(Error::Limit {
                span,
                message: "JSON string or property name exceeds host string limit".into(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_primitive_reviver_sources_retain_input_storage_and_limits() {
        let mut realm = Realm::default();
        let reviver = realm
            .eval("(function(key,value,context){return context.source})")
            .unwrap();
        let span = Span::new(0, 0);
        for text in ["0", "-0", "1e400", "true", "false", "null", r#""\uD800""#] {
            let source = JsString::from(text);
            let Value::String(result) = realm
                .json_parse_text(&source, reviver.clone(), span)
                .unwrap()
            else {
                panic!("reviver source");
            };
            assert_eq!(result, source);
            assert_eq!(result.code_units().as_ptr(), source.code_units().as_ptr());
            let padded = JsString::from(format!(" {text} ").as_str());
            assert_eq!(
                realm.json_parse_text(&padded, reviver.clone(), span),
                Ok(Value::String(source))
            );
        }
        let source = JsString::from([0x22, 0xd800, 0x22]);
        let Value::String(result) = realm
            .json_parse_text(&source, reviver.clone(), span)
            .unwrap()
        else {
            panic!("lossless reviver source");
        };
        assert_eq!(result, source);
        assert_eq!(result.code_units().as_ptr(), source.code_units().as_ptr());
        realm.agent.limits.max_string_units = Some(0);
        assert!(matches!(
            realm.json_parse_text(&JsString::from("0"), reviver, span),
            Err(Error::Limit { .. })
        ));
    }

    #[test]
    fn final_decoded_strings_and_keys_respect_opted_in_string_quotas() {
        let mut realm = Realm::new(crate::Limits {
            max_string_units: Some(1),
            ..crate::Limits::default()
        });
        assert_eq!(
            realm.json_parse(
                Value::String(JsString::from(r#""\u0061""#)),
                Value::Undefined,
                Span::new(0, 0)
            ),
            Ok(Value::String(JsString::from("a")))
        );
        for source in [r#""ab""#, r#"{"ab":1}"#] {
            assert!(matches!(
                realm.json_parse(
                    Value::String(JsString::from(source)),
                    Value::Undefined,
                    Span::new(0, 0)
                ),
                Err(Error::Limit { .. })
            ));
        }
    }
}
