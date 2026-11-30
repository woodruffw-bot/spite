//! Exact Arabic Script aliases, complements, consumers, and Unicode 18 changes.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;
use crate::common::regexp_properties::{Membership, assert_property_membership};

#[test]
fn unicode_arabic_script_aliases_complements_and_fold_modes() {
    let properties = &["Script=Arab", "Script=Arabic", "sc=Arab", "sc=Arabic"];
    let points = &[
        0x0, 0xa, 0x20, 0x41, 0x61, 0xb5, 0x345, 0x378, 0x3a3, 0x401, 0x600, 0x621, 0x627, 0x64a,
        0x650, 0x6ff, 0x750, 0x8ff, 0x10ec2, 0x2000, 0xd800, 0xdc00, 0xe000, 0xfdd0, 0x1ee00,
        0x1eeff, 0x1f600, 0x10ffff,
    ];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(&[
            0x600, 0x621, 0x627, 0x64a, 0x6ff, 0x750, 0x8ff, 0x10ec2, 0x1ee00,
        ]),
    );
}

#[test]
fn unicode_arabic_script_unicode18_additions() {
    let properties = &["sc=Arab"];
    let points = &[
        0x10ec9, 0x10eca, 0x10ecb, 0x10ecc, 0x10ecd, 0x10ece, 0x10ecf, 0x10ed9, 0x10eda, 0x10edb,
        0x10edc, 0x10edd, 0x10ede, 0x10edf, 0x10ee0, 0x10ee1, 0x10ee2, 0x10ee3, 0x10ee4, 0x10ee5,
        0x10ee6, 0x10ee7, 0x10ee8, 0x10ee9, 0x10eea, 0x10eeb, 0x10eec, 0x10eed, 0x10eee, 0x10ef0,
        0x10ef1, 0x10ef2, 0x10ef3, 0x10ef4, 0x10ef5, 0x10ef6, 0x10ef7, 0x10ef8, 0x10ef9,
    ];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(points),
    );
}

#[test]
fn unicode_arabic_script_results_snapshot() {
    let mut rows = String::new();
    for name in ["Script=Arabic", "Script=Arab", "sc=Arabic", "sc=Arab"] {
        for body in [
            format!(r"\p{{{name}}}"),
            format!(r"\P{{{name}}}"),
            format!(r"(?<x>[\p{{{name}}}K])"),
        ] {
            let pattern = JsString::from(body.as_str());
            for flags in ["dug", "diug", "divg", "divy"] {
                for input in ["ءايµΣ😀\u{378}\n", "X\r\nء\u{2028}𞸀", ""] {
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
fn unicode_arabic_script_captures_context_and_pair_starts() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /^(?<x>([\p{{sc=Arab}}K]))$/dim{mode}g,
                    m = r.exec('A\r\nء\u2028');
                m.index === 3 && m[1] === 'ء' && m[2] === 'ء' && m.indices.groups.x === m.indices[1] && m
                    .indices[2][1] === 4 && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /(?<__proto__>\p{{Script=Arabic}})/d{mode}y;
                r.lastIndex = 1;
                let m = r.exec('𞸀A');
                m.index === 0 && m[1] === '𞸀' && m.indices[1][1] === 2 && r.lastIndex === 2 && Object
                    .getPrototypeOf(m.groups) === null && m.indices.groups.__proto__ === m.indices[1]
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /\P{{sc=Arabic}}/d{mode}g;
                r.lastIndex = 1;
                let m = r.exec('𞸀\uD800');
                m.index === 2 && m[0] === '\uD800' && r.lastIndex === 3
            "#
        ));
        assert_true(&format!(
            r"let r=/\P{{Script=Arab}}/{mode}y;r.lastIndex=1;r.exec('𞸀\uD800')===null&&r.lastIndex===0"
        ));
    }
}

#[test]
fn unicode_arabic_script_consumers_preserve_original_text() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let a = [...'ا😀Aب'.matchAll(/(?<x>\P{{sc=Arabic}})/d{mode}g)];
                a.length === 2 && a[0][1] === '😀' && a[0].index === 1 && a[0].indices[1][1] === 3 && a[1][
                    1
                ] === 'A' && a[1].index === 3
            "#
        ));
        assert_true(&format!(
            r"'ابA'.replace(/(?<x>\p{{sc=Arab}})/{mode}g,'<$1:$<x>>')==='<ا:ا><ب:ب>A'"
        ));
        assert_true(&format!(
            r#"
                'AابA'.split(/(\p{{Script=Arabic}})/{mode}).join('|') === 'A|ا||ب|A' && 'A😀ا'.search(
                    /\p{{sc=Arab}}/{mode}) === 3 && 'ابA'.match(
                    /\p{{Script=Arab}}/{mode}g).join('') === 'اب'
            "#
        ));
        assert_true(&format!(
            r#"
                let t = '',
                    x = 'ابAا'.replace(/(\p{{sc=Arabic}})/{mode}g, (m, c, p) => {{
                        t += p;
                        return '_'
                    }});
                x === '__A_' && t === '013'
            "#
        ));
    }
}

#[test]
fn unicode_arabic_script_clones_coercions_and_strict_writes() {
    assert_true(
        r#"
            let r = /^(?<x>\p{sc=Arab})$/dmu,
                c = new RegExp(r, 'divy');
            c.source === '^(?<x>\\p{sc=Arab})$' && c.unicodeSets && !c.unicode && !c.multiline && c.exec(
                'ا').groups.x === 'ا' && c.lastIndex === 1
        "#,
    );
    assert_true(
        r#"
            let t = '',
                r = /\p{Script=Arabic}/uy;
            r.lastIndex = {
                valueOf() {
                    t += 'i';
                    return 1
                }
            };
            let m = r.exec({
                toString() {
                    t += 's';
                    return '𞸀'
                }
            });
            t === 'si' && m[0] === '𞸀' && m.index === 0 && r.lastIndex === 2
        "#,
    );
    assert_true(
        r#"
            let r = /\p{sc=Arabic}/vy;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('ا')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /\P{Script=Arab}/vy;
            r.lastIndex = 1;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('𞸀\uD800')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 1
        "#,
    );
}

#[test]
fn unicode_arabic_script_opted_work_and_remaining_sets() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval("let r=/\\p{Script=Arabic}/ug,marker=0,text='A'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
    assert_true(r"/\p{Script_Extensions=Arabic}/u.exec('A')===null");
    assert_true(r"/[\p{sc=Arab}&&A]/v.exec('A')===null");
    assert_true(r"/[\p{sc=Arab}--A]/v.exec('A')===null");
    assert_true(
        r#"
            let s = String.fromCodePoint(0x600),
                m = /[\p{sc=Arab}--A]/v.exec(s);
            m !== null && m.length === 1 && m[0] === s && m.index === 0 && m.input === s
        "#,
    );
    for source in [
        r"/\p{sc=Arab}+b/u.exec('AA')",
        r"/\p{sc=Arab}A/v.exec('AA')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}

#[test]
fn unicode_arabic_script_repetitions_retain_last_capture_and_outside_words() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /\B(?<x>\p{{sc=Arab}})+\B/d{mode}g,
                    m = r.exec('µ𞸀𞸀𞸀µ');
                m.index === 1 && m[0] === '𞸀𞸀𞸀' && m.groups.x === '𞸀' && m.indices.groups.x[0] === 5 && m
                    .indices.groups.x[1] === 7 && r.lastIndex === 7
            "#
        ));
    }
}

#[test]
fn unicode_arabic_script_direct_eval_preserves_surrounding_execution() {
    assert_true(
        r#"
            let marker = 0,
                result;
            try {
                result = eval("marker=1; /\\p{Script=Arabic}/u.test('ا');")
            } catch {
                marker = 2
            } finally {
                marker = 3
            }
            marker === 3 && result === true
        "#,
    );
}
