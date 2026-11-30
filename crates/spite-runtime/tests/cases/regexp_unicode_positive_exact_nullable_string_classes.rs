//! Representable positive exact nullable string classes (22.2.2.3).

use spite_core::JsString;
use spite_runtime::{Realm, Value};

use crate::common::assert_true;

#[test]
fn exact_counts_keep_mandatory_source_priority_and_final_empty_captures() {
    for class in [r"[\q{a|b}]", r"[\q{a|b|ab}&&\p{Any}]"] {
        for (q, whole, capture_start) in [
            ("{2}", "ab", 1),
            ("{2}?", "ab", 1),
            ("{02,0002}", "ab", 1),
            ("{3,3}?", "abb", 2),
        ] {
            assert_true(&format!(
                r#"
                    let a = /(?<each>{class}|){q}/dv.exec('abbbX'),
                        b = /(?<each>|{class}){q}/dv.exec('abbbX');
                    a[0] === '{whole}'
                        && a.groups.each === 'b'
                        && a.indices[1][0] === {capture_start}
                        && b[0] === ''
                        && b.groups.each === ''
                        && b.indices[1][0] === 0
                        && b.indices[1][1] === 0;
                "#
            ));
        }
        assert_true(&format!(
            r#"
                let a = /(?<whole>(?<each>(?<deep>{class}|)){{3}})/dv.exec('abX'),
                    b = /(?<each>|{class}){{3}}/dv.exec('abX');
                a[0] === 'ab'
                    && a.groups.whole === 'ab'
                    && a.groups.each === ''
                    && a.groups.deep === ''
                    && a.indices[2][0] === 2
                    && a.indices[3][1] === 2
                    && b[0] === ''
                    && b.groups.each === '';
            "#
        ));
        assert_true(&format!(
            r#"
                let a = /(?<whole>^\b(?<each>{class}|){{3}}\b$)/dimv.exec(
                        '!\r\nAB\u2028!'
                    ),
                    b = /(?<whole>^\b(?<each>|{class}){{03,003}}?\b$)/dimv.exec(
                        '!\r\nAB\u2028!'
                    );
                a.index === 3
                    && a.groups.whole === 'AB'
                    && a.groups.each === ''
                    && a.indices[2][0] === 5
                    && b.index === 3
                    && b.groups.whole === 'AB'
                    && b.groups.each === 'B'
                    && b.indices[2][0] === 4
                    && b.indices[2][1] === 5;
            "#
        ));
    }
    for class in [r"[\q{s|k}]", r"[\q{s|k|sk}&&\p{Any}]"] {
        assert_true(&format!(
            r#"
                let a = /^\b(?<each>{class}|){{03}}?\b$/div.exec('ſK'),
                    b = /^\b(?<each>|{class}){{3}}\b$/div.exec('ſK');
                a[0] === 'ſK'
                    && a.groups.each === ''
                    && a.indices[1][0] === 2
                    && a.indices[1][1] === 2
                    && b[0] === 'ſK'
                    && b.groups.each === 'K'
                    && b.indices[1][0] === 1
                    && b.indices[1][1] === 2;
            "#
        ));
    }
}

#[test]
fn exact_decoded_counts_keep_supplementary_trimming_and_original_capture_ranges() {
    for class in [r"[\q{😀}]", r"[\q{😀|😀x}&&\p{Any}]"] {
        assert_true(&format!(
            r#"
                let r = /(?<whole>(?<each>({class}|)){{2}}?)/dvgy;
                r.lastIndex = 2;
                let a = r.exec('A😀😀😀x'),
                    b = r.exec('A😀😀😀x');
                a.index === 1 && a[0] === '😀😀' && a.groups.each === '😀' && a.indices[2][0] === 3 && a
                    .indices[3][1] === 5 && b.index === 5 && b[0] === '😀' && b.groups.each === '' && b
                    .indices[2][0] === 7 && b.indices[3][1] === 7 && r.lastIndex === 7
            "#
        ));
        assert_true(&format!(
            r#"
                let a = /(?<each>{class}|){{3}}?$/dv.exec('😀😀😀😀'),
                    b = /(?<each>|{class}){{3}}$/dv.exec('😀😀😀😀');
                a.index === 2 && a[0] === '😀😀😀' && a.groups.each === '😀' && a.indices[1][0] === 6 && a
                    .indices[1][1] === 8 && b.index === 2 && b[0] === '😀😀😀' && b.groups.each === '😀' && b
                    .indices[1][0] === 6
            "#
        ));
        assert_true(&format!(
            r#"
                let a = /(?<each>{class}|){{3}}$/dv.exec('😀'),
                    b = /(?<each>|{class}){{3}}$/dv.exec('😀');
                a[0] === '😀' && a.groups.each === '' && a.indices[1][0] === 2 && a.indices[1][1] === 2 && b[
                    0] === '😀' && b.groups.each === '😀' && b.indices[1][0] === 0 && b.indices[1][1] === 2
            "#
        ));
    }
    for class in [r"[\q{\u{10428}}]", r"[\q{\u{10428}|ab}&&\p{Any}]"] {
        assert_true(&format!(
            r#"
                let a = /(?<each>({class}|)){{3,03}}/div.exec('𐐀𐐨'),
                    b = /(?<each>(|{class})){{3}}?$/div.exec('𐐀𐐨');
                a[0] === '𐐀𐐨' && a.groups.each === '' && a.indices[1][0] === 4 && a.indices[2][1] === 4 && b[
                        0] === '𐐀𐐨' && b.groups.each === '𐐨' && b.indices[1][0] === 2 && b.indices[2][1] ===
                    4
            "#
        ));
    }
    assert_true(
        r#"
            let m = /(?<whole>(?<\u{1D49C}>[\q{a|ab}&&a]|){3})/dv.exec('aaX');
            m.groups.whole === 'aa' && m.groups['𝒜'] === '' && m.indices.groups['𝒜'][0] === 2 && m
                .indices.groups['𝒜'][1] === 2
        "#,
    );
    assert_true(
        r#"
            let m = /(?<each>([\q{\uD800a|\uD800}&&\p{Any}]|)){3}/dv.exec('\uD800\uD800a');
            m[0].length === 2 && m[0].charCodeAt(0) === 0xd800 && m.groups.each === '' && m.indices[1][
                    0
                ] === 2 && m.indices[2][1] === 2 && /(?<each>[\q{\u{D800}\u{DC00}|ab}&&\p{Any}]|){3}/v
                .exec('𐀀').groups.each === ''
        "#,
    );
}

#[test]
fn consumers_replacements_clones_and_collection_preserve_exact_count_results() {
    assert_true(
        r#"
            let r = /(?<each>[\q{a|b|ab}&&\p{Any}]|){3}/dvg,
                s = /(?<each>|[\q{a|b|ab}&&\p{Any}]){3}/dvg,
                a = [...'abXba'.matchAll(r)],
                b = [...'abXba'.matchAll(s)];
            a.length === 4 && a.map(m => m[0]).join('|') === 'ab||ba|' && a.every(m => m.groups.each ===
                    '') && a[0].indices[1][0] === 2 && a[2].indices[1][0] === 5 && b.length === 6 && b
                .every(m => m[0] === '' && m.groups.each === '') && b.map(m => m.index).join(',') ===
                '0,1,2,3,4,5' && r.lastIndex === 0 && s.lastIndex === 0 && 'abXba'.replace(r,
                    '<$1:$<each>>') === '<:><:>X<:><:>' && 'abXba'.replace(s, '<$1:$<each>>') ===
                '<:>a<:>b<:>X<:>b<:>a<:>' && 'abXba'.split(/(?<each>|[\q{a|b|ab}&&\p{Any}]){3}/v).join(
                    '|') === 'a||b||X||b||a'
        "#,
    );
    assert_true(
        r#"
            let seen = [],
                result = 'abX'.replace(/(?<each>[\q{a|b|ab}&&\p{Any}]|){3}/vg, (m, each, at, input,
                    groups) => {
                    seen.push([m, each, at, groups.each]);
                    return '#'
                });
            result === '##X#' && seen.length === 3 && seen[0][0] === 'ab' && seen[0][1] === '' && seen[0][
                2
            ] === 0 && seen[0][3] === '' && seen[1][0] === '' && seen[1][2] === 2 && seen[2][
                2
            ] === 3
        "#,
    );
    assert_true(
        r#"
            let r = /(?<each>|[\q{a|b|ab}&&\p{Any}]){3}/vg;
            r.lastIndex = 9;
            'Xab'.search(r) === 0 && r.lastIndex === 9 && 'abXba'.match(r).join('|') === '|||||' && r
                .lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let r = /(?<each>[\q{a|b|ab}&&\p{Any}]|){3}/iv;
            r.lastIndex = 7;
            let c = new RegExp(r, 'dvy'),
                m = c.exec('ABB');
            c.source === r.source && c.flags === 'dvy' && m[0] === '' && m.groups.each === '' && c
                .lastIndex === 0 && r.exec('ABB').groups.each === 'B' && r.lastIndex === 7
        "#,
    );
    let mut realm = Realm::default();
    realm
        .eval(r"var r=/(?<each>([\q{a|b}]|)){3}/dvg;r.lastIndex=1")
        .unwrap();
    realm.collect(usize::MAX).unwrap();
    assert_eq!(
        realm.eval(
            r#"
                let a = r.exec('zabbb!'),
                    b = r.exec('zabbb!');
                a[0] === 'abb' && a.groups.each === 'b' && a.indices[1][0] === 3 && b[0] === 'b' && b.groups
                    .each === '' && b.indices[1][0] === 5 && b.indices[2][1] === 5 && r.lastIndex === 5
            "#
        ),
        Ok(Value::Boolean(true))
    );
}

#[test]
fn complete_positive_exact_proofs_finish_finalizers_and_keep_other_domains_deferred() {
    let expected_serialized_output = JsString::from(concat!(
        r#"[[false,"ab!",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0],"#,
        r#"[false,"",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0],"#,
        r#"[false,"\n",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0],"#,
        r#"[false,"x\nab",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0],"#,
        r#"[true,"ab!",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0],"#,
        r#"[true,"",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0],"#,
        r#"[true,"\n",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0],"#,
        r#"[true,"x\nab",{"values":["",""],"indices":[[0,0],[0,0]],"index":0},0]]"#,
    ));
    let expected_serialized_output_2 = JsString::from(concat!(
        r#"[[false,"aaaaaa",{"values":["aa","a"],"indices":[[0,2],[1,2]],"index":0},2],"#,
        r#"[false,"ababa",{"values":["a",""],"indices":[[0,1],[1,1]],"index":0},1],"#,
        r#"[false,"\nab\n",null,0],[false,"",null,0],"#,
        r#"[true,"aaaaaa",{"values":["aa","a"],"indices":[[0,2],[1,2]],"index":0},2],"#,
        r#"[true,"ababa",{"values":["a",""],"indices":[[0,1],[1,1]],"index":0},1],"#,
        r#"[true,"\nab\n",{"values":["a",""],"indices":[[1,2],[2,2]],"index":1},2],"#,
        r#"[true,"",null,0]]"#,
    ));

    for source in [
        r"/([\q{a|b}]|){2,3}/v.test('a')",
        r"/([\q{a|ab}&&a]|){1,3}/v.test('aaa')",
        r"/([\q{a}]|){2}/v.test('')",
        r"/([\q{a|ab}&&a]|){2}/v.test('')",
        r"/([\q{a|b}]|){2}/v.test('a')",
        r"/([\q{a|b}]|){2,2}/v.test('a')",
        r"/(?<each>|[\q{ab}&&a]){3}/v.exec('X').groups.each===''",
    ] {
        let mut realm = Realm::default();
        realm.eval("var marker=0").unwrap();
        assert_eq!(
            realm.eval(&format!(
                "marker=1;try{{{source};}}catch{{marker=2;}}finally{{marker=3;}}"
            )),
            Ok(Value::Boolean(true)),
            "{source}"
        );
        assert_eq!(realm.eval("marker"), Ok(Value::Number(3.0)));
    }
    assert_true(&format!(
        r#"
            var marker = 0,
                ok = false;
            try {{
                ok = (function() {{
                    var pattern = "(|[\\q{{ab}}&&\\q{{cd}}]){{2}}",
                        rows = [],
                        metadata = true;
                    for (var multi of [false, true]) {{
                        var r = new RegExp(pattern, 'dvg' + (multi ? 'm' : ''));
                        metadata = metadata && r.source === pattern;
                        for (var input of ['ab!', '', '\n', 'x\nab']) {{
                            r.lastIndex = 0;
                            var m = r.exec(input),
                                result = null;
                            if (m !== null) result = {{
                                values: Array.from(m, v => v === undefined ? '<undefined>' :
                                    v),
                                indices: Array.from(m.indices, v => v === undefined ?
                                    '<undefined>' : v),
                                index: m.index
                            }};
                            rows.push([multi, input, result, r.lastIndex]);
                        }}
                    }}
                    return metadata && JSON.stringify(rows) === {expected_serialized_output:?}
                }})();
            }} finally {{
                marker = 3
            }}
            ok && marker === 3
        "#
    ));
    assert_true(&format!(
        r#"
            var marker = 0,
                ok = false;
            try {{
                ok = (function() {{
                    var pattern = "\\b^([\\q{{a|ab}}&&a]|){{2}}",
                        rows = [],
                        metadata = true;
                    for (var multi of [false, true]) {{
                        var r = new RegExp(pattern, 'dvg' + (multi ? 'm' : ''));
                        metadata = metadata && r.source === pattern;
                        for (var input of ['aaaaaa', 'ababa', '\nab\n', '']) {{
                            r.lastIndex = 0;
                            var m = r.exec(input),
                                result = null;
                            if (m !== null) result = {{
                                values: Array.from(m, v => v === undefined ? '<undefined>' :
                                    v),
                                indices: Array.from(m.indices, v => v === undefined ?
                                    '<undefined>' : v),
                                index: m.index
                            }};
                            rows.push([multi, input, result, r.lastIndex]);
                        }}
                    }}
                    return metadata && JSON.stringify(rows) === {expected_serialized_output_2:?}
                }})();
            }} finally {{
                marker = 3
            }}
            ok && marker === 3
        "#
    ));
    for source in [
        r"/(|[[\q{ab}&&\q{cd}]&&\p{RGI_Emoji}]){2}/v.test('')",
        r"/(|[\q{ab}&&\p{Any}&&\p{RGI_Emoji}]){3}?/v.test('')",
        r"/([\q{a|ab}&&a]||){2}/v.test('a')",
        r"/(\b[\q{a|ab}&&a]|){2}/v.test('a')",
        r"/\b^([[\q{a|ab}&&a]&&\p{RGI_Emoji}]|){2}/v.test('a')",
        r"/([\q{a|ab}&&a]|){2}[b]/v.test('ab')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
    for pattern in [
        r"([^\q{ab}]|){2}",
        r"([\q{ab}&&a--a]|){3}",
        r"([\q{\d}&&a]|){2}?",
        r"([\q{a|b}]|){3,2}",
    ] {
        let source = JsString::from(format!("marker=1;/{pattern}/v.test('a');").as_str());
        assert_true(&format!(
            r#"
                let marker = 0,
                    caught = false;
                try {{
                    eval({source:?});
                }} catch (e) {{
                    caught = e instanceof SyntaxError;
                }}
                caught && marker === 0
            "#
        ));
    }
}
