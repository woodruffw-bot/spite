//! UTF-16 strings, source ranges, diagnostics, and digit parsing for ECMAScript.

mod diagnostic;
mod js_string;
mod number;
mod span;

pub use diagnostic::{Diagnostic, DiagnosticKind};
pub use js_string::JsString;
pub use number::parse_radix_integer;
pub use span::Span;
