//! Exact Hebrew Script aliases, complements, consumers, and Unicode 18 changes.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;
use crate::common::regexp_properties::{Membership, assert_property_membership};

#[test]
fn unicode_hebrew_script_aliases_complements_and_fold_modes() {
    let properties = &["Script=Hebr", "Script=Hebrew", "sc=Hebr", "sc=Hebrew"];
    let points = &[
        0x0, 0xa, 0x20, 0x41, 0x61, 0xb5, 0x345, 0x378, 0x3a3, 0x401, 0x591, 0x5bd, 0x5be, 0x5c0,
        0x5c7, 0x5d0, 0x5d1, 0x5ea, 0x5f0, 0x5f4, 0xfb1d, 0xfb1e, 0xfb4f, 0xd800, 0xdc00, 0x1ee00,
        0x1f600, 0x10ffff,
    ];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(&[
            0x591, 0x5bd, 0x5be, 0x5c0, 0x5c7, 0x5d0, 0x5d1, 0x5ea, 0x5f0, 0x5f4, 0xfb1d, 0xfb1e,
            0xfb4f,
        ]),
    );
}

#[test]
fn unicode_hebrew_script_unicode18_additions() {
    let properties = &["sc=Hebr"];
    let points = &[0x5c8, 0x5c9];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(points),
    );
}

#[test]
fn unicode_hebrew_script_results_snapshot() {
    let mut rows = String::new();
    for name in ["Script=Hebrew", "Script=Hebr", "sc=Hebrew", "sc=Hebr"] {
        for body in [
            format!(r"\p{{{name}}}"),
            format!(r"\P{{{name}}}"),
            format!(r"(?<x>[\p{{{name}}}K])"),
        ] {
            let pattern = JsString::from(body.as_str());
            for flags in ["dug", "diug", "divg", "divy"] {
                for input in ["אָיִµΣ😀\u{378}\n", "X\r\nא\u{2028}א", ""] {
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
fn unicode_hebrew_script_captures_context_and_pair_starts() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /^(?<x>([\p{{sc=Hebr}}K]))$/dim{mode}g,
                    m = r.exec('A\r\nא\u2028');
                m.index === 3 && m[1] === 'א' && m[2] === 'א' && m.indices.groups.x === m.indices[1] && m
                    .indices[2][1] === 4 && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /(?<__proto__>\P{{Script=Hebrew}})/d{mode}y;
                r.lastIndex = 1;
                let m = r.exec('😀A');
                m.index === 0 && m[1] === '😀' && m.indices[1][1] === 2 && r.lastIndex === 2 && Object
                    .getPrototypeOf(m.groups) === null && m.indices.groups.__proto__ === m.indices[1]
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /\p{{sc=Hebrew}}/d{mode}g;
                r.lastIndex = 1;
                let m = r.exec('😀\uD800א');
                m.index === 3 && m[0] === 'א' && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r"let r=/\p{{Script=Hebr}}/{mode}y;r.lastIndex=1;r.exec('😀א')===null&&r.lastIndex===0"
        ));
    }
}

#[test]
fn unicode_hebrew_script_consumers_preserve_original_text() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let a = [...'א😀Aב'.matchAll(/(?<x>\P{{sc=Hebrew}})/d{mode}g)];
                a.length === 2 && a[0][1] === '😀' && a[0].index === 1 && a[0].indices[1][1] === 3 && a[1][
                    1
                ] === 'A' && a[1].index === 3
            "#
        ));
        assert_true(&format!(
            r"'אבA'.replace(/(?<x>\p{{sc=Hebr}})/{mode}g,'<$1:$<x>>')==='<א:א><ב:ב>A'"
        ));
        assert_true(&format!(
            r#"
                'AאבA'.split(/(\p{{Script=Hebrew}})/{mode}).join('|') === 'A|א||ב|A' && 'A😀א'.search(
                    /\p{{sc=Hebr}}/{mode}) === 3 && 'אבA'.match(
                    /\p{{Script=Hebr}}/{mode}g).join('') === 'אב'
            "#
        ));
        assert_true(&format!(
            r#"
                let t = '',
                    x = 'אבAא'.replace(/(\p{{sc=Hebrew}})/{mode}g, (m, c, p) => {{
                        t += p;
                        return '_'
                    }});
                x === '__A_' && t === '013'
            "#
        ));
    }
}

#[test]
fn unicode_hebrew_script_clones_coercions_and_strict_writes() {
    assert_true(
        r#"
            let r = /^(?<x>\p{sc=Hebr})$/dmu,
                c = new RegExp(r, 'divy');
            c.source === '^(?<x>\\p{sc=Hebr})$' && c.unicodeSets && !c.unicode && !c.multiline && c.exec(
                'א').groups.x === 'א' && c.lastIndex === 1
        "#,
    );
    assert_true(
        r#"
            let t = '',
                r = /\P{Script=Hebrew}/uy;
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
            let r = /\p{sc=Hebrew}/vy;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('א')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /\P{Script=Hebr}/vy;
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
fn unicode_hebrew_script_opted_work_and_remaining_sets() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval("let r=/\\p{Script=Hebrew}/ug,marker=0,text='A'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
    assert_true(r"/\p{Script_Extensions=Hebrew}/u.exec('A')===null");
    assert_true(r"/[\p{sc=Hebr}&&A]/v.exec('A')===null");
    assert_true(r"/[\p{sc=Hebr}--A]/v.exec('A')===null");
    assert_true(
        r#"
            let s = String.fromCodePoint(0x591),
                m = /[\p{sc=Hebr}--A]/v.exec(s);
            m !== null && m.length === 1 && m[0] === s && m.index === 0 && m.input === s
        "#,
    );
    for source in [
        r"/\p{sc=Hebr}+b/u.exec('AA')",
        r"/\p{sc=Hebr}A/v.exec('AA')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}

#[test]
fn unicode_hebrew_script_repetitions_retain_last_capture_and_outside_words() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /\B(?<x>\p{{sc=Hebr}})+\B/d{mode}g,
                    m = r.exec('µאאאµ');
                m.index === 1 && m[0] === 'אאא' && m.groups.x === 'א' && m.indices.groups.x[0] === 3 && m
                    .indices.groups.x[1] === 4 && r.lastIndex === 4
            "#
        ));
    }
}

#[test]
fn unicode_hebrew_script_direct_eval_preserves_surrounding_execution() {
    assert_true(
        r#"
            let marker = 0,
                result;
            try {
                result = eval("marker=1; /\\p{Script=Hebrew}/u.test('א');")
            } catch {
                marker = 2
            } finally {
                marker = 3
            }
            marker === 3 && result === true
        "#,
    );
}
