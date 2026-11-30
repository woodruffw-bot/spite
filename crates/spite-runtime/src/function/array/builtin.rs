//! Array built-in metadata and call dispatch (23.1).

use crate::{Error, Realm, Value};
use spite_core::Span;

#[derive(Clone, Copy, Debug)]
pub(crate) enum ArrayBuiltin {
    Constructor,
    IsArray,
    Of,
    From,
    FromAsync,
    Species,
    Keys,
    Values,
    Entries,
    IteratorNext,
    Join,
    At,
    Push,
    Pop,
    Shift,
    Unshift,
    Reverse,
    Sort,
    ToSorted,
    ToReversed,
    ToSpliced,
    With,
    Fill,
    CopyWithin,
    ForEach,
    Every,
    Some,
    Map,
    Filter,
    Slice,
    Concat,
    Splice,
    Flat,
    FlatMap,
    Find,
    FindIndex,
    FindLast,
    FindLastIndex,
    Includes,
    IndexOf,
    LastIndexOf,
    Reduce,
    ReduceRight,
    ToString,
    ToLocaleString,
}

impl ArrayBuiltin {
    fn metadata(self) -> (&'static str, f64) {
        match self {
            Self::Constructor => ("Array", 1.0),
            Self::IsArray => ("isArray", 1.0),
            Self::Of => ("of", 0.0),
            Self::From => ("from", 1.0),
            Self::FromAsync => ("fromAsync", 1.0),
            Self::Species => ("get [Symbol.species]", 0.0),
            Self::Keys => ("keys", 0.0),
            Self::Values => ("values", 0.0),
            Self::Entries => ("entries", 0.0),
            Self::IteratorNext => ("next", 0.0),
            Self::Join => ("join", 1.0),
            Self::At => ("at", 1.0),
            Self::Push => ("push", 1.0),
            Self::Pop => ("pop", 0.0),
            Self::Shift => ("shift", 0.0),
            Self::Unshift => ("unshift", 1.0),
            Self::Reverse => ("reverse", 0.0),
            Self::Sort => ("sort", 1.0),
            Self::ToSorted => ("toSorted", 1.0),
            Self::ToReversed => ("toReversed", 0.0),
            Self::ToSpliced => ("toSpliced", 2.0),
            Self::With => ("with", 2.0),
            Self::Fill => ("fill", 1.0),
            Self::CopyWithin => ("copyWithin", 2.0),
            Self::ForEach => ("forEach", 1.0),
            Self::Every => ("every", 1.0),
            Self::Some => ("some", 1.0),
            Self::Map => ("map", 1.0),
            Self::Filter => ("filter", 1.0),
            Self::Slice => ("slice", 2.0),
            Self::Concat => ("concat", 1.0),
            Self::Splice => ("splice", 2.0),
            Self::Flat => ("flat", 0.0),
            Self::FlatMap => ("flatMap", 1.0),
            Self::Find => ("find", 1.0),
            Self::FindIndex => ("findIndex", 1.0),
            Self::FindLast => ("findLast", 1.0),
            Self::FindLastIndex => ("findLastIndex", 1.0),
            Self::Includes => ("includes", 1.0),
            Self::IndexOf => ("indexOf", 1.0),
            Self::LastIndexOf => ("lastIndexOf", 1.0),
            Self::Reduce => ("reduce", 1.0),
            Self::ReduceRight => ("reduceRight", 1.0),
            Self::ToString => ("toString", 0.0),
            Self::ToLocaleString => ("toLocaleString", 0.0),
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
    pub(in crate::function) fn call_array_builtin(
        &mut self,
        builtin: ArrayBuiltin,
        this: Value,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        match builtin {
            ArrayBuiltin::Species => Ok(this),
            ArrayBuiltin::Keys | ArrayBuiltin::Values | ArrayBuiltin::Entries => {
                let kind = match builtin {
                    ArrayBuiltin::Keys => crate::object::ArrayIterationKind::Key,
                    ArrayBuiltin::Values => crate::object::ArrayIterationKind::Value,
                    _ => crate::object::ArrayIterationKind::KeyValue,
                };
                self.array_iterator(this, kind, span)
            }
            ArrayBuiltin::IteratorNext => self.array_iterator_next(this, span),
            ArrayBuiltin::Constructor => self.array_constructor(None, arguments, span),
            ArrayBuiltin::IsArray => self.array_is_array(arguments.next(), span),
            ArrayBuiltin::Of => self.array_of(this, arguments, span),
            ArrayBuiltin::FromAsync => self.array_from_async(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::From => self.array_from(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::Join => {
                self.array_join(this, arguments.next().unwrap_or(Value::Undefined), span)
            }
            ArrayBuiltin::ToString => self.array_to_string(this, span),
            ArrayBuiltin::ToLocaleString => self.array_to_locale_string(this, span),
            ArrayBuiltin::Push => self.array_push(this, arguments, span),
            ArrayBuiltin::Pop => self.array_pop(this, span),
            ArrayBuiltin::Shift => self.array_shift(this, span),
            ArrayBuiltin::Unshift => self.array_unshift(this, arguments, span),
            ArrayBuiltin::Reverse => self.array_reverse(this, span),
            ArrayBuiltin::Concat => self.array_concat(this, arguments, span),
            ArrayBuiltin::Splice => self.array_splice(this, arguments, span),
            ArrayBuiltin::Flat => {
                self.array_flat(this, arguments.next().unwrap_or(Value::Undefined), span)
            }
            ArrayBuiltin::FlatMap => self.array_flat_map(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::Slice => self.array_slice(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::Sort | ArrayBuiltin::ToSorted => self.array_sort(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                matches!(builtin, ArrayBuiltin::ToSorted),
                span,
            ),
            ArrayBuiltin::ToReversed => self.array_to_reversed(this, span),
            ArrayBuiltin::ToSpliced => self.array_to_spliced(this, arguments, span),
            ArrayBuiltin::With => self.array_with(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::Fill => self.array_fill(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::CopyWithin => self.array_copy_within(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::Includes | ArrayBuiltin::IndexOf | ArrayBuiltin::LastIndexOf => self
                .array_search(
                    builtin,
                    this,
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next(),
                    span,
                ),
            ArrayBuiltin::Reduce | ArrayBuiltin::ReduceRight => self.array_reduce(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next(),
                matches!(builtin, ArrayBuiltin::ReduceRight),
                span,
            ),
            ArrayBuiltin::Find
            | ArrayBuiltin::FindIndex
            | ArrayBuiltin::FindLast
            | ArrayBuiltin::FindLastIndex => self.array_find(
                builtin,
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::ForEach
            | ArrayBuiltin::Every
            | ArrayBuiltin::Some
            | ArrayBuiltin::Map
            | ArrayBuiltin::Filter => self.array_callback(
                builtin,
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            ArrayBuiltin::At => {
                self.array_at(this, arguments.next().unwrap_or(Value::Undefined), span)
            }
        }
    }
}
