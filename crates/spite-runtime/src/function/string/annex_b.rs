//! Annex B UTF-16 substring and HTML string methods (B.2.2).

use super::sequence;
use crate::{Error, Realm, Value};
use spite_core::{JsString, Span};
use std::vec::IntoIter;

#[derive(Clone, Copy, Debug)]
pub(crate) enum LegacyMethod {
    Substr,
    Anchor,
    Big,
    Blink,
    Bold,
    Fixed,
    FontColor,
    FontSize,
    Italics,
    Link,
    Small,
    Strike,
    Sub,
    Sup,
}

impl LegacyMethod {
    pub(super) const ALL: [Self; 14] = [
        Self::Substr,
        Self::Anchor,
        Self::Big,
        Self::Blink,
        Self::Bold,
        Self::Fixed,
        Self::FontColor,
        Self::FontSize,
        Self::Italics,
        Self::Link,
        Self::Small,
        Self::Strike,
        Self::Sub,
        Self::Sup,
    ];

    pub(in crate::function) fn name(self) -> &'static str {
        match self {
            Self::Substr => "substr",
            Self::Anchor => "anchor",
            Self::Big => "big",
            Self::Blink => "blink",
            Self::Bold => "bold",
            Self::Fixed => "fixed",
            Self::FontColor => "fontcolor",
            Self::FontSize => "fontsize",
            Self::Italics => "italics",
            Self::Link => "link",
            Self::Small => "small",
            Self::Strike => "strike",
            Self::Sub => "sub",
            Self::Sup => "sup",
        }
    }

    pub(in crate::function) fn length(self) -> f64 {
        match self {
            Self::Substr => 2.0,
            Self::Anchor | Self::FontColor | Self::FontSize | Self::Link => 1.0,
            _ => 0.0,
        }
    }

    fn html(self) -> (&'static str, Option<&'static str>) {
        match self {
            Self::Anchor => ("a", Some("name")),
            Self::Big => ("big", None),
            Self::Blink => ("blink", None),
            Self::Bold => ("b", None),
            Self::Fixed => ("tt", None),
            Self::FontColor => ("font", Some("color")),
            Self::FontSize => ("font", Some("size")),
            Self::Italics => ("i", None),
            Self::Link => ("a", Some("href")),
            Self::Small => ("small", None),
            Self::Strike => ("strike", None),
            Self::Sub => ("sub", None),
            Self::Sup => ("sup", None),
            Self::Substr => unreachable!("only HTML methods have a tag"),
        }
    }
}

impl Realm {
    #[inline(never)]
    pub(in crate::function) fn legacy_string_method(
        &mut self,
        method: LegacyMethod,
        receiver: Value,
        mut arguments: IntoIter<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        Self::require_object_coercible(&receiver, span)?;
        let text = self.string(receiver, span)?;
        if matches!(method, LegacyMethod::Substr) {
            let start = self.number(arguments.next().unwrap_or(Value::Undefined), span)?;
            let from = sequence::position(start, text.len(), true);
            let length = match arguments.next() {
                None | Some(Value::Undefined) => text.len(),
                Some(value) => sequence::position(self.number(value, span)?, text.len(), false),
            };
            let to = from.saturating_add(length).min(text.len());
            return self.copy_string_units(&text.code_units()[from..to], span);
        }

        // CreateHTML observes receiver conversion before any attribute value.
        let (tag, attribute) = method.html();
        let attribute = match attribute {
            Some(name) => Some((
                name,
                self.string(arguments.next().unwrap_or(Value::Undefined), span)?,
            )),
            None => None,
        };
        let mut result = Vec::new();
        self.append_budgeted_string(
            &mut result,
            &JsString::from(format!("<{tag}").as_str()),
            span,
        )?;
        if let Some((name, value)) = attribute {
            self.append_budgeted_string(
                &mut result,
                &JsString::from(format!(" {name}=\"").as_str()),
                span,
            )?;
            self.object_work(span, |_, budget| budget.charge(value.len()))?;
            let mut rest = value.code_units();
            while let Some(index) = rest.iter().position(|&unit| unit == u16::from(b'"')) {
                self.append_annex_b_units(&mut result, &rest[..index], span)?;
                const QUOTE_ENTITY: &[u16] = &[
                    b'&' as u16,
                    b'q' as u16,
                    b'u' as u16,
                    b'o' as u16,
                    b't' as u16,
                    b';' as u16,
                ];
                self.append_annex_b_units(&mut result, QUOTE_ENTITY, span)?;
                rest = &rest[index + 1..];
            }
            self.append_annex_b_units(&mut result, rest, span)?;
            self.append_annex_b_units(&mut result, &[u16::from(b'"')], span)?;
        }
        self.append_annex_b_units(&mut result, &[u16::from(b'>')], span)?;
        self.append_annex_b_units(&mut result, text.code_units(), span)?;
        self.append_budgeted_string(
            &mut result,
            &JsString::from(format!("</{tag}>").as_str()),
            span,
        )?;
        Ok(Value::String(JsString::from_code_units(result)))
    }
}
