//! Array construction, identification, and length conversion (23.1, 10.4.2.4).

mod access;
mod builtin;
pub(crate) use builtin::ArrayBuiltin;
mod callback;
mod concat;
mod copy;
mod factory;
mod find;
mod flatten;
mod from;
mod from_async;
mod front;
mod iteration;
mod literal;
mod mutation;
mod range;
mod reduce;
mod search;
mod slice;
mod sort;
mod species;
mod splice;
mod string;
mod symbols;

use super::Builtin;
use crate::object::{DataDescriptor, DescriptorKind, PropertyDescriptor};
use crate::value;
use crate::{Error, ExceptionKind, ObjectHandle, Realm, Value};
use spite_core::{JsString, Span};

#[derive(Debug)]
pub(crate) struct ArrayIntrinsics {
    pub constructor: ObjectHandle,
    pub prototype: ObjectHandle,
    pub values: ObjectHandle,
    pub to_string: ObjectHandle,
    is_array: ObjectHandle,
    of: ObjectHandle,
    from: ObjectHandle,
    from_async: ObjectHandle,
    unscopables: ObjectHandle,
    methods: Vec<ObjectHandle>,
}

impl ArrayIntrinsics {
    pub(super) fn roots(&self) -> impl Iterator<Item = &ObjectHandle> {
        [
            &self.constructor,
            &self.prototype,
            &self.is_array,
            &self.of,
            &self.from,
            &self.from_async,
            &self.values,
            &self.unscopables,
        ]
        .into_iter()
        .chain(self.methods.iter())
    }
}

impl Realm {
    /// CreateArrayFromList with own data elements (7.3.17).
    /// Consumes internal values without invoking a JavaScript iterator.
    pub(crate) fn create_array_from_list(
        &mut self,
        values: impl IntoIterator<Item = Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let array = self.create_intrinsic_array(0, span)?;
        for (index, value) in values.into_iter().enumerate() {
            self.define_property_or_throw(
                &array,
                JsString::from_index(index as u64),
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
        Ok(Value::Object(array))
    }

    // ArrayCreate with its default intrinsic prototype (10.4.2.2).
    pub(super) fn create_intrinsic_array(
        &mut self,
        length: u64,
        span: Span,
    ) -> Result<ObjectHandle, Error> {
        let length = u32::try_from(length).map_err(|_| {
            Self::exception(ExceptionKind::RangeError, span, "invalid Array length")
        })?;
        let prototype = self
            .record
            .intrinsics
            .as_ref()
            .expect("initialized")
            .array
            .prototype
            .clone();
        self.object_work(span, |objects, budget| {
            objects.create_array(Some(&prototype), length, budget)
        })
    }

    // Shared by copyWithin, shift, and unshift. Only own target properties are
    // deleted for source holes; inherited source values are read and copied.
    fn copy_array_element(
        &mut self,
        object: &ObjectHandle,
        from: u64,
        to: u64,
        span: Span,
    ) -> Result<(), Error> {
        let from_key = JsString::from_index(from);
        let to_key = JsString::from_index(to);
        if self.has_property(object, &from_key, span)? {
            let value = self.get_property(object, &from_key, span)?;
            self.set_property_or_throw(object, to_key, value, span)
        } else {
            self.delete_property_or_throw(object, &to_key, span)
        }
    }

    pub(super) fn array_intrinsics(
        &mut self,
        object_prototype: &ObjectHandle,
        function_prototype: &ObjectHandle,
        span: Span,
    ) -> Result<ArrayIntrinsics, Error> {
        let constructor = self.new_builtin(
            function_prototype,
            Builtin::Array(ArrayBuiltin::Constructor),
            span,
        )?;
        // 23.1.3: Array.prototype is itself an Array exotic object.
        let prototype = self.object_work(span, |objects, budget| {
            objects.create_array(Some(object_prototype), 0, budget)
        })?;
        let is_array = self.new_builtin(
            function_prototype,
            Builtin::Array(ArrayBuiltin::IsArray),
            span,
        )?;
        let of = self.new_builtin(function_prototype, Builtin::Array(ArrayBuiltin::Of), span)?;
        let from =
            self.new_builtin(function_prototype, Builtin::Array(ArrayBuiltin::From), span)?;
        let from_async = self.new_builtin(
            function_prototype,
            Builtin::Array(ArrayBuiltin::FromAsync),
            span,
        )?;
        let values = self.new_builtin(
            function_prototype,
            Builtin::Array(ArrayBuiltin::Values),
            span,
        )?;
        self.define_builtin_property(
            &prototype,
            "values",
            Value::Object(values.clone()),
            true,
            span,
        )?;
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
        self.define_builtin_property(
            &prototype,
            "constructor",
            Value::Object(constructor.clone()),
            true,
            span,
        )?;
        self.define_builtin_property(
            &constructor,
            "isArray",
            Value::Object(is_array.clone()),
            true,
            span,
        )?;
        self.define_builtin_property(&constructor, "of", Value::Object(of.clone()), true, span)?;
        self.define_builtin_property(
            &constructor,
            "from",
            Value::Object(from.clone()),
            true,
            span,
        )?;
        self.define_builtin_property(
            &constructor,
            "fromAsync",
            Value::Object(from_async.clone()),
            true,
            span,
        )?;
        let mut methods = Vec::new();
        let mut to_string = None;
        for builtin in [
            ArrayBuiltin::Join,
            ArrayBuiltin::ToString,
            ArrayBuiltin::ToLocaleString,
            ArrayBuiltin::At,
            ArrayBuiltin::Push,
            ArrayBuiltin::Pop,
            ArrayBuiltin::Shift,
            ArrayBuiltin::Unshift,
            ArrayBuiltin::Reverse,
            ArrayBuiltin::Sort,
            ArrayBuiltin::ToSorted,
            ArrayBuiltin::ToReversed,
            ArrayBuiltin::ToSpliced,
            ArrayBuiltin::With,
            ArrayBuiltin::Fill,
            ArrayBuiltin::CopyWithin,
            ArrayBuiltin::ForEach,
            ArrayBuiltin::Every,
            ArrayBuiltin::Some,
            ArrayBuiltin::Map,
            ArrayBuiltin::Filter,
            ArrayBuiltin::Slice,
            ArrayBuiltin::Concat,
            ArrayBuiltin::Splice,
            ArrayBuiltin::Flat,
            ArrayBuiltin::FlatMap,
            ArrayBuiltin::Find,
            ArrayBuiltin::FindIndex,
            ArrayBuiltin::FindLast,
            ArrayBuiltin::FindLastIndex,
            ArrayBuiltin::Includes,
            ArrayBuiltin::IndexOf,
            ArrayBuiltin::LastIndexOf,
            ArrayBuiltin::Reduce,
            ArrayBuiltin::ReduceRight,
            ArrayBuiltin::Keys,
            ArrayBuiltin::Entries,
        ] {
            let method = self.new_builtin(function_prototype, Builtin::Array(builtin), span)?;
            if matches!(builtin, ArrayBuiltin::ToString) {
                to_string = Some(method.clone());
            }
            self.define_builtin_property(
                &prototype,
                builtin.name(),
                Value::Object(method.clone()),
                true,
                span,
            )?;
            methods.push(method);
        }
        let (species, unscopables) = self.array_symbol_properties(
            &constructor,
            &prototype,
            &values,
            function_prototype,
            span,
        )?;
        methods.push(species);
        let to_string = to_string.expect("Array intrinsics include toString");
        Ok(ArrayIntrinsics {
            constructor,
            prototype,
            values,
            to_string,
            is_array,
            of,
            from,
            from_async,
            unscopables,
            methods,
        })
    }

    pub(super) fn array_constructor(
        &mut self,
        new_target: Option<ObjectHandle>,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        // 23.1.1.1: GetPrototypeFromConstructor precedes length validation.
        let target = new_target.unwrap_or_else(|| {
            self.record
                .intrinsics
                .as_ref()
                .expect("initialized")
                .array
                .constructor
                .clone()
        });
        let prototype = self.get_property(&target, &JsString::from("prototype"), span)?;
        let prototype = match prototype {
            Value::Object(prototype) => prototype,
            _ => self.function_realm_intrinsic(&target, span, |intrinsics| {
                intrinsics.array.prototype.clone()
            })?,
        };
        let count = arguments.len();
        let length = u32::try_from(if count == 1 { 0 } else { count }).map_err(|_| {
            Self::exception(ExceptionKind::RangeError, span, "invalid Array length")
        })?;
        let array = self.object_work(span, |objects, budget| {
            objects.create_array(Some(&prototype), length, budget)
        })?;
        if count == 1 {
            let value = arguments.next().expect("one argument");
            let length = if let Value::Number(number) = value {
                let length = value::to_uint32(number);
                if f64::from(length) != number {
                    return Err(Self::exception(
                        ExceptionKind::RangeError,
                        span,
                        "invalid Array length",
                    ));
                }
                length
            } else {
                self.create_array_element(&array, 0, value, span)?;
                1
            };
            // A fresh Array has its own writable length; this normalized Number
            // cannot invoke user code. Inherited setters are never consulted.
            self.object_work(span, |objects, budget| {
                objects.define(
                    &array,
                    JsString::from("length"),
                    DataDescriptor {
                        value: Some(Value::Number(f64::from(length))),
                        ..Default::default()
                    },
                    budget,
                )
            })?;
        } else {
            for (index, value) in arguments.enumerate() {
                self.create_array_element(&array, index as u64, value, span)?;
            }
        }
        Ok(Value::Object(array))
    }

    pub(super) fn create_array_element(
        &mut self,
        array: &ObjectHandle,
        index: u64,
        value: Value,
        span: Span,
    ) -> Result<(), Error> {
        // ArrayAccumulation uses ToString(F(nextIndex)). Other callers keep
        // indices within the safe-integer range; very large spread indices
        // still require Number rounding before converting the property name.
        let key = if index <= 9_007_199_254_740_991 {
            JsString::from_index(index)
        } else {
            self.string(Value::Number(index as f64), span)?
        };
        self.define_property_or_throw(
            array,
            key,
            DataDescriptor {
                value: Some(value),
                writable: Some(true),
                enumerable: Some(true),
                configurable: Some(true),
            }
            .into(),
            span,
        )
    }

    pub(super) fn array_is_array(
        &mut self,
        value: Option<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        // 7.2.2 / 23.1.2.3: identity does not depend on a public prototype.
        let result = self.is_array(&value.unwrap_or(Value::Undefined), span)?;
        Ok(Value::Boolean(result))
    }

    pub(crate) fn convert_array_length(
        &mut self,
        object: &ObjectHandle,
        key: &spite_core::PropertyKey,
        descriptor: &mut PropertyDescriptor,
        span: Span,
    ) -> Result<(), Error> {
        if !key
            .as_string()
            .is_some_and(|key| key.code_units() == [0x6c, 0x65, 0x6e, 0x67, 0x74, 0x68])
        {
            return Ok(());
        }
        let DescriptorKind::Data {
            value: Some(value), ..
        } = &mut descriptor.kind
        else {
            return Ok(());
        };
        if !self.object_work(span, |objects, _| Ok(objects.inspect(object)?.is_array()))? {
            return Ok(());
        }
        self.object_work(span, |_, budget| budget.value(value))?;
        // Both conversions use the original value. They can call user code
        // twice and mutate the array; storage reads its current length only
        // after both complete. ToUint32 may produce a different first Number.
        let new_length = value::to_uint32(self.number(value.clone(), span)?);
        let number_length = self.number(std::mem::replace(value, Value::Undefined), span)?;
        if f64::from(new_length) != number_length {
            return Err(Self::exception(
                ExceptionKind::RangeError,
                span,
                "invalid Array length",
            ));
        }
        *value = Value::Number(f64::from(new_length));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
