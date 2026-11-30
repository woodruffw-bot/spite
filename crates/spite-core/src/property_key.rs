//! String and Symbol keys for ECMAScript object properties (6.1.7).

use crate::{JsString, JsSymbol};

/// An Object property key; symbols and strings occupy distinct key spaces.
///
/// This type represents an already converted key. JavaScript ToPropertyKey is
/// a runtime operation and may execute user code or complete abruptly.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum PropertyKey {
    /// A UTF-16 string key, including array indices and ordinary names.
    String(JsString),
    /// A symbol key compared by identity, never by description text.
    Symbol(JsSymbol),
}

/// A borrowed property key, allowing lookup without copying string storage.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PropertyKeyRef<'key> {
    /// A borrowed UTF-16 string key.
    String(&'key JsString),
    /// A borrowed symbol identity.
    Symbol(&'key JsSymbol),
}

impl<'key> PropertyKeyRef<'key> {
    /// Borrows a string key, or returns `None` for a symbol key.
    #[must_use]
    pub fn as_string(self) -> Option<&'key JsString> {
        match self {
            Self::String(value) => Some(value),
            Self::Symbol(_) => None,
        }
    }
}

impl<'key> From<&'key JsString> for PropertyKeyRef<'key> {
    fn from(value: &'key JsString) -> Self {
        Self::String(value)
    }
}

impl<'key> From<&'key JsSymbol> for PropertyKeyRef<'key> {
    fn from(value: &'key JsSymbol) -> Self {
        Self::Symbol(value)
    }
}

impl<'key> From<&'key PropertyKey> for PropertyKeyRef<'key> {
    fn from(value: &'key PropertyKey) -> Self {
        match value {
            PropertyKey::String(value) => Self::String(value),
            PropertyKey::Symbol(value) => Self::Symbol(value),
        }
    }
}

impl<'key> From<&PropertyKeyRef<'key>> for PropertyKeyRef<'key> {
    fn from(value: &PropertyKeyRef<'key>) -> Self {
        *value
    }
}

impl PropertyKey {
    /// Borrows a string key, or returns `None` for a symbol key.
    #[must_use]
    pub fn as_string(&self) -> Option<&JsString> {
        match self {
            Self::String(value) => Some(value),
            Self::Symbol(_) => None,
        }
    }

    /// Borrows a symbol key, or returns `None` for a string key.
    #[must_use]
    pub fn as_symbol(&self) -> Option<&JsSymbol> {
        match self {
            Self::Symbol(value) => Some(value),
            Self::String(_) => None,
        }
    }
}

impl From<JsString> for PropertyKey {
    fn from(value: JsString) -> Self {
        Self::String(value)
    }
}

impl From<JsSymbol> for PropertyKey {
    fn from(value: JsSymbol) -> Self {
        Self::Symbol(value)
    }
}

impl From<&str> for PropertyKey {
    fn from(value: &str) -> Self {
        Self::String(JsString::from(value))
    }
}

#[cfg(test)]
mod tests {
    use super::PropertyKey;
    use crate::{JsString, JsSymbol};
    use std::collections::HashMap;

    #[test]
    fn property_keys_separate_symbol_identity_from_equal_string_names() {
        for name in ["0", "length", "__proto__", "Symbol.iterator", ""] {
            let string = PropertyKey::from(name);
            let symbol = PropertyKey::from(JsSymbol::new(Some(JsString::from(name))));
            let other = PropertyKey::from(JsSymbol::new(Some(JsString::from(name))));
            assert_ne!(string, symbol);
            assert_ne!(symbol, other);
            // PropertyKey hashes immutable strings or Symbol identity, never Symbol liveness.
            #[allow(clippy::mutable_key_type)]
            let mut map = HashMap::new();
            map.insert(string.clone(), 1);
            map.insert(symbol.clone(), 2);
            map.insert(other.clone(), 3);
            assert_eq!(map.get(&PropertyKey::from(name)), Some(&1));
            assert_eq!(map.get(&symbol), Some(&2));
            assert_eq!(map.get(&other), Some(&3));
            assert!(string.as_string().is_some());
            assert!(string.as_symbol().is_none());
            assert!(symbol.as_string().is_none());
            assert!(symbol.as_symbol().is_some());
        }
    }

    #[test]
    fn string_keys_keep_exact_utf16_equality() {
        let units = vec![0xD800, 0x0061];
        let key = PropertyKey::from(JsString::from_code_units(units.clone()));
        assert_eq!(key, PropertyKey::from(JsString::from_code_units(units)));
        assert_ne!(key, PropertyKey::from("�a"));
        assert_eq!(
            PropertyKey::from(JsString::from("name")),
            PropertyKey::from("name")
        );
    }
}
