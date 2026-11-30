//! Exact Gurmukhi Script aliases, complements, consumers, and Unicode 18 membership.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;
use crate::common::regexp_properties::{Membership, assert_property_membership};

#[test]
fn unicode_gurmukhi_script_aliases_complements_and_fold_modes() {
    let properties = &["Script=Gurmukhi", "Script=Guru", "sc=Gurmukhi", "sc=Guru"];
    let points = &[
        0x0, 0xa, 0x20, 0x41, 0x61, 0xb5, 0x300, 0xa15, 0xa16, 0xa01, 0xa51, 0x964, 0xa70, 0xa00,
        0xa80, 0x5d0, 0x200d, 0xd800, 0xdc00, 0xe000, 0xfdd0, 0x11b00, 0x11b09, 0x1f600, 0x10ffff,
    ];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(&[0xa15, 0xa16, 0xa01, 0xa51, 0xa70]),
    );
}

#[test]
fn unicode_gurmukhi_script_results_snapshot() {
    let mut rows = String::new();
    for name in ["Script=Gurmukhi", "Script=Guru", "sc=Gurmukhi", "sc=Guru"] {
        for body in [
            format!(r"\p{{{name}}}"),
            format!(r"\P{{{name}}}"),
            format!(r"(?<x>[\p{{{name}}}K])"),
        ] {
            let pattern = JsString::from(body.as_str());
            for flags in ["dug", "diug", "divg", "divy"] {
                for input in ["ਕਖΣ😀𑬀\n", "X\r\nਕ\u{2028}א", ""] {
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
fn unicode_gurmukhi_script_captures_context_and_pair_starts() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /^(?<x>([\p{{sc=Guru}}K]))$/dim{mode}g,
                    m = r.exec('A\r\nਕ\u2028');
                m.index === 3 && m[1] === 'ਕ' && m[2] === 'ਕ' && m.indices.groups.x === m.indices[1] && m
                    .indices[2][1] === 4 && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /(?<__proto__>\P{{Script=Gurmukhi}})/d{mode}y;
                r.lastIndex = 1;
                let m = r.exec('😀ਕ');
                m.index === 0 && m[1] === '😀' && m.indices[1][1] === 2 && r.lastIndex === 2 && Object
                    .getPrototypeOf(m.groups) === null && m.indices.groups.__proto__ === m.indices[1]
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /\p{{sc=Gurmukhi}}/d{mode}g;
                r.lastIndex = 1;
                let m = r.exec('😀ਕ');
                m.index === 2 && m[0] === 'ਕ' && r.lastIndex === 3
            "#
        ));
        assert_true(&format!(
            r"let r=/\p{{Script=Guru}}/{mode}y;r.lastIndex=1;r.exec('😀ਕ')===null&&r.lastIndex===0"
        ));
    }
}

#[test]
fn unicode_gurmukhi_script_consumers_preserve_original_text() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let a = [...'ਕ😀Aਖ'.matchAll(/(?<x>\P{{sc=Gurmukhi}})/d{mode}g)];
                a.length === 2 && a[0][1] === '😀' && a[0].index === 1 && a[0].indices[1][1] === 3 && a[1][
                    1
                ] === 'A' && a[1].index === 3
            "#
        ));
        assert_true(&format!(
            r"'ਕਖA'.replace(/(?<x>\p{{sc=Guru}})/{mode}g,'<$1:$<x>>')==='<ਕ:ਕ><ਖ:ਖ>A'"
        ));
        assert_true(&format!(
            r#"
                'AਕਖA'.split(/(\p{{Script=Gurmukhi}})/{mode}).join('|') === 'A|ਕ||ਖ|A' && 'A😀ਕ'
                    .search(/\p{{sc=Guru}}/{mode}) === 3 && 'ਕਖA'.match(
                        /\p{{Script=Guru}}/{mode}g).join('') === 'ਕਖ'
            "#
        ));
        assert_true(&format!(
            r#"
                let t = '',
                    x = 'ਕਖAਕ'.replace(/(\p{{sc=Gurmukhi}})/{mode}g, (m, c, p) => {{
                        t += p;
                        return '_'
                    }});
                x === '__A_' && t === '013'
            "#
        ));
    }
}

#[test]
fn unicode_gurmukhi_script_clones_coercions_and_strict_writes() {
    assert_true(
        r#"
            let r = /^(?<x>\p{sc=Guru})$/dmu,
                c = new RegExp(r, 'divy');
            c.source === '^(?<x>\\p{sc=Guru})$' && c.unicodeSets && !c.unicode && !c.multiline && c.exec(
                'ਕ').groups.x === 'ਕ' && c.lastIndex === 1
        "#,
    );
    assert_true(
        r#"
            let t = '',
                r = /\P{Script=Gurmukhi}/uy;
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
            let r = /\p{sc=Gurmukhi}/vy;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('ਕ')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /\P{Script=Guru}/vy;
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
fn unicode_gurmukhi_script_opted_work_and_remaining_sets() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval("let r=/\\p{Script=Gurmukhi}/ug,marker=0,text='A'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
    assert_true(r"/\p{Script_Extensions=Gurmukhi}/u.exec('A')===null");
    assert_true(r"/[\p{sc=Guru}&&A]/v.exec('A')===null");
    assert_true(r"/[\p{sc=Guru}--A]/v.exec('A')===null");
    assert_true(
        r#"
            let s = String.fromCodePoint(0xa15),
                m = /[\p{sc=Guru}--A]/v.exec(s);
            m !== null && m.length === 1 && m[0] === s && m.index === 0 && m.input === s
        "#,
    );
    for source in [
        r"/\p{sc=Guru}+b/u.exec('AA')",
        r"/\p{sc=Guru}A/v.exec('AA')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}

#[test]
fn unicode_gurmukhi_script_repetitions_retain_last_capture_and_outside_words() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /\B(?<x>\p{{sc=Guru}})+\B/d{mode}g,
                    m = r.exec('µਕਕਕµ');
                m.index === 1 && m[0] === 'ਕਕਕ' && m.groups.x === 'ਕ' && m.indices.groups.x[0] === 3 && m
                    .indices.groups.x[1] === 4 && r.lastIndex === 4
            "#
        ));
    }
}

#[test]
fn unicode_gurmukhi_script_direct_eval_preserves_surrounding_execution() {
    assert_true(
        r#"
            let marker = 0,
                result;
            try {
                result = eval("marker=1; /\\p{Script=Gurmukhi}/u.test('ਕ');")
            } catch {
                marker = 2
            } finally {
                marker = 3
            }
            marker === 3 && result === true
        "#,
    );
}
