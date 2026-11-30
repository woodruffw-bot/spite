//! Exact Latin Script aliases, complements, consumers, and Unicode 18 changes.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;
use crate::common::regexp_properties::{Membership, assert_property_membership};

#[test]
fn unicode_latin_script_aliases_complements_and_fold_modes() {
    let properties = &["Script=Latn", "Script=Latin", "sc=Latn", "sc=Latin"];
    let points = &[
        0x0, 0xa, 0x20, 0x41, 0x61, 0x4b, 0x6b, 0xaa, 0xba, 0xb5, 0xdf, 0x130, 0x131, 0x178, 0x17f,
        0x345, 0x378, 0x3b9, 0x1e9e, 0x2000, 0x212a, 0xd800, 0xdc00, 0xe000, 0xfdd0, 0x10780,
        0x1f600, 0x10ffff,
    ];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(&[
            0x41, 0x61, 0x4b, 0x6b, 0xaa, 0xba, 0xdf, 0x130, 0x131, 0x178, 0x17f, 0x1e9e, 0x212a,
            0x10780,
        ]),
    );
}

#[test]
fn unicode_latin_script_unicode18_additions() {
    let properties = &["sc=Latn"];
    let points = &[
        0x209d, 0x209e, 0x209f, 0xa7dd, 0xa7e2, 0xab6c, 0xab6d, 0x107bb, 0x107bc, 0x107bd, 0x107be,
        0x107bf, 0x1df1f, 0x1df20, 0x1df21, 0x1df22, 0x1df23, 0x1df24, 0x1df2b, 0x1df2c, 0x1df2d,
        0x1df2e, 0x1df2f, 0x1df30, 0x1df31, 0x1df32, 0x1df33, 0x1df34, 0x1df35, 0x1df36, 0x1df37,
        0x1df38, 0x1df39, 0x1df3a, 0x1df3b, 0x1df3c, 0x1df3d, 0x1df3e, 0x1df3f, 0x1df40, 0x1df41,
        0x1df42, 0x1df43, 0x1df44, 0x1df45, 0x1df46, 0x1df47, 0x1df48, 0x1df49, 0x1df4a, 0x1df4b,
        0x1df4c, 0x1df4d, 0x1df4e, 0x1df4f, 0x1df50, 0x1df51, 0x1df52, 0x1df53, 0x1df54, 0x1df55,
        0x1df56, 0x1df57, 0x1df58, 0x1df59, 0x1df5a, 0x1df5b, 0x1df5c, 0x1df5d, 0x1df5e, 0x1df5f,
        0x1df60, 0x1df61, 0x1df62, 0x1df63, 0x1df64, 0x1df65, 0x1df66, 0x1df67, 0x1df68, 0x1df69,
        0x1df6a, 0x1df6b, 0x1df6c, 0x1df6d, 0x1df6e, 0x1df6f, 0x1df70, 0x1df71, 0x1df72, 0x1df73,
        0x1df74, 0x1df75, 0x1df76, 0x1df77, 0x1df78, 0x1df79, 0x1df7a, 0x1df7b, 0x1df7c, 0x1df7d,
        0x1df7e, 0x1df7f, 0x1df80, 0x1df81, 0x1df90, 0x1df91, 0x1df92, 0x1df93, 0x1df94, 0x1df95,
        0x1df96, 0x1dfcd, 0x1dfce, 0x1dfcf, 0x1dfd0, 0x1dfd1, 0x1dfd2, 0x1dfd3, 0x1dfd4, 0x1dfd5,
        0x1dfd6, 0x1dfd7, 0x1dfd8, 0x1dfd9, 0x1dfda, 0x1dfdb, 0x1dfdc, 0x1dfdd, 0x1dfde, 0x1dfdf,
        0x1dfe0, 0x1dfe1, 0x1dfe2, 0x1dfe3, 0x1dfe4, 0x1dfe5, 0x1dfe6, 0x1dfe7, 0x1dfe8, 0x1dfe9,
        0x1dfea, 0x1dfeb, 0x1dfec, 0x1dfed, 0x1dfee, 0x1dfef, 0x1dff0, 0x1dff1, 0x1dff2, 0x1dff5,
        0x1dff6, 0x1dff7, 0x1dff8, 0x1dff9, 0x1dffa, 0x1dffb, 0x1dffc, 0x1dffd, 0x1dffe, 0x1dfff,
    ];
    assert_property_membership(
        properties,
        &["u", "ui", "v", "vi"],
        points,
        Membership::complementary(points),
    );
}

#[test]
fn unicode_latin_script_results_snapshot() {
    let mut rows = String::new();
    for name in ["Script=Latin", "Script=Latn", "sc=Latin", "sc=Latn"] {
        for body in [
            format!(r"\p{{{name}}}"),
            format!(r"\P{{{name}}}"),
            format!(r"(?<x>[\p{{{name}}}K])"),
        ] {
            let pattern = JsString::from(body.as_str());
            for flags in ["dug", "diug", "divg", "divy"] {
                for input in ["KaμΣς😀\u{378}\n", "X\r\nA\u{2028}𐞀", ""] {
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
fn unicode_latin_script_captures_context_and_pair_starts() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /^(?<x>([\p{{sc=Latn}}K]))$/dim{mode}g,
                    m = r.exec('μ\r\nK\u2028');
                m.index === 3 && m[1] === 'K' && m[2] === 'K' && m.indices.groups.x === m.indices[1] && m
                    .indices[2][1] === 4 && r.lastIndex === 4
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /(?<__proto__>\p{{Script=Latin}})/d{mode}y;
                r.lastIndex = 1;
                let m = r.exec('𐞀A');
                m.index === 0 && m[1] === '𐞀' && m.indices[1][1] === 2 && r.lastIndex === 2 && Object
                    .getPrototypeOf(m.groups) === null && m.indices.groups.__proto__ === m.indices[1]
            "#
        ));
        assert_true(&format!(
            r#"
                let r = /\P{{sc=Latin}}/d{mode}g;
                r.lastIndex = 1;
                let m = r.exec('𐞀\uD800');
                m.index === 2 && m[0] === '\uD800' && r.lastIndex === 3
            "#
        ));
        assert_true(&format!(
            r"let r=/\P{{Script=Latn}}/{mode}y;r.lastIndex=1;r.exec('𐞀\uD800')===null&&r.lastIndex===0"
        ));
    }
}

#[test]
fn unicode_latin_script_consumers_preserve_original_text() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let a = [...'A😀μB'.matchAll(/(?<x>\P{{sc=Latin}})/d{mode}g)];
                a.length === 2 && a[0][1] === '😀' && a[0].index === 1 && a[0].indices[1][1] === 3 && a[1][
                    1
                ] === 'μ' && a[1].index === 3
            "#
        ));
        assert_true(&format!(
            r"'ABμ'.replace(/(?<x>\p{{sc=Latn}})/{mode}g,'<$1:$<x>>')==='<A:A><B:B>μ'"
        ));
        assert_true(&format!(
            r#"
                'μABμ'.split(/(\p{{Script=Latin}})/{mode}).join('|') === 'μ|A||B|μ' && 'μ😀A'.search(
                    /\p{{sc=Latn}}/{mode}) === 3 && 'ABμ'.match(
                    /\p{{Script=Latn}}/{mode}g).join('') === 'AB'
            "#
        ));
        assert_true(&format!(
            r#"
                let t = '',
                    x = 'ABμA'.replace(/(\p{{sc=Latin}})/{mode}g, (m, c, p) => {{
                        t += p;
                        return '_'
                    }});
                x === '__μ_' && t === '013'
            "#
        ));
    }
}

#[test]
fn unicode_latin_script_clones_coercions_and_strict_writes() {
    assert_true(
        r#"
            let r = /^(?<x>\p{sc=Latn})$/dmu,
                c = new RegExp(r, 'divy');
            c.source === '^(?<x>\\p{sc=Latn})$' && c.unicodeSets && !c.unicode && !c.multiline && c.exec(
                'a').groups.x === 'a' && c.lastIndex === 1
        "#,
    );
    assert_true(
        r#"
            let t = '',
                r = /\p{Script=Latin}/uy;
            r.lastIndex = {
                valueOf() {
                    t += 'i';
                    return 1
                }
            };
            let m = r.exec({
                toString() {
                    t += 's';
                    return '𐞀'
                }
            });
            t === 'si' && m[0] === '𐞀' && m.index === 0 && r.lastIndex === 2
        "#,
    );
    assert_true(
        r#"
            let r = /\p{sc=Latin}/vy;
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
            let r = /\P{Script=Latn}/vy;
            r.lastIndex = 1;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            let caught = false;
            try {
                r.exec('𐞀\uD800')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 1
        "#,
    );
}

#[test]
fn unicode_latin_script_opted_work_and_remaining_sets() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval("let r=/\\p{Script=Latin}/ug,marker=0,text='μ'.repeat(10000);r.lastIndex=1")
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
        r#"
            let m = /\p{Script_Extensions=Latin}/u.exec('A');
            JSON.stringify(m) === '["A"]' && m.index === 0 && m.input === 'A'
        "#,
    );
    assert_true(
        r"let m=/[\p{sc=Latn}&&A]/v.exec('A');m!==null&&m.length===1&&m[0]==='A'&&m.index===0&&m.input==='A'",
    );
    assert_true(r"/[\p{sc=Latn}--A]/v.exec('A')===null");
    assert_true(
        r#"
            let s = String.fromCodePoint(0x61),
                m = /[\p{sc=Latn}--A]/v.exec(s);
            m !== null && m.length === 1 && m[0] === s && m.index === 0 && m.input === s
        "#,
    );
    for source in [
        r"/\p{sc=Latn}+b/u.exec('AA')",
        r"/\p{sc=Latn}A/v.exec('AA')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}

#[test]
fn unicode_latin_script_repetitions_retain_last_capture_and_outside_words() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let r = /\B(?<x>\p{{sc=Latn}})+\B/d{mode}g,
                    m = r.exec('μ𐞀𐞀𐞀μ');
                m.index === 1 && m[0] === '𐞀𐞀𐞀' && m.groups.x === '𐞀' && m.indices.groups.x[0] === 5 && m
                    .indices.groups.x[1] === 7 && r.lastIndex === 7
            "#
        ));
    }
}

#[test]
fn unicode_latin_script_direct_eval_preserves_surrounding_execution() {
    assert_true(r"(/([\p{Script=Latin}])/iu.exec('a'))!==null");
    assert_true(r"(/(\p{Script=Latin})(.)/v.exec('Aa'))!==null");
    assert_true(r"(/[\p{Script=Latin}]/iv.exec('a'))!==null");
    assert_true(r"(/[\p{Script=Latin}]/u.exec('A'))!==null");
    assert_true(r"(/[\p{Script=Latin}]/u.exec('a'))!==null");
    assert_true(r"(/[\p{Script=Latin}]/v.exec('a'))!==null");
    assert_true(r"(/\b[\p{Script=Latin}]\b/vi.exec('A'))!==null");
    assert_true(r"(/\b\p{Script=Latin}\b/vi.exec('A'))!==null");
    assert_true(r"(/\p{Script=Latin}+/vi.exec('AA'))!==null");
    assert_true(r"(/\p{Script=Latin}/iv.exec('a'))!==null");
    assert_true(r"(/\p{Script=Latin}/u.exec('A'))!==null");
    assert_true(r"(/\p{Script=Latin}/u.exec('a'))!==null");
    assert_true(r"(/^(\p{Script=Latin})$/u.exec('A'))!==null");
    assert_true(r"(/^[\p{Script=Latin}]$/u.exec('a'))!==null");
    assert_true(r"(/^\p{Script=Latin}$/v.exec('a'))!==null");
    assert_true(r"(/^\p{Script=Latin}+/vi.exec('AA'))!==null");
    assert_true(
        r#"
            let marker = 0,
                result;
            try {
                result = eval("marker=1; /\\p{Script=Latin}/u.test('a');")
            } catch {
                marker = 2
            } finally {
                marker = 3
            }
            marker === 3 && result === true
        "#,
    );
}
