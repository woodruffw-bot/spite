//! Identifier resolution and Reference GetValue/PutValue.

use crate::environment::{BindingState, EnvironmentHandle};
use crate::reference::Reference;
use crate::{Error, ExceptionKind, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};
use spite_parser::ast::{Expr, ExprKind, PropertyName};

impl Realm {
    pub(crate) fn resolve<'a>(
        &mut self,
        name: &'a str,
        span: Span,
    ) -> Result<Reference<'a>, Error> {
        self.resolve_identifier(
            name,
            span,
            |handle, _| Ok(Reference::Lexical(handle, name.into())),
            |_, reference| Ok(reference),
        )
    }

    pub(crate) fn read_identifier(&mut self, name: &str, span: Span) -> Result<Value, Error> {
        self.resolve_identifier(
            name,
            span,
            |_, binding| lexical_value(binding, name, span),
            |realm, mut reference| realm.get(&mut reference, span),
        )
    }

    fn resolve_identifier<'a, T>(
        &mut self,
        name: &'a str,
        span: Span,
        lexical: impl FnOnce(EnvironmentHandle, &BindingState) -> Result<T, Error>,
        non_lexical: impl FnOnce(&mut Self, Reference<'a>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut next = self.execution.scopes.last().cloned();
        while let Some(handle) = next {
            self.tick(span)?;
            let scope = self
                .agent
                .objects
                .environment(&handle)
                .expect("active environment");
            if let Some(binding) = scope.bindings.get(name) {
                return lexical(handle, binding);
            }
            if let Some(binding) = scope.imports.get(name) {
                let reference = Reference::Import(binding.clone());
                return non_lexical(self, reference);
            }

            // Release the heap borrow before observable unscopables getters.
            let object = scope.binding_object.clone();
            next = scope.outer.clone();
            if let Some(object) = object
                && self.with_has_binding(&object, name, span)?
            {
                return non_lexical(
                    self,
                    Reference::ObjectBinding {
                        object,
                        name: name.into(),
                    },
                );
            }
        }
        if self.record.unsupported_host_globals.contains(name)
            && self.global_own(name, span)?.is_none()
        {
            return non_lexical(self, Reference::UnsupportedGlobal(name.into()));
        }
        let object = self.global_object();
        let key = JsString::from(name);
        let reference = if self.has_property(&object, &key, span)? {
            Reference::Global {
                name: name.into(),
                key,
            }
        } else {
            Reference::Unresolvable(name.into())
        };
        non_lexical(self, reference)
    }

    pub(crate) fn reference<'a>(&mut self, target: &'a Expr) -> Result<Reference<'a>, Error> {
        match &target.kind {
            ExprKind::Identifier(name) => self.resolve(name, target.span),
            ExprKind::OptionalChain { base, steps } => self.optional_chain_reference(base, steps),
            ExprKind::Parenthesized(inner) => self.reference(inner),
            #[cfg(feature = "annex_b")]
            ExprKind::Call { .. } => {
                self.expression(target)?;
                Err(Self::legacy_call_target_error(target.span))
            }
            ExprKind::SuperProperty(name) => self.super_property_reference(name, target.span),
            ExprKind::Member(base, name) => {
                let base = self.expression(base)?;
                let key = match name {
                    PropertyName::Private(name) => {
                        let name = self.resolve_private_name(&name.name, name.span)?;
                        return Ok(Reference::Private { base, name });
                    }
                    PropertyName::Literal(literal) => self.literal_value(literal, target.span)?,
                    PropertyName::Computed(expression) => self.expression(expression)?,
                };
                Ok(Reference::Property { base, key })
            }
            _ => unreachable!("parser validated reference target"),
        }
    }

    #[cfg(feature = "annex_b")]
    pub(crate) fn legacy_call_target_error(span: Span) -> Error {
        Self::exception(
            ExceptionKind::ReferenceError,
            span,
            "function call is not a reference",
        )
    }

    pub(crate) fn get(
        &mut self,
        reference: &mut Reference<'_>,
        span: Span,
    ) -> Result<Value, Error> {
        match reference {
            Reference::Import(binding) => self.read_module_binding(binding, span),
            Reference::Value(value) => {
                self.object_work(span, |_, budget| budget.value(value))?;
                Ok(value.clone())
            }
            Reference::Property { base, key } => {
                Self::require_object_coercible(base, span)?;
                let key = self.reference_key(key, span)?;
                self.get_property_value(base, &key, span)
            }
            Reference::Private { base, name } => self.private_get(base, name, span),
            Reference::SuperProperty {
                base,
                key,
                this_value,
            } => {
                Self::require_object_coercible(base, span)?;
                let key = self.reference_key(key, span)?;
                let Value::Object(base) = base else {
                    unreachable!("a non-null super base is an object")
                };
                self.get_property_with_receiver(base, &key, this_value.clone(), span)
            }
            Reference::ObjectBinding { object, name } => {
                let key = JsString::from(name.as_ref());
                self.get_object_binding(object, name, &key, span)
            }
            Reference::Lexical(handle, name) => {
                let environment = self
                    .agent
                    .objects
                    .environment(handle)
                    .expect("resolved environment");
                lexical_value(&environment.bindings[name.as_ref()], name, span)
            }
            Reference::Global { name, key } => self.get_global(name, key, span),
            Reference::Unresolvable(name) => Err(Self::exception(
                ExceptionKind::ReferenceError,
                span,
                format!("{name} is not defined"),
            )),
            Reference::UnsupportedGlobal(name) => Err(Self::unsupported(
                span,
                format!("{name} is not implemented"),
            )),
        }
    }
    pub(crate) fn put(
        &mut self,
        reference: Reference<'_>,
        value: Value,
        span: Span,
    ) -> Result<(), Error> {
        match reference {
            Reference::Import(_) => {
                return Err(Self::exception(
                    ExceptionKind::TypeError,
                    span,
                    "cannot assign to an imported binding",
                ));
            }

            Reference::Value(_) => unreachable!("parser rejects optional-chain assignment targets"),
            Reference::Private { base, name } => self.private_set(&base, &name, value, span)?,
            Reference::Property { base, mut key } => {
                Self::require_object_coercible(&base, span)?;
                let key = self.reference_key(&mut key, span)?;
                let written = self.set_property_value(&base, key, value, span)?;
                if !written && self.execution.code.strict {
                    return Err(Self::exception(
                        ExceptionKind::TypeError,
                        span,
                        "property is not writable",
                    ));
                }
            }
            Reference::ObjectBinding { object, name } => {
                let key = JsString::from(name.as_ref());
                self.set_object_binding(&object, &name, key, value, span)?;
            }
            Reference::SuperProperty {
                base,
                mut key,
                this_value,
            } => {
                Self::require_object_coercible(&base, span)?;
                let key = self.reference_key(&mut key, span)?;
                let Value::Object(base) = base else {
                    unreachable!("a non-null super base is an object")
                };
                let written =
                    self.set_property_with_receiver(&base, key, value, this_value, span)?;
                if !written && self.execution.code.strict {
                    return Err(Self::exception(
                        ExceptionKind::TypeError,
                        span,
                        "super property is not writable",
                    ));
                }
            }
            Reference::Lexical(handle, name) => {
                let bindings = &mut self
                    .agent
                    .objects
                    .environment_mut(&handle)
                    .expect("resolved environment")
                    .bindings;
                let Some(binding) = bindings.get_mut(name.as_ref()) else {
                    // SetMutableBinding (9.1.1.1.5): an eval-created binding
                    // can be deleted after resolving the assignment's LHS.
                    if self.execution.code.strict {
                        return Err(Self::exception(
                            ExceptionKind::ReferenceError,
                            span,
                            format!("{name} is not defined"),
                        ));
                    }
                    bindings.insert(
                        name.into_owned(),
                        BindingState {
                            value: Some(value),
                            mutable: true,
                            deletable: true,
                            strict: false,
                        },
                    );
                    return Ok(());
                };
                if binding.value.is_none() {
                    return Err(Self::exception(
                        ExceptionKind::ReferenceError,
                        span,
                        format!("{name} is uninitialized"),
                    ));
                }
                if !binding.mutable {
                    if !binding.strict && !self.execution.code.strict {
                        return Ok(());
                    }
                    return Err(Self::exception(
                        ExceptionKind::TypeError,
                        span,
                        format!("{name} is immutable"),
                    ));
                }
                binding.value = Some(value);
            }
            Reference::Unresolvable(name) if self.execution.code.strict => {
                return Err(Self::exception(
                    ExceptionKind::ReferenceError,
                    span,
                    format!("{name} is not defined"),
                ));
            }
            Reference::Global { name, key } => self.put_global(&name, key, value, span)?,
            Reference::Unresolvable(name) => {
                let global = Value::Object(self.global_object());
                self.set_property_value(&global, JsString::from(name.as_ref()), value, span)?;
            }
            Reference::UnsupportedGlobal(name) => {
                return Err(Self::unsupported(
                    span,
                    format!("{name} is not implemented"),
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn get_object_binding(
        &mut self,
        object: &ObjectHandle,
        name: &str,
        key: &JsString,
        span: Span,
    ) -> Result<Value, Error> {
        // 9.1.1.2.6 rechecks HasProperty after resolving the reference.
        if !self.has_property(object, key, span)? {
            if self.execution.code.strict {
                return Err(Self::exception(
                    ExceptionKind::ReferenceError,
                    span,
                    format!("{name} is not defined"),
                ));
            }
            return Ok(Value::Undefined);
        }
        self.get_property(object, key, span)
    }

    pub(crate) fn set_object_binding(
        &mut self,
        object: &ObjectHandle,
        name: &str,
        key: JsString,
        value: Value,
        span: Span,
    ) -> Result<(), Error> {
        // 9.1.1.2.5 checks the live binding before Set even for sloppy writes.
        let exists = self.has_property(object, &key, span)?;
        if !exists && self.execution.code.strict {
            return Err(Self::exception(
                ExceptionKind::ReferenceError,
                span,
                format!("{name} is not defined"),
            ));
        }
        let written = self.set_property_value(&Value::Object(object.clone()), key, value, span)?;
        if !written && self.execution.code.strict {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "property is not writable",
            ));
        }
        Ok(())
    }
}

fn lexical_value(binding: &BindingState, name: &str, span: Span) -> Result<Value, Error> {
    binding.value.clone().ok_or_else(|| {
        Realm::exception(
            ExceptionKind::ReferenceError,
            span,
            format!("{name} is uninitialized"),
        )
    })
}
