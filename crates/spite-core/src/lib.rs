//! Shared ECMAScript source locations, diagnostics, strings, symbols and numeric utilities.

pub mod date;
mod property_key;
mod symbol;
mod well_known;

pub use property_key::{PropertyKey, PropertyKeyRef};
pub use spite_source::{Diagnostic, DiagnosticKind, JsString, Span, parse_radix_integer};
pub use spite_unicode::{
    UNICODE_VERSION, canonical_combining_class, canonical_composition, hangul_decomposition,
    is_identifier_part, is_identifier_start, is_line_terminator, is_unicode_case_ignorable,
    is_unicode_cased, is_whitespace, regexp_canonicalize_character, unicode_case_mapping,
    unicode_decomposition,
};
pub use symbol::{JsSymbol, WeakJsSymbol};
#[doc(hidden)]
pub use symbol::{SymbolCollectionGuard, SymbolCollectionPin};
pub use well_known::WellKnownSymbol;
