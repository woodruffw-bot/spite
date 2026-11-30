//! Exact Greek Script aliases, complements, consumers, and Unicode 18 changes.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;
use crate::common::regexp_properties::{Membership, assert_property_membership};

#[test]
fn unicode_greek_script_aliases_complements_and_fold_modes() {
    let properties = &["Script=Grek", "Script=Greek", "sc=Grek", "sc=Greek"];
    let points = &[
        0x0, 0xa, 0x20, 0x41, 0x61, 0xb5, 0x345, 0x370, 0x371, 0x378, 0x3b9, 0x3bc, 0x3a3, 0x3c2,
        0x3c3, 0x1f80, 0x1f88, 0x1fbe, 0x2000, 0x2126, 0x212a, 0xd800, 0xdc00, 0xe000, 0xfdd0,
        0x10140, 0x1f600, 0x10ffff,
    ];
    assert_property_membership(
        properties,
        &["u", "v"],
        points,
        Membership::complementary(&[
            0x370, 0x371, 0x3b9, 0x3bc, 0x3a3, 0x3c2, 0x3c3, 0x1f80, 0x1f88, 0x1fbe, 0x2126,
            0x10140,
        ]),
    );
    assert_property_membership(
        properties,
        &["ui"],
        points,
        Membership {
            matches: &[
                0xb5, 0x345, 0x370, 0x371, 0x3b9, 0x3bc, 0x3a3, 0x3c2, 0x3c3, 0x1f80, 0x1f88,
                0x1fbe, 0x2126, 0x10140,
            ],
            complement_misses: &[
                0x370, 0x371, 0x3a3, 0x3c2, 0x3c3, 0x1f80, 0x1f88, 0x2126, 0x10140,
            ],
        },
    );
    assert_property_membership(
        properties,
        &["vi"],
        points,
        Membership::complementary(&[
            0xb5, 0x345, 0x370, 0x371, 0x3b9, 0x3bc, 0x3a3, 0x3c2, 0x3c3, 0x1f80, 0x1f88, 0x1fbe,
            0x2126, 0x10140,
        ]),
    );
    assert_true(r"/\p{Script=Greek}/v.exec('𠮷')===null");
    assert_true(r"/[\p{Script=Greek}]/v.exec('𠮷')===null");
}

#[test]
fn unicode_greek_script_unicode18_additions() {
    let properties = &["sc=Grek"];
    let points = &[0x1dff3, 0x1dff4];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(points),
    );
}

#[test]
fn unicode_greek_script_results_snapshot() {
    let mut rows = String::new();
    for name in ["Script=Greek", "Script=Grek", "sc=Greek", "sc=Grek"] {
        for body in [
            format!(r"\p{{{name}}}"),
            format!(r"\P{{{name}}}"),
            format!(r"(?<x>[\p{{{name}}}K])"),
        ] {
            let pattern = JsString::from(body.as_str());
            for flags in ["dug", "diug", "divg", "divy"] {
                for input in ["µͅιμΣς😀\u{378}\n", "X\r\nA\u{2028}𐅀", ""] {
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
fn unicode_greek_script_captures_context_and_pair_starts() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /^(?<x>([\p{{sc=Grek}}K]))$/dim{mode}g,
                    m = r.exec('A\r\nΣ\u2028');
                m.index === 3 && m[1] === 'Σ' && m[2] === 'Σ' && m.indices.groups.x === m.indices[1] && m
                    .indices[2][1] === 4 && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /(?<__proto__>\p{{Script=Greek}})/d{mode}y;
                r.lastIndex = 1;
                let m = r.exec('𐅀A');
                m.index === 0 && m[1] === '𐅀' && m.indices[1][1] === 2 && r.lastIndex === 2 && Object
                    .getPrototypeOf(m.groups) === null && m.indices.groups.__proto__ === m.indices[1]
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /\P{{sc=Greek}}/d{mode}g;
                r.lastIndex = 1;
                let m = r.exec('𐅀\uD800');
                m.index === 2 && m[0] === '\uD800' && r.lastIndex === 3
            "#
        ));
        assert_true(&format!(
            r"let r=/\P{{Script=Grek}}/{mode}y;r.lastIndex=1;r.exec('𐅀\uD800')===null&&r.lastIndex===0"
        ));
    }
}

#[test]
fn unicode_greek_script_consumers_preserve_original_text() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let a = [...'Α😀AΒ'.matchAll(/(?<x>\P{{sc=Greek}})/d{mode}g)];
                a.length === 2 && a[0][1] === '😀' && a[0].index === 1 && a[0].indices[1][1] === 3 && a[1][
                    1
                ] === 'A' && a[1].index === 3
            "#
        ));
        assert_true(&format!(
            r"'ΑΒA'.replace(/(?<x>\p{{sc=Grek}})/{mode}g,'<$1:$<x>>')==='<Α:Α><Β:Β>A'"
        ));
        assert_true(&format!(
            r#"
                'AΑΒA'.split(/(\p{{Script=Greek}})/{mode}).join('|') === 'A|Α||Β|A' && 'A😀Α'.search(
                    /\p{{sc=Grek}}/{mode}) === 3 && 'ΑΒA'.match(
                    /\p{{Script=Grek}}/{mode}g).join('') === 'ΑΒ'
            "#
        ));
        assert_true(&format!(
            r#"
                let t = '',
                    x = 'ΑΒAΑ'.replace(/(\p{{sc=Greek}})/{mode}g, (m, c, p) => {{
                        t += p;
                        return '_'
                    }});
                x === '__A_' && t === '013'
            "#
        ));
    }
}

#[test]
fn unicode_greek_script_clones_coercions_and_strict_writes() {
    assert_true(
        r#"
            let r = /^(?<x>\p{sc=Grek})$/dmu,
                c = new RegExp(r, 'divy');
            c.source === '^(?<x>\\p{sc=Grek})$' && c.unicodeSets && !c.unicode && !c.multiline && c.exec(
                'α').groups.x === 'α' && c.lastIndex === 1
        "#,
    );
    assert_true(
        r#"
            let t = '',
                r = /\p{Script=Greek}/uy;
            r.lastIndex = {
                valueOf() {
                    t += 'i';
                    return 1
                }
            };
            let m = r.exec({
                toString() {
                    t += 's';
                    return '𐅀'
                }
            });
            t === 'si' && m[0] === '𐅀' && m.index === 0 && r.lastIndex === 2
        "#,
    );
    assert_true(
        r#"
            let r = /\p{sc=Greek}/vy;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('Α')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /\P{Script=Grek}/vy;
            r.lastIndex = 1;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('𐅀\uD800')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 1
        "#,
    );
}

#[test]
fn unicode_greek_script_opted_work_and_remaining_sets() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval("let r=/\\p{Script=Greek}/ug,marker=0,text='A'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
    assert_true(r"/\p{Script_Extensions=Greek}/u.exec('A')===null");
    assert_true(r"/[\p{sc=Grek}&&A]/v.exec('A')===null");
    assert_true(r"/[\p{sc=Grek}--A]/v.exec('A')===null");
    assert_true(
        r#"
            let s = String.fromCodePoint(0x370),
                m = /[\p{sc=Grek}--A]/v.exec(s);
            m !== null && m.length === 1 && m[0] === s && m.index === 0 && m.input === s
        "#,
    );
    for source in [
        r"/\p{sc=Grek}+b/u.exec('AA')",
        r"/\p{sc=Grek}A/v.exec('AA')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}

#[test]
fn unicode_greek_script_repetitions_retain_last_capture_and_outside_words() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /\B(?<x>\p{{sc=Grek}})+\B/d{mode}g,
                    m = r.exec('µ𐅀𐅀𐅀µ');
                m.index === 1 && m[0] === '𐅀𐅀𐅀' && m.groups.x === '𐅀' && m.indices.groups.x[0] === 5 && m
                    .indices.groups.x[1] === 7 && r.lastIndex === 7
            "#
        ));
    }
}

#[test]
fn unicode_greek_script_direct_eval_preserves_surrounding_execution() {
    assert_true(
        r#"
            let marker = 0,
                result;
            try {
                result = eval("marker=1; /\\p{Script=Greek}/u.test('α');")
            } catch {
                marker = 2
            } finally {
                marker = 3
            }
            marker === 3 && result === true
        "#,
    );
}
