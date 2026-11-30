//! Generic element searches with distinct equality/presence rules (23.1.3.16–17/20).

use super::Builtin;
use crate::function::indexed_search::IndexedSearch;
use crate::{Error, Realm, Value};
use spite_core::Span;

impl Realm {
    pub(crate) fn array_search(
        &mut self,
        builtin: Builtin,
        receiver: Value,
        search: Value,
        from: Option<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let Value::Object(object) = self.box_primitive(receiver, span)? else {
            unreachable!("ToObject");
        };
        let length = self.length_of_array_like(&object, span)?;
        let kind = match builtin {
            Builtin::ArrayIncludes => IndexedSearch::Includes,
            Builtin::ArrayIndexOf => IndexedSearch::IndexOf,
            Builtin::ArrayLastIndexOf => IndexedSearch::LastIndexOf,
            _ => unreachable!("only Array search methods reach this dispatch"),
        };
        self.indexed_search(&object, length, kind, search, from, span)
    }
}
