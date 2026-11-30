//! Exact Common Script aliases, complements, consumers, and Unicode 18 changes.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;
use crate::common::regexp_properties::{Membership, assert_property_membership};

#[test]
fn unicode_common_script_aliases_complements_and_fold_modes() {
    let properties = &["Script=Zyyy", "Script=Common", "sc=Zyyy", "sc=Common"];
    let points = &[
        0x0, 0xa, 0x20, 0x30, 0x31, 0x41, 0x61, 0xb5, 0x39c, 0x3bc, 0x3a3, 0x5d0, 0x621, 0x2000,
        0x200d, 0x212a, 0x2160, 0x3000, 0x3001, 0x4e00, 0xd800, 0xdc00, 0xe000, 0xfdd0, 0x1f600,
        0x1f1e6, 0x10ffff,
    ];
    assert_property_membership(
        properties,
        &["u", "v"],
        points,
        Membership::complementary(&[
            0x0, 0xa, 0x20, 0x30, 0x31, 0xb5, 0x2000, 0x3000, 0x3001, 0x1f600, 0x1f1e6,
        ]),
    );
    assert_property_membership(
        properties,
        &["ui"],
        points,
        Membership {
            matches: &[
                0x0, 0xa, 0x20, 0x30, 0x31, 0xb5, 0x39c, 0x3bc, 0x2000, 0x3000, 0x3001, 0x1f600,
                0x1f1e6,
            ],
            complement_misses: &[
                0x0, 0xa, 0x20, 0x30, 0x31, 0x2000, 0x3000, 0x3001, 0x1f600, 0x1f1e6,
            ],
        },
    );
    assert_property_membership(
        properties,
        &["vi"],
        points,
        Membership::complementary(&[
            0x0, 0xa, 0x20, 0x30, 0x31, 0xb5, 0x39c, 0x3bc, 0x2000, 0x3000, 0x3001, 0x1f600,
            0x1f1e6,
        ]),
    );
}

#[test]
fn unicode_common_script_unicode18_additions() {
    let properties = &["sc=Zyyy"];
    let points = &[
        0x208f, 0x20c2, 0x20c3, 0x20c4, 0x2e60, 0x2e61, 0x2e62, 0x2e63, 0x1ced2, 0x1ced3, 0x1ced4,
        0x1cedd, 0x1cede, 0x1cedf, 0x1cef1, 0x1cef2, 0x1cef3, 0x1cef4, 0x1cef5, 0x1cef6, 0x1cef7,
        0x1cef8, 0x1cef9, 0x1cefa, 0x1cefb, 0x1cefc, 0x1cefd, 0x1d1eb, 0x1d1ec, 0x1d1ed, 0x1d1ee,
        0x1d1ef, 0x1d1f0, 0x1d1f1, 0x1d1f2, 0x1d1f3, 0x1d1f4, 0x1d1f5, 0x1d1f6, 0x1d1f7, 0x1d1f8,
        0x1d1f9, 0x1d1fa, 0x1d1fb, 0x1d1fc, 0x1d1fd, 0x1d1fe, 0x1d1ff, 0x1d250, 0x1d251, 0x1d252,
        0x1d253, 0x1d254, 0x1d255, 0x1d256, 0x1d257, 0x1d258, 0x1d259, 0x1d25a, 0x1d25d, 0x1d25e,
        0x1d25f, 0x1d260, 0x1d261, 0x1d262, 0x1d263, 0x1d264, 0x1d265, 0x1d266, 0x1d267, 0x1d268,
        0x1d269, 0x1d26a, 0x1d26b, 0x1d26c, 0x1d26d, 0x1d26e, 0x1d26f, 0x1d270, 0x1d271, 0x1d272,
        0x1d273, 0x1d274, 0x1d275, 0x1d276, 0x1d277, 0x1d278, 0x1d279, 0x1d27a, 0x1d27b, 0x1d27c,
        0x1d27d, 0x1d27e, 0x1d27f, 0x1d280, 0x1d281, 0x1d6a6, 0x1db00, 0x1db01, 0x1db02, 0x1db03,
        0x1db04, 0x1db05, 0x1db06, 0x1db07, 0x1db08, 0x1db09, 0x1db0a, 0x1db0b, 0x1db0c, 0x1db0d,
        0x1db0e, 0x1db0f, 0x1db10, 0x1db11, 0x1db12, 0x1db13, 0x1db14, 0x1db15, 0x1db16, 0x1db17,
        0x1db18, 0x1db19, 0x1db1a, 0x1db1b, 0x1db1c, 0x1f1ae, 0x1f6d9, 0x1f7da, 0x1f7db, 0x1f7f1,
        0x1f7f2, 0x1f7f3, 0x1f7f4, 0x1f7f5, 0x1f7f6, 0x1f7f7, 0x1f7f8, 0x1f7f9, 0x1f7fa, 0x1f7fb,
        0x1f7fc, 0x1f7fd, 0x1f7fe, 0x1f7ff, 0x1fa8b, 0x1fa8c, 0x1fa8d, 0x1facc, 0x1fadd, 0x1faeb,
        0x1faf9, 0x1fafa,
    ];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(points),
    );
}

#[test]
fn unicode_common_script_results_snapshot() {
    let mut rows = String::new();
    for name in ["Script=Common", "Script=Zyyy", "sc=Common", "sc=Zyyy"] {
        for body in [
            format!(r"\p{{{name}}}"),
            format!(r"\P{{{name}}}"),
            format!(r"(?<x>[\p{{{name}}}K])"),
        ] {
            let pattern = JsString::from(body.as_str());
            for flags in ["dug", "diug", "divg", "divy"] {
                for input in ["µΜμ0Σ😀\n", "X\r\n0\u{2028}א", ""] {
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
fn unicode_common_script_captures_context_and_pair_starts() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /^(?<x>([\p{{sc=Zyyy}}K]))$/dim{mode}g,
                    m = r.exec('A\r\n0\u2028');
                m.index === 3 && m[1] === '0' && m[2] === '0' && m.indices.groups.x === m.indices[1] && m
                    .indices[2][1] === 4 && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /(?<__proto__>\p{{Script=Common}})/d{mode}y;
                r.lastIndex = 1;
                let m = r.exec('😀A');
                m.index === 0 && m[1] === '😀' && m.indices[1][1] === 2 && r.lastIndex === 2 && Object
                    .getPrototypeOf(m.groups) === null && m.indices.groups.__proto__ === m.indices[1]
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /\P{{sc=Common}}/d{mode}g;
                r.lastIndex = 1;
                let m = r.exec('😀\uD800');
                m.index === 2 && m[0] === '\uD800' && r.lastIndex === 3
            "#
        ));
        assert_true(&format!(
            r"let r=/\P{{Script=Zyyy}}/{mode}y;r.lastIndex=1;r.exec('😀\uD800')===null&&r.lastIndex===0"
        ));
    }
}

#[test]
fn unicode_common_script_consumers_preserve_original_text() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let a = [...'0😀A1'.matchAll(/(?<x>\P{{sc=Common}})/d{mode}g)];
                a.length === 1 && a[0][1] === 'A' && a[0].index === 3 && a[0].indices[1][1] === 4
            "#
        ));
        assert_true(&format!(
            r"'01A'.replace(/(?<x>\p{{sc=Zyyy}})/{mode}g,'<$1:$<x>>')==='<0:0><1:1>A'"
        ));
        assert_true(&format!(
            r#"
                'A01A'.split(/(\p{{Script=Common}})/{mode}).join('|') === 'A|0||1|A' && 'Aא0'.search(
                    /\p{{sc=Zyyy}}/{mode}) === 2 && '01A'.match(
                    /\p{{Script=Zyyy}}/{mode}g).join('') === '01'
            "#
        ));
        assert_true(&format!(
            r#"
                let t = '',
                    x = '01A0'.replace(/(\p{{sc=Common}})/{mode}g, (m, c, p) => {{
                        t += p;
                        return '_'
                    }});
                x === '__A_' && t === '013'
            "#
        ));
    }
}

#[test]
fn unicode_common_script_clones_coercions_and_strict_writes() {
    assert_true(
        r#"
            let r = /^(?<x>\p{sc=Zyyy})$/dmu,
                c = new RegExp(r, 'divy');
            c.source === '^(?<x>\\p{sc=Zyyy})$' && c.unicodeSets && !c.unicode && !c.multiline && c.exec(
                '0').groups.x === '0' && c.lastIndex === 1
        "#,
    );
    assert_true(
        r#"
            let t = '',
                r = /\p{Script=Common}/uy;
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
            let r = /\p{sc=Common}/vy;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('0')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /\P{Script=Zyyy}/vy;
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
fn unicode_common_script_opted_work_and_remaining_sets() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval("let r=/\\p{Script=Common}/ug,marker=0,text='A'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
    assert_true(r"/\p{Script_Extensions=Common}/u.exec('A')===null");
    assert_true(r"/[\p{sc=Zyyy}&&A]/v.exec('A')===null");
    assert_true(r"/[\p{sc=Zyyy}--A]/v.exec('A')===null");
    assert_true(
        r#"
            let s = String.fromCodePoint(0x0),
                m = /[\p{sc=Zyyy}--A]/v.exec(s);
            m !== null && m.length === 1 && m[0] === s && m.index === 0 && m.input === s
        "#,
    );
    for source in [
        r"/\p{sc=Zyyy}+b/u.exec('AA')",
        r"/\p{sc=Zyyy}A/v.exec('AA')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}

#[test]
fn unicode_common_script_repetitions_retain_last_capture_and_outside_words() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /\B(?<x>\p{{sc=Zyyy}})+\B/d{mode}g,
                    m = r.exec('א😀😀😀א');
                m.index === 1 && m[0] === '😀😀😀' && m.groups.x === '😀' && m.indices.groups.x[0] === 5 && m
                    .indices.groups.x[1] === 7 && r.lastIndex === 7
            "#
        ));
    }
}

#[test]
fn unicode_common_script_direct_eval_preserves_surrounding_execution() {
    assert_true(
        r#"
            let marker = 0,
                result;
            try {
                result = eval("marker=1; /\\p{Script=Common}/u.test('0');")
            } catch {
                marker = 2
            } finally {
                marker = 3
            }
            marker === 3 && result === true
        "#,
    );
}
