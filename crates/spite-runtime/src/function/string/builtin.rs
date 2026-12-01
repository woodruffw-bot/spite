//! String built-in metadata and call dispatch (22.1).

#[cfg(feature = "annex_b")]
use super::LegacyMethod;
use crate::{Error, Realm, Value};
use spite_core::{Span, WellKnownSymbol};

#[derive(Clone, Copy, Debug)]
pub(crate) enum StringBuiltin {
    Iterator,
    IteratorNext,
    Constructor,
    ToString,
    ValueOf,
    FromCharCode,
    FromCodePoint,
    Raw,
    At,
    CharAt,
    CharCodeAt,
    CodePointAt,
    IsWellFormed,
    ToWellFormed,
    ToLowerCase,
    ToUpperCase,
    ToLocaleLowerCase,
    ToLocaleUpperCase,
    Normalize,
    LocaleCompare,
    Match,
    MatchAll,
    Search,
    Concat,
    Slice,
    Substring,
    Trim,
    TrimStart,
    TrimEnd,
    Repeat,
    PadStart,
    PadEnd,
    IndexOf,
    LastIndexOf,
    Includes,
    StartsWith,
    EndsWith,
    Split,
    Replace,
    ReplaceAll,
    #[cfg(feature = "annex_b")]
    Legacy(LegacyMethod),
}

impl StringBuiltin {
    fn metadata(self) -> (&'static str, f64) {
        match self {
            Self::Iterator => ("[Symbol.iterator]", 0.0),
            Self::IteratorNext => ("next", 0.0),
            Self::Constructor => ("String", 1.0),
            Self::ToString => ("toString", 0.0),
            Self::ValueOf => ("valueOf", 0.0),
            Self::FromCharCode => ("fromCharCode", 1.0),
            Self::FromCodePoint => ("fromCodePoint", 1.0),
            Self::Raw => ("raw", 1.0),
            Self::At => ("at", 1.0),
            Self::CharAt => ("charAt", 1.0),
            Self::CharCodeAt => ("charCodeAt", 1.0),
            Self::CodePointAt => ("codePointAt", 1.0),
            Self::IsWellFormed => ("isWellFormed", 0.0),
            Self::ToWellFormed => ("toWellFormed", 0.0),
            Self::ToLowerCase => ("toLowerCase", 0.0),
            Self::ToUpperCase => ("toUpperCase", 0.0),
            Self::ToLocaleLowerCase => ("toLocaleLowerCase", 0.0),
            Self::ToLocaleUpperCase => ("toLocaleUpperCase", 0.0),
            Self::Normalize => ("normalize", 0.0),
            Self::LocaleCompare => ("localeCompare", 1.0),
            Self::Match => ("match", 1.0),
            Self::MatchAll => ("matchAll", 1.0),
            Self::Search => ("search", 1.0),
            Self::Concat => ("concat", 1.0),
            Self::Slice => ("slice", 2.0),
            Self::Substring => ("substring", 2.0),
            Self::Trim => ("trim", 0.0),
            Self::TrimStart => ("trimStart", 0.0),
            Self::TrimEnd => ("trimEnd", 0.0),
            Self::Repeat => ("repeat", 1.0),
            Self::PadStart => ("padStart", 1.0),
            Self::PadEnd => ("padEnd", 1.0),
            Self::IndexOf => ("indexOf", 1.0),
            Self::LastIndexOf => ("lastIndexOf", 1.0),
            Self::Includes => ("includes", 1.0),
            Self::StartsWith => ("startsWith", 1.0),
            Self::EndsWith => ("endsWith", 1.0),
            Self::Split => ("split", 2.0),
            Self::Replace => ("replace", 2.0),
            Self::ReplaceAll => ("replaceAll", 2.0),
            #[cfg(feature = "annex_b")]
            Self::Legacy(method) => (method.name(), method.length()),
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
    #[inline(never)]
    pub(in crate::function) fn call_string_builtin(
        &mut self,
        builtin: StringBuiltin,
        this: Value,
        mut arguments: std::vec::IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        match builtin {
            StringBuiltin::Constructor => self.string_constructor(None, arguments.next(), span),
            StringBuiltin::Raw => {
                let template = arguments.next().unwrap_or(Value::Undefined);
                self.string_raw(template, arguments, span)
            }
            StringBuiltin::Concat => self.string_concat(this, arguments, span),
            StringBuiltin::Normalize => {
                self.string_normalize(this, arguments.next().unwrap_or(Value::Undefined), span)
            }
            StringBuiltin::LocaleCompare => {
                self.string_locale_compare(this, arguments.next().unwrap_or(Value::Undefined), span)
            }
            StringBuiltin::Match | StringBuiltin::MatchAll | StringBuiltin::Search => {
                let symbol = match builtin {
                    StringBuiltin::Match => WellKnownSymbol::Match,
                    StringBuiltin::MatchAll => WellKnownSymbol::MatchAll,
                    _ => WellKnownSymbol::Search,
                };
                self.string_pattern_hook(
                    this,
                    arguments.next().unwrap_or(Value::Undefined),
                    symbol,
                    span,
                )
            }
            StringBuiltin::ToLowerCase
            | StringBuiltin::ToUpperCase
            | StringBuiltin::ToLocaleLowerCase
            | StringBuiltin::ToLocaleUpperCase => {
                // Without ECMA-402, the host locale is fixed to Unicode's
                // locale-neutral default. Reserved locale arguments are ignored.
                self.string_case(
                    this,
                    matches!(
                        builtin,
                        StringBuiltin::ToUpperCase | StringBuiltin::ToLocaleUpperCase
                    ),
                    span,
                )
            }
            StringBuiltin::Split => self.string_split(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            StringBuiltin::Replace => self.string_replace(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            StringBuiltin::ReplaceAll => self.string_replace_all(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            StringBuiltin::Includes | StringBuiltin::StartsWith | StringBuiltin::EndsWith => self
                .string_search_predicate(
                    builtin,
                    this,
                    arguments.next().unwrap_or(Value::Undefined),
                    arguments.next().unwrap_or(Value::Undefined),
                    span,
                ),
            StringBuiltin::IndexOf | StringBuiltin::LastIndexOf => self.string_index_of(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                matches!(builtin, StringBuiltin::LastIndexOf),
                span,
            ),
            StringBuiltin::Repeat => {
                self.string_repeat(this, arguments.next().unwrap_or(Value::Undefined), span)
            }
            StringBuiltin::PadStart | StringBuiltin::PadEnd => self.string_pad(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                matches!(builtin, StringBuiltin::PadStart),
                span,
            ),
            StringBuiltin::Trim | StringBuiltin::TrimStart | StringBuiltin::TrimEnd => {
                self.string_trim(builtin, this, span)
            }
            StringBuiltin::Slice | StringBuiltin::Substring => self.string_substring(
                this,
                arguments.next().unwrap_or(Value::Undefined),
                arguments.next().unwrap_or(Value::Undefined),
                matches!(builtin, StringBuiltin::Slice),
                span,
            ),
            StringBuiltin::FromCharCode | StringBuiltin::FromCodePoint => self.string_from_codes(
                arguments,
                matches!(builtin, StringBuiltin::FromCodePoint),
                span,
            ),
            StringBuiltin::At
            | StringBuiltin::CharAt
            | StringBuiltin::CharCodeAt
            | StringBuiltin::CodePointAt => self.string_character(
                builtin,
                this,
                arguments.next().unwrap_or(Value::Undefined),
                span,
            ),
            StringBuiltin::ToString | StringBuiltin::ValueOf => {
                self.this_string_value(&this, span).map(Value::String)
            }
            StringBuiltin::IsWellFormed | StringBuiltin::ToWellFormed => {
                self.string_well_formed(this, matches!(builtin, StringBuiltin::ToWellFormed), span)
            }
            StringBuiltin::Iterator => self.string_iterator(this, span),
            StringBuiltin::IteratorNext => self.string_iterator_next(this, span),
            #[cfg(feature = "annex_b")]
            StringBuiltin::Legacy(method) => {
                self.legacy_string_method(method, this, arguments, span)
            }
        }
    }
}
