//! Membership checks for the Unicode property escape and character class forms.

use super::eval_string;
use spite_core::JsString;
use spite_runtime::Realm;

/// Code points that match the property or fail to match its complement.
#[derive(Clone, Copy)]
pub struct Membership<'a> {
    pub matches: &'a [u32],
    pub complement_misses: &'a [u32],
}

impl<'a> Membership<'a> {
    pub const fn complementary(matches: &'a [u32]) -> Self {
        Self {
            matches,
            complement_misses: matches,
        }
    }
}

/// Checks each witness in both escapes and their ordinary and negated classes.
#[track_caller]
pub fn assert_property_membership(
    properties: &[&str],
    flags: &[&str],
    witnesses: &[u32],
    expected: Membership<'_>,
) {
    for property in properties {
        let patterns = [
            format!(r"^\p{{{property}}}$"),
            format!(r"^\P{{{property}}}$"),
            format!(r"^[\p{{{property}}}]$"),
            format!(r"^[\P{{{property}}}]$"),
            format!(r"^[^\p{{{property}}}]$"),
            format!(r"^[^\P{{{property}}}]$"),
        ]
        .map(|pattern| JsString::from(pattern.as_str()));
        for mode in flags {
            let source = format!(
                r#"
                    (() => {{
                        const matches = {matches:?};
                        const complementMisses = {complement_misses:?};
                        const witnesses = {witnesses:?};
                        const [
                            property, complement, propertyClass, complementClass,
                            negatedPropertyClass, negatedComplementClass,
                        ] = {patterns:?};
                        const cases = [
                            [property, matches, true],
                            [complement, complementMisses, false],
                            [propertyClass, matches, true],
                            [complementClass, complementMisses, false],
                            [negatedPropertyClass, matches, false],
                            [negatedComplementClass, complementMisses, true],
                        ];
                        for (const [pattern, points, matchIfIncluded] of cases) {{
                            const regexp = new RegExp(pattern, "{mode}");
                            for (const point of witnesses) {{
                                const expected = points.includes(point) === matchIfIncluded;
                                const actual = regexp.test(String.fromCodePoint(point));
                                if (actual !== expected) {{
                                    return pattern + " at U+" + point.toString(16).toUpperCase() +
                                        " expected " + expected + ", got " + actual;
                                }}
                            }}
                        }}
                        return "";
                    }})()
                "#,
                matches = expected.matches,
                complement_misses = expected.complement_misses,
            );
            let failure = eval_string(&mut Realm::default(), &source);
            assert!(failure.is_empty(), "flags={mode} {failure}");
        }
    }
}
