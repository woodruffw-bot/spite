//! All exact general-category aliases over complete Unicode characters.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;
use test_case::test_case;

use crate::common::assert_true;
use crate::common::regexp_properties::{Membership, assert_property_membership};

const CATEGORY_WITNESSES: &[u32] = &[
    0x0000,   // NUL
    0x000a,   // line feed
    0x0020,   // space
    0x0041,   // Latin capital A
    0x0061,   // Latin small a
    0x004b,   // Latin capital K
    0x006b,   // Latin small k
    0x00b5,   // micro sign
    0x0345,   // combining Greek ypogegrammeni
    0x0378,   // unassigned
    0x03a3,   // Greek capital sigma
    0x03c2,   // Greek final sigma
    0x03c3,   // Greek small sigma
    0x03b9,   // Greek small iota
    0x1f88,   // Greek capital alpha with psili and prosgegrammeni
    0x1f80,   // Greek small alpha with psili and ypogegrammeni
    0x2000,   // en quad
    0x2126,   // ohm sign
    0x212a,   // Kelvin sign
    0xd800,   // lone high surrogate
    0xdc00,   // lone low surrogate
    0xe000,   // private use
    0xfdd0,   // noncharacter
    0x10000,  // Linear B syllable
    0x1d400,  // mathematical bold capital A
    0x1f600,  // emoji
    0x10ffff, // last code point
];

#[test_case(
    &["C", "Other"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x0, 0xa, 0x378, 0xd800, 0xdc00, 0xe000, 0xfdd0, 0x10ffff]);
    "other_all_modes"
)]
#[test_case(
    &["Cc", "cntrl", "Control"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x0, 0xa]);
    "control_all_modes"
)]
#[test_case(
    &["Cf", "Format"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "format_all_modes"
)]
#[test_case(
    &["Cn", "Unassigned"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x378, 0xfdd0, 0x10ffff]);
    "unassigned_all_modes"
)]
#[test_case(
    &["Co", "Private_Use"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0xe000]);
    "private_use_all_modes"
)]
#[test_case(
    &["Cs", "Surrogate"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0xd800, 0xdc00]);
    "surrogate_all_modes"
)]
#[test_case(
    &["L", "Letter"],
    &["u", "v"],
    Membership::complementary(&[
        0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80, 0x2126,
        0x212a, 0x10000, 0x1d400,
    ]);
    "letter_case_sensitive"
)]
#[test_case(
    &["L", "Letter"],
    &["ui"],
    Membership {
        matches: &[
            0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80,
            0x2126, 0x212a, 0x10000, 0x1d400,
        ],
        complement_misses: &[
            0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x3a3, 0x3c2, 0x3c3, 0x1f88, 0x1f80, 0x2126,
            0x212a, 0x10000, 0x1d400,
        ],
    };
    "letter_unicode_ignore_case"
)]
#[test_case(
    &["L", "Letter"],
    &["vi"],
    Membership::complementary(&[
        0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80,
        0x2126, 0x212a, 0x10000, 0x1d400,
    ]);
    "letter_unicode_sets_ignore_case"
)]
#[test_case(
    &["LC", "Cased_Letter"],
    &["u", "v"],
    Membership::complementary(&[
        0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80, 0x2126,
        0x212a, 0x1d400,
    ]);
    "cased_letter_case_sensitive"
)]
#[test_case(
    &["LC", "Cased_Letter"],
    &["ui"],
    Membership {
        matches: &[
            0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80,
            0x2126, 0x212a, 0x1d400,
        ],
        complement_misses: &[
            0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x3a3, 0x3c2, 0x3c3, 0x1f88, 0x1f80, 0x2126,
            0x212a, 0x1d400,
        ],
    };
    "cased_letter_unicode_ignore_case"
)]
#[test_case(
    &["LC", "Cased_Letter"],
    &["vi"],
    Membership::complementary(&[
        0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80,
        0x2126, 0x212a, 0x1d400,
    ]);
    "cased_letter_unicode_sets_ignore_case"
)]
#[test_case(
    &["Ll", "Lowercase_Letter"],
    &["u", "v"],
    Membership::complementary(&[0x61, 0x6b, 0xb5, 0x3c2, 0x3c3, 0x3b9, 0x1f80]);
    "lowercase_letter_case_sensitive"
)]
#[test_case(
    &["Ll", "Lowercase_Letter"],
    &["ui"],
    Membership {
        matches: &[
            0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80,
            0x2126, 0x212a,
        ],
        complement_misses: &[],
    };
    "lowercase_letter_unicode_ignore_case"
)]
#[test_case(
    &["Ll", "Lowercase_Letter"],
    &["vi"],
    Membership::complementary(&[
        0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x1f88, 0x1f80,
        0x2126, 0x212a,
    ]);
    "lowercase_letter_unicode_sets_ignore_case"
)]
#[test_case(
    &["Lm", "Modifier_Letter"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "modifier_letter_all_modes"
)]
#[test_case(
    &["Lo", "Other_Letter"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x10000]);
    "other_letter_all_modes"
)]
#[test_case(
    &["Lt", "Titlecase_Letter"],
    &["u", "v"],
    Membership::complementary(&[0x1f88]);
    "titlecase_letter_case_sensitive"
)]
#[test_case(
    &["Lt", "Titlecase_Letter"],
    &["ui"],
    Membership {
        matches: &[0x1f88, 0x1f80],
        complement_misses: &[],
    };
    "titlecase_letter_unicode_ignore_case"
)]
#[test_case(
    &["Lt", "Titlecase_Letter"],
    &["vi"],
    Membership::complementary(&[0x1f88, 0x1f80]);
    "titlecase_letter_unicode_sets_ignore_case"
)]
#[test_case(
    &["Lu", "Uppercase_Letter"],
    &["u", "v"],
    Membership::complementary(&[0x41, 0x4b, 0x3a3, 0x2126, 0x212a, 0x1d400]);
    "uppercase_letter_case_sensitive"
)]
#[test_case(
    &["Lu", "Uppercase_Letter"],
    &["ui"],
    Membership {
        matches: &[
            0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x2126, 0x212a,
            0x1d400,
        ],
        complement_misses: &[0x1d400],
    };
    "uppercase_letter_unicode_ignore_case"
)]
#[test_case(
    &["Lu", "Uppercase_Letter"],
    &["vi"],
    Membership::complementary(&[
        0x41, 0x61, 0x4b, 0x6b, 0xb5, 0x345, 0x3a3, 0x3c2, 0x3c3, 0x3b9, 0x2126, 0x212a,
        0x1d400,
    ]);
    "uppercase_letter_unicode_sets_ignore_case"
)]
#[test_case(
    &["M", "Mark", "Combining_Mark"],
    &["u", "v"],
    Membership::complementary(&[0x345]);
    "mark_case_sensitive"
)]
#[test_case(
    &["M", "Mark", "Combining_Mark"],
    &["ui"],
    Membership {
        matches: &[0x345, 0x3b9],
        complement_misses: &[],
    };
    "mark_unicode_ignore_case"
)]
#[test_case(
    &["M", "Mark", "Combining_Mark"],
    &["vi"],
    Membership::complementary(&[0x345, 0x3b9]);
    "mark_unicode_sets_ignore_case"
)]
#[test_case(
    &["Mc", "Spacing_Mark"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "spacing_mark_all_modes"
)]
#[test_case(
    &["Me", "Enclosing_Mark"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "enclosing_mark_all_modes"
)]
#[test_case(
    &["Mn", "Nonspacing_Mark"],
    &["u", "v"],
    Membership::complementary(&[0x345]);
    "nonspacing_mark_case_sensitive"
)]
#[test_case(
    &["Mn", "Nonspacing_Mark"],
    &["ui"],
    Membership {
        matches: &[0x345, 0x3b9],
        complement_misses: &[],
    };
    "nonspacing_mark_unicode_ignore_case"
)]
#[test_case(
    &["Mn", "Nonspacing_Mark"],
    &["vi"],
    Membership::complementary(&[0x345, 0x3b9]);
    "nonspacing_mark_unicode_sets_ignore_case"
)]
#[test_case(
    &["N", "Number"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "number_all_modes"
)]
#[test_case(
    &["Nd", "digit", "Decimal_Number"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "decimal_number_all_modes"
)]
#[test_case(
    &["Nl", "Letter_Number"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "letter_number_all_modes"
)]
#[test_case(
    &["No", "Other_Number"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "other_number_all_modes"
)]
#[test_case(
    &["P", "punct", "Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "punctuation_all_modes"
)]
#[test_case(
    &["Pc", "Connector_Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "connector_punctuation_all_modes"
)]
#[test_case(
    &["Pd", "Dash_Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "dash_punctuation_all_modes"
)]
#[test_case(
    &["Pe", "Close_Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "close_punctuation_all_modes"
)]
#[test_case(
    &["Pf", "Final_Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "final_punctuation_all_modes"
)]
#[test_case(
    &["Pi", "Initial_Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "initial_punctuation_all_modes"
)]
#[test_case(
    &["Po", "Other_Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "other_punctuation_all_modes"
)]
#[test_case(
    &["Ps", "Open_Punctuation"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "open_punctuation_all_modes"
)]
#[test_case(
    &["S", "Symbol"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x1f600]);
    "symbol_all_modes"
)]
#[test_case(
    &["Sc", "Currency_Symbol"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "currency_symbol_all_modes"
)]
#[test_case(
    &["Sk", "Modifier_Symbol"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "modifier_symbol_all_modes"
)]
#[test_case(
    &["Sm", "Math_Symbol"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "math_symbol_all_modes"
)]
#[test_case(
    &["So", "Other_Symbol"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x1f600]);
    "other_symbol_all_modes"
)]
#[test_case(
    &["Z", "Separator"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x20, 0x2000]);
    "separator_all_modes"
)]
#[test_case(
    &["Zl", "Line_Separator"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "line_separator_all_modes"
)]
#[test_case(
    &["Zp", "Paragraph_Separator"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[]);
    "paragraph_separator_all_modes"
)]
#[test_case(
    &["Zs", "Space_Separator"],
    &["u", "ui", "v", "vi"],
    Membership::complementary(&[0x20, 0x2000]);
    "space_separator_all_modes"
)]
fn general_category_membership(aliases: &[&str], flags: &[&str], expected: Membership<'_>) {
    for alias in aliases {
        let properties = [
            *alias,
            &format!("gc={alias}"),
            &format!("General_Category={alias}"),
        ];
        assert_property_membership(&properties, flags, CATEGORY_WITNESSES, expected);
    }
}

#[test]
fn unicode_general_category_results_snapshot() {
    let mut rows = String::new();
    for name in [
        "C", "Cc", "Cf", "Cn", "Co", "Cs", "L", "LC", "Ll", "Lm", "Lo", "Lt", "Lu", "M", "Mc",
        "Me", "Mn", "N", "Nd", "Nl", "No", "P", "Pc", "Pd", "Pe", "Pf", "Pi", "Po", "Ps", "S",
        "Sc", "Sk", "Sm", "So", "Z", "Zl", "Zp", "Zs",
    ] {
        for body in [
            format!(r"\p{{{name}}}"),
            format!(r"\P{{gc={name}}}"),
            format!(r"(?<x>[\p{{General_Category={name}}}K])"),
        ] {
            let pattern = JsString::from(body.as_str());
            for flags in ["dug", "diug", "divg", "divy"] {
                for input in ["KaμΣς😀\u{378}\n", "X\r\nA\u{2028}😀", ""] {
                    let input = JsString::from(input);
                    for start in [0, 1, 3] {
                        let script = format!(
                            r#"
                                let r = new RegExp({pattern:?}, {flags:?});
                                r.lastIndex = {start};
                                let m = r.exec({input:?});
                                JSON.stringify({{
                                    m,
                                    index: m?.index,
                                    groups: m?.groups,
                                    indices: m?.indices,
                                    indexGroups: m?.indices?.groups,
                                    lastIndex: r.lastIndex,
                                    source: r.source
                                }})
                            "#
                        );
                        let Value::String(result) = Realm::default().eval(&script).unwrap() else {
                            panic!("{script}")
                        };
                        writeln!(
                            rows,
                            "{body:?} flags={flags:?} input={input:?} lastIndex={start} => {result}"
                        ,
result = result.to_utf8().expect("JSON output must be valid UTF-8"),
)
                        .unwrap();
                    }
                }
            }
        }
    }
    insta::assert_snapshot!(rows);
}

#[test]
fn unicode_general_category_captures_context_and_pair_starts() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /^(?<x>([\p{{gc=Lu}}K]))$/dim{mode}g,
                    m = r.exec('\u0378\r\nK\u2028');
                m.index === 3 && m[1] === 'K' && m[2] === 'K' && m.indices.groups.x === m.indices[1] && m
                    .indices[2][1] === 4 && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /(?<__proto__>\p{{gc=So}})/d{mode}y;
                r.lastIndex = 1;
                let m = r.exec('😀A');
                m.index === 0 && m[1] === '😀' && m.indices[1][1] === 2 && r.lastIndex === 2 && Object
                    .getPrototypeOf(m.groups) === null && m.indices.groups.__proto__ === m.indices[1]
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /\p{{Cs}}/d{mode}g;
                r.lastIndex = 1;
                let m = r.exec('😀\uD800');
                m.index === 2 && m[0] === '\uD800' && r.lastIndex === 3
            "#
        ));
        assert_true(&format!(
            r"let r=/\p{{Cs}}/{mode}y;r.lastIndex=1;r.exec('😀\uD800')===null&&r.lastIndex===0"
        ));
    }
}

#[test]
fn unicode_general_category_consumers_preserve_original_text() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let a = [...'A😀\u0378B'.matchAll(/(?<x>\P{{L}})/d{mode}g)];
                a.length === 2 && a[0][1] === '😀' && a[0].index === 1 && a[0].indices[1][1] === 3 && a[1][
                    1
                ] === '\u0378' && a[1].index === 3
            "#
        ));
        assert_true(&format!(
            r"'AB\u0378'.replace(/(?<x>\p{{Letter}})/{mode}g,'<$1:$<x>>')==='<A:A><B:B>\u0378'"
        ));
        assert_true(&format!(
            r#"
                '\u0378AB\u0378'.split(/(\p{{General_Category=Letter}})/{mode}).join('|') ===
                    '\u0378|A||B|\u0378' && '\u0378😀A'.search(/\p{{L}}/{mode}) === 3 && 'AB\u0378'
                    .match(/\p{{L}}/{mode}g).join('') === 'AB'
            "#
        ));
        assert_true(&format!(
            r#"
                let t = '',
                    x = 'AB\u0378A'.replace(/(\p{{L}})/{mode}g, (m, c, p) => {{
                        t += p;
                        return '_'
                    }});
                x === '__\u0378_' && t === '013'
            "#
        ));
    }
}

#[test]
fn unicode_general_category_clones_coercions_and_strict_writes() {
    assert_true(
        r#"
            let r = /^(?<x>\p{gc=Lu})$/dmu,
                c = new RegExp(r, 'divy');
            c.source === '^(?<x>\\p{gc=Lu})$' && c.unicodeSets && !c.unicode && !c.multiline && c.exec('a')
                .groups.x === 'a' && c.lastIndex === 1
        "#,
    );
    assert_true(
        r#"
            let t = '',
                r = /\p{So}/uy;
            r.lastIndex = {
                valueOf() {
                    t += 'i';
                    return 1
                }
            };
            let m = r.exec({
                toString() {
                    t += 's';
                    return '😀'
                }
            });
            t === 'si' && m[0] === '😀' && m.index === 0 && r.lastIndex === 2
        "#,
    );
    assert_true(
        r#"
            let r = /\p{Lu}/vy;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('A')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /\p{Cs}/vy;
            r.lastIndex = 1;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('😀\uD800')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 1
        "#,
    );
}

#[test]
fn unicode_general_category_opted_work_and_remaining_sets() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval("let r=/\\p{Lu}/ug,marker=0,text='\\u0378'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
    assert_true(
        r"let m=/[\p{Lu}&&A]/v.exec('A');m!==null&&m.length===1&&m[0]==='A'&&m.index===0&&m.input==='A'",
    );
    assert_true(r"/[\p{Lu}--A]/v.exec('A')===null");
    assert_true(
        r#"
            let s = String.fromCodePoint(0x4b),
                m = /[\p{Lu}--A]/v.exec(s);
            m !== null && m.length === 1 && m[0] === s && m.index === 0 && m.input === s
        "#,
    );
    for source in [r"/\p{Lu}+b/u.exec('AA')", r"/\p{Lu}A/v.exec('AA')"] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}

#[test]
fn unicode_general_category_repetitions_retain_last_capture_and_outside_words() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /\B(?<x>\p{{So}})+\B/d{mode}g,
                    m = r.exec('\u0378😀😀😀\u0378');
                m.index === 1 && m[0] === '😀😀😀' && m.groups.x === '😀' && m.indices.groups.x[0] === 5 && m
                    .indices.groups.x[1] === 7 && r.lastIndex === 7
            "#
        ));
    }
}

#[test]
fn unicode_general_category_direct_eval_preserves_surrounding_execution() {
    assert_true(
        r#"
            let marker = 0,
                result;
            try {
                result = eval("marker=1; /\\p{General_Category=Letter}/u.test('a');")
            } catch {
                marker = 2
            } finally {
                marker = 3
            }
            marker === 3 && result === true
        "#,
    );
}
