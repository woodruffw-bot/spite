//! Immutable ECMAScript Symbol identity (6.1.5).

use crate::JsString;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

mod collection;
#[doc(hidden)]
pub use collection::{SymbolCollectionGuard, SymbolCollectionPin};

struct SymbolData {
    description: Option<JsString>,
    // A collector can retire an unreachable identity before releasing its last
    // internal owners. The transition is irreversible: weak handles cannot
    // resurrect an identity during allocator re-entry from the later sweep.
    retired: AtomicBool,
}

/// An immutable ECMAScript Symbol identity with an optional UTF-16 description.
///
/// Cloning preserves identity. Description text never determines equality, and
/// an absent description is distinct from an empty description. This constructor
/// does not use the runtime registry or the shared [`crate::WellKnownSymbol`] table.
#[derive(Clone)]
pub struct JsSymbol(Arc<SymbolData>);

impl JsSymbol {
    /// Creates a fresh symbol, distinct from every other live symbol.
    #[must_use]
    pub fn new(description: Option<JsString>) -> Self {
        Self(Arc::new(SymbolData {
            description,
            retired: AtomicBool::new(false),
        }))
    }

    /// Borrows the description without copying its UTF-16 code units.
    #[must_use]
    pub fn description(&self) -> Option<&JsString> {
        self.0.description.as_ref()
    }

    /// Creates an identity reference that does not keep this symbol alive.
    #[must_use]
    pub fn downgrade(&self) -> WeakJsSymbol {
        WeakJsSymbol(Arc::downgrade(&self.0))
    }
}

/// A non-owning Symbol identity for weak collections.
///
/// Equality and hashing preserve allocation identity even after the last strong
/// reference is dropped. The weak allocation prevents address reuse until every
/// weak reference is dropped; no address is exposed as a JavaScript value.
#[derive(Clone, Debug)]
pub struct WeakJsSymbol(Weak<SymbolData>);

impl WeakJsSymbol {
    /// Returns a strong reference unless the identity has expired or been collected.
    ///
    /// Host-owned strong symbols keep their identity alive. A collector may
    /// retire an unreachable identity before releasing its internal storage;
    /// this weak handle cannot resurrect that retired identity.
    #[must_use]
    pub fn upgrade(&self) -> Option<JsSymbol> {
        let (data, live) = {
            let _guard = collection::lock();
            let data = self.0.upgrade();
            let live = data
                .as_ref()
                .is_some_and(|data| !data.retired.load(Ordering::Acquire));
            (data, live)
        };
        // Even a rejected temporary can be the last strong owner. Drop it only
        // after unlocking: its deallocator may itself upgrade a weak Symbol.
        if live {
            data.map(JsSymbol)
        } else {
            drop(data);
            None
        }
    }
}

impl PartialEq for WeakJsSymbol {
    fn eq(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

impl Eq for WeakJsSymbol {}

impl Hash for WeakJsSymbol {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.as_ptr().hash(state);
    }
}

impl PartialEq for JsSymbol {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for JsSymbol {}

impl Hash for JsSymbol {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // The allocation remains alive for every copy of this identity. Pointer
        // hashing is safe and process-local; addresses are never JS values.
        Arc::as_ptr(&self.0).hash(state);
    }
}

impl fmt::Debug for JsSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JsSymbol")
            .field("description", &self.description())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::JsSymbol;
    use crate::JsString;
    use std::collections::HashSet;
    use std::sync::Arc;

    #[test]
    fn weak_symbols_preserve_identity_without_retaining_values() {
        let symbol = JsSymbol::new(Some(JsString::from("key")));
        let weak = symbol.downgrade();
        assert_eq!(weak.upgrade(), Some(symbol.clone()));
        let mut keys = HashSet::new();
        assert!(keys.insert(weak.clone()));
        assert!(!keys.insert(symbol.downgrade()));
        assert!(keys.insert(JsSymbol::new(symbol.description().cloned()).downgrade()));
        drop(symbol);
        assert_eq!(weak.upgrade(), None);
        assert!(keys.contains(&weak));
        assert_eq!(keys.len(), 2);
    }

    #[test]
    fn equal_descriptions_do_not_alias_and_clones_preserve_identity() {
        for description in [None, Some(JsString::from("")), Some(JsString::from("name"))] {
            let first = JsSymbol::new(description.clone());
            let second = JsSymbol::new(description.clone());
            let copy = first.clone();
            assert_ne!(first, second);
            assert_eq!(first, copy);
            assert_eq!(first.description(), description.as_ref());
            // Symbol Hash/Eq use immutable allocation identity, never the liveness flag.
            #[allow(clippy::mutable_key_type)]
            let mut set = HashSet::new();
            assert!(set.insert(first));
            assert!(!set.insert(copy));
            assert!(set.insert(second));
            assert_eq!(set.len(), 2);
        }
    }

    #[test]
    fn descriptions_preserve_absence_empty_strings_and_lone_surrogates() {
        assert_eq!(JsSymbol::new(None).description(), None);
        let empty = JsSymbol::new(Some(JsString::from("")));
        assert_eq!(empty.description().unwrap().code_units(), &[]);
        let raw = JsString::from_code_units(vec![0xD800, 0, 0xDC00]);
        let symbol = JsSymbol::new(Some(raw.clone()));
        assert_eq!(symbol.description(), Some(&raw));
    }

    #[test]
    fn dropping_the_original_keeps_cloned_identity_and_description_alive() {
        let (copy, weak) = {
            let original = JsSymbol::new(Some(JsString::from("kept")));
            (original.clone(), Arc::downgrade(&original.0))
        };
        assert_eq!(copy.description(), Some(&JsString::from("kept")));
        assert!(weak.upgrade().is_some());
        drop(copy);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn symbol_identity_survives_thread_transfer_without_global_counters() {
        let symbol = JsSymbol::new(Some(JsString::from("shared")));
        let copy = symbol.clone();
        let (returned, fresh) =
            std::thread::spawn(move || (copy, JsSymbol::new(Some(JsString::from("shared")))))
                .join()
                .unwrap();
        assert_eq!(symbol, returned);
        assert_ne!(symbol, fresh);
    }
}
