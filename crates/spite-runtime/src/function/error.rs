//! Standard Error objects, native constructors, and methods (20.5).

use super::Builtin;
use crate::error::LanguageException;
use crate::object::DataDescriptor;
use crate::{Error, ExceptionKind, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};

mod aggregate;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ErrorConstructor {
    Error,
    EvalError,
    RangeError,
    ReferenceError,
    SyntaxError,
    TypeError,
    URIError,
    AggregateError,
    SuppressedError,
}

impl ErrorConstructor {
    const ALL: [Self; 9] = [
        Self::Error,
        Self::EvalError,
        Self::RangeError,
        Self::ReferenceError,
        Self::SyntaxError,
        Self::TypeError,
        Self::URIError,
        Self::AggregateError,
        Self::SuppressedError,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::EvalError => "EvalError",
            Self::RangeError => "RangeError",
            Self::ReferenceError => "ReferenceError",
            Self::SyntaxError => "SyntaxError",
            Self::TypeError => "TypeError",
            Self::URIError => "URIError",
            Self::AggregateError => "AggregateError",
            Self::SuppressedError => "SuppressedError",
        }
    }
}

#[derive(Debug)]
pub(crate) struct ErrorIntrinsic {
    pub kind: ErrorConstructor,
    pub constructor: ObjectHandle,
    pub prototype: ObjectHandle,
}

#[derive(Debug)]
pub(crate) struct ErrorIntrinsics {
    pub entries: Vec<ErrorIntrinsic>,
    to_string: ObjectHandle,
    is_error: ObjectHandle,
}

impl ErrorIntrinsics {
    pub(super) fn roots(&self) -> impl Iterator<Item = &ObjectHandle> {
        self.entries
            .iter()
            .flat_map(|entry| [&entry.constructor, &entry.prototype])
            .chain([&self.to_string, &self.is_error])
    }

    fn get(&self, kind: ErrorConstructor) -> &ErrorIntrinsic {
        &self.entries[kind as usize]
    }
}

impl Realm {
    /// Obtains a JavaScript exception value, resetting any opted-in work allowance.
    /// During an active host job, conversion instead shares the
    /// existing job allowance, just like host evaluation and property reads.
    ///
    /// Thrown values retain their identity. Each conversion of a host-described
    /// built-in exception creates a fresh Error instance with its intrinsic
    /// prototype and diagnostic message. Parse and host failures return `None`.
    /// The input diagnostic is preserved. Returned objects are unrooted; retain
    /// them with [`Self::root_value`] before explicit collection.
    pub fn exception_value(&mut self, error: &Error) -> Result<Option<Value>, Error> {
        if !error.is_language_exception() {
            return Ok(None);
        }
        self.initialize_realm()?;
        if !self.agent.job_active {
            self.agent.remaining_steps = self.agent.limits.max_steps;
        }
        match error {
            Error::Exception {
                kind,
                span,
                message,
            } => {
                self.object_work(*span, |_, budget| budget.charge(message.len()))?;
                self.materialize_exception(*kind, message.clone(), *span)
                    .map(Some)
            }
            Error::Thrown(value) => {
                if let Value::Object(handle) = value {
                    self.agent
                        .objects
                        .inspect(handle)
                        .map_err(Error::InvalidObject)?;
                }
                self.check_string(value, Span::new(0, 0))?;
                let work = match value {
                    Value::String(value) => value.len(),
                    Value::BigInt(value) => value.bit_length().div_ceil(32),
                    _ => 1,
                };
                self.object_work(Span::new(0, 0), |_, budget| budget.charge(work))?;
                Ok(Some(value.clone()))
            }
            _ => unreachable!("language exception checked above"),
        }
    }

    pub(crate) fn materialize_exception(
        &mut self,
        kind: ExceptionKind,
        message: String,
        span: Span,
    ) -> Result<Value, Error> {
        let constructor = match kind {
            ExceptionKind::SyntaxError => ErrorConstructor::SyntaxError,
            ExceptionKind::ReferenceError => ErrorConstructor::ReferenceError,
            ExceptionKind::TypeError => ErrorConstructor::TypeError,
            ExceptionKind::RangeError => ErrorConstructor::RangeError,
            ExceptionKind::URIError => ErrorConstructor::URIError,
        };
        // Error constructors and their fixed prototype properties are reached
        // through realm intrinsics, never mutable global bindings. No user
        // conversion hook runs for the already-generated diagnostic message.
        self.error_constructor(
            constructor,
            None,
            vec![Value::String(JsString::from(message.as_str()))].into_iter(),
            span,
        )
    }

    // Convert a language throw without resetting the active Script/job allowance.
    // Host failures retain their handler-bypassing completion.
    pub(crate) fn language_exception_value(&mut self, error: Error) -> Result<Value, Error> {
        self.materialize_language_exception(error.into_language_exception()?)
    }

    pub(crate) fn materialize_language_exception(
        &mut self,
        exception: LanguageException,
    ) -> Result<Value, Error> {
        match exception {
            LanguageException::Thrown(value) => Ok(value),
            LanguageException::Builtin {
                kind,
                span,
                message,
            } => self.materialize_exception(kind, message, span),
        }
    }

    pub(super) fn error_intrinsics(
        &mut self,
        object_prototype: &ObjectHandle,
        function_prototype: &ObjectHandle,
        span: Span,
    ) -> Result<ErrorIntrinsics, Error> {
        let mut entries: Vec<ErrorIntrinsic> = Vec::new();
        for kind in ErrorConstructor::ALL {
            let (parent_constructor, parent_prototype) = match entries.first() {
                None => (function_prototype, object_prototype),
                Some(error) => (&error.constructor, &error.prototype),
            };
            let constructor = self.new_builtin(parent_constructor, Builtin::Error(kind), span)?;
            // Error.prototype and NativeError prototypes are ordinary objects
            // without ErrorData (20.5.3, 20.5.6.3).
            let prototype =
                self.object_work(span, |objects, _| objects.create(Some(parent_prototype)))?;
            self.object_work(span, |objects, budget| {
                objects.define(
                    &constructor,
                    JsString::from("prototype"),
                    DataDescriptor {
                        value: Some(Value::Object(prototype.clone())),
                        writable: Some(false),
                        enumerable: Some(false),
                        configurable: Some(false),
                    },
                    budget,
                )
            })?;
            for (name, value) in [
                ("constructor", Value::Object(constructor.clone())),
                ("name", Value::String(JsString::from(kind.name()))),
                ("message", Value::String(JsString::from(""))),
            ] {
                self.define_builtin_property(&prototype, name, value, true, span)?;
            }
            entries.push(ErrorIntrinsic {
                kind,
                constructor,
                prototype,
            });
        }
        let to_string = self.new_builtin(function_prototype, Builtin::ErrorToString, span)?;
        let is_error = self.new_builtin(function_prototype, Builtin::ErrorIsError, span)?;
        self.define_builtin_property(
            &entries[0].prototype,
            "toString",
            Value::Object(to_string.clone()),
            true,
            span,
        )?;
        self.define_builtin_property(
            &entries[0].constructor,
            "isError",
            Value::Object(is_error.clone()),
            true,
            span,
        )?;
        Ok(ErrorIntrinsics {
            entries,
            to_string,
            is_error,
        })
    }

    // Promise.any creates this intrinsic error directly, without constructor,
    // prototype getter, message/cause or iterable conversion hooks.
    pub(super) fn create_intrinsic_aggregate_error(
        &mut self,
        span: Span,
    ) -> Result<ObjectHandle, Error> {
        let prototype = self
            .record
            .intrinsics
            .as_ref()
            .expect("initialized")
            .errors
            .get(ErrorConstructor::AggregateError)
            .prototype
            .clone();
        self.object_work(span, |objects, _| objects.create_error(&prototype))
    }

    pub(crate) fn create_intrinsic_suppressed_error(
        &mut self,
        error: Value,
        suppressed: Value,
        span: Span,
    ) -> Result<Value, Error> {
        let prototype = self
            .record
            .intrinsics
            .as_ref()
            .expect("initialized")
            .errors
            .get(ErrorConstructor::SuppressedError)
            .prototype
            .clone();
        let object = self.object_work(span, |objects, _| objects.create_error(&prototype))?;
        self.define_builtin_property(&object, "error", error, true, span)?;
        self.define_builtin_property(&object, "suppressed", suppressed, true, span)?;
        Ok(Value::Object(object))
    }

    pub(super) fn error_constructor(
        &mut self,
        kind: ErrorConstructor,
        new_target: Option<ObjectHandle>,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let errors = if kind == ErrorConstructor::AggregateError {
            Some(arguments.next().unwrap_or(Value::Undefined))
        } else {
            None
        };
        let suppressed = if kind == ErrorConstructor::SuppressedError {
            Some((
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
            ))
        } else {
            None
        };
        let intrinsic = self
            .record
            .intrinsics
            .as_ref()
            .expect("initialized")
            .errors
            .get(kind);
        let new_target = new_target.unwrap_or_else(|| intrinsic.constructor.clone());
        // 20.5.1.1 / 20.5.6.1.1 / 20.5.7.1.1 / 20.5.8.1.1: select the prototype
        // and allocate before converting message or installing additional fields.
        let prototype = self.get_property(&new_target, &JsString::from("prototype"), span)?;
        let prototype = match prototype {
            Value::Object(prototype) => prototype,
            _ => self.function_realm_intrinsic(&new_target, span, |intrinsics| {
                intrinsics.errors.get(kind).prototype.clone()
            })?,
        };
        let object = self.object_work(span, |objects, _| objects.create_error(&prototype))?;
        if let Some(message) = arguments.next().filter(|v| !matches!(v, Value::Undefined)) {
            let message = Value::String(self.string(message, span)?);
            self.check_string(&message, span)?;
            self.define_builtin_property(&object, "message", message, true, span)?;
        }
        if let Some((error, suppressed)) = suppressed {
            // SuppressedError retains both values without conversion and has no
            // options parameter. In particular, it must not inspect cause.
            self.define_builtin_property(&object, "error", error, true, span)?;
            self.define_builtin_property(&object, "suppressed", suppressed, true, span)?;
        } else if let Some(Value::Object(options)) = arguments.next() {
            let key = JsString::from("cause");
            if self.has_property(&options, &key, span)? {
                let cause = self.get_property(&options, &key, span)?;
                self.define_builtin_property(&object, "cause", cause, true, span)?;
            }
        }
        if let Some(errors) = errors {
            let array = self.aggregate_errors(errors, span)?;
            self.define_builtin_property(&object, "errors", array, true, span)?;
        }
        Ok(Value::Object(object))
    }

    pub(super) fn error_is_error(&mut self, value: Value, span: Span) -> Result<Value, Error> {
        let result = if let Value::Object(object) = value {
            self.object_work(span, |objects, _| Ok(objects.inspect(&object)?.is_error()))?
        } else {
            false
        };
        Ok(Value::Boolean(result))
    }

    pub(super) fn error_to_string(&mut self, this: Value, span: Span) -> Result<Value, Error> {
        let Value::Object(object) = this else {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "Error.toString requires an object",
            ));
        };
        let name = self.get_property(&object, &JsString::from("name"), span)?;
        let name = if matches!(name, Value::Undefined) {
            JsString::from("Error")
        } else {
            self.string(name, span)?
        };
        let message = self.get_property(&object, &JsString::from("message"), span)?;
        let message = if matches!(message, Value::Undefined) {
            JsString::from("")
        } else {
            self.string(message, span)?
        };
        let result = if name.is_empty() {
            message
        } else if message.is_empty() {
            name
        } else {
            let mut units = Vec::new();
            self.append_string(&mut units, &name, span)?;
            self.append_string(&mut units, &JsString::from(": "), span)?;
            self.append_string(&mut units, &message, span)?;
            self.object_work(span, |_, budget| budget.charge(units.len()))?;
            JsString::from_code_units(units)
        };
        Ok(Value::String(result))
    }
}
