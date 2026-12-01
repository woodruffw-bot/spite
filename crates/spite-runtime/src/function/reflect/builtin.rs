//! Reflect built-in metadata and call dispatch (28.1).

use crate::function::CallOutcome;
use crate::{Error, ExceptionKind, Realm, Value};
use spite_core::Span;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ReflectBuiltin {
    Apply,
    Construct,
    DefineProperty,
    DeleteProperty,
    Get,
    GetOwnPropertyDescriptor,
    Has,
    GetPrototypeOf,
    SetPrototypeOf,
    IsExtensible,
    OwnKeys,
    Set,
    PreventExtensions,
}

impl ReflectBuiltin {
    fn metadata(self) -> (&'static str, f64) {
        match self {
            Self::Apply => ("apply", 3.0),
            Self::Construct => ("construct", 2.0),
            Self::DefineProperty => ("defineProperty", 3.0),
            Self::DeleteProperty => ("deleteProperty", 2.0),
            Self::Get => ("get", 2.0),
            Self::GetOwnPropertyDescriptor => ("getOwnPropertyDescriptor", 2.0),
            Self::Has => ("has", 2.0),
            Self::GetPrototypeOf => ("getPrototypeOf", 1.0),
            Self::SetPrototypeOf => ("setPrototypeOf", 2.0),
            Self::IsExtensible => ("isExtensible", 1.0),
            Self::OwnKeys => ("ownKeys", 1.0),
            Self::Set => ("set", 3.0),
            Self::PreventExtensions => ("preventExtensions", 1.0),
        }
    }

    pub(in crate::function) fn name(self) -> &'static str {
        self.metadata().0
    }

    pub(in crate::function) fn length(self) -> f64 {
        self.metadata().1
    }
}

impl Realm {
    pub(in crate::function) fn reflect_apply(
        &mut self,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<CallOutcome, Error> {
        // 28.1.1: check the target before CreateListFromArrayLike.
        // Transfer to Call as a tail call, as for Function.apply.
        let target = arguments.next().unwrap_or(Value::Undefined);
        if !self.is_callable(&target, span)? {
            return Err(Self::exception(
                ExceptionKind::TypeError,
                span,
                "Reflect.apply requires a callable target",
            ));
        }
        let receiver = arguments.next().unwrap_or(Value::Undefined);
        let list = arguments.next().unwrap_or(Value::Undefined);
        let values = self.argument_list_from_array_like(list, span)?;
        Ok(self.forward_call(target, receiver, values, span))
    }

    #[inline(never)]
    pub(in crate::function) fn call_reflect_builtin(
        &mut self,
        builtin: ReflectBuiltin,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        match builtin {
            ReflectBuiltin::Apply => unreachable!("Reflect.apply transfers to Call"),
            ReflectBuiltin::Construct => self.reflect_construct(
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next(),
                span,
            ),
            ReflectBuiltin::GetPrototypeOf => {
                // [[GetPrototypeOf]] is shared with Object after object validation.
                let target =
                    Self::reflect_object(arguments.next().unwrap_or(Value::Undefined), span)?;
                self.object_get_prototype_of(Value::Object(target), span)
            }
            ReflectBuiltin::DefineProperty => self.reflect_define_property(
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ReflectBuiltin::GetOwnPropertyDescriptor => {
                let target =
                    Self::reflect_object(arguments.next().unwrap_or(Value::Undefined), span)?;
                self.object_own_property(
                    Value::Object(target),
                    arguments.next().unwrap_or(Value::Undefined),
                    false,
                    span,
                )
            }
            ReflectBuiltin::OwnKeys => {
                self.reflect_own_keys(arguments.next().unwrap_or(Value::Undefined), span)
            }
            ReflectBuiltin::DeleteProperty | ReflectBuiltin::Get | ReflectBuiltin::Has => self
                .reflect_property(
                    builtin,
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next(),
                    span,
                ),
            ReflectBuiltin::SetPrototypeOf => self.reflect_set_prototype_of(
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ReflectBuiltin::IsExtensible => {
                let target =
                    Self::reflect_object(arguments.next().unwrap_or(Value::Undefined), span)?;
                self.object_extensibility(Value::Object(target), false, span)
            }
            ReflectBuiltin::Set => self.reflect_set(
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next(),
                span,
            ),
            ReflectBuiltin::PreventExtensions => {
                let target =
                    Self::reflect_object(arguments.next().unwrap_or(Value::Undefined), span)?;
                self.prevent_extensions(&target, span).map(Value::Boolean)
            }
        }
    }
}
