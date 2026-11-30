//! Repeated copies of one reference retain whole-body repetition counts.

use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;

#[test]
fn repeated_reference_body_result_snapshot() {
    let mut rows = String::new();
    for (source, flags, text) in [
        (r"(a)(?:\1\1)*", "d", "aaaa"),
        (r"(a)(?:\1\1)*?", "d", "aaaa"),
        (r"(a)(?:\1\1)+", "d", "a"),
        (r"(a)(?:\1\1)+?", "d", "aaaa"),
        (r"(a)(?:\1\1)?", "d", "aa"),
        (r"(a)(?:\1\1)??", "d", "aa"),
        (r"(ab)(?:\1\1){2,3}", "d", "abababababab"),
        (r"(ab)(?:\1\1){1,3}?", "d", "abababababab"),
        (r"(a)(?:\1\1)*ab", "d", "qaaaab"),
        (r"(a)(?:\1\1)*?ab", "d", "qaaaab"),
        (r"((a)(\2\2)+)\1", "d", "aaaaaa"),
        (r"((a)(\2\2)+?)\1", "d", "aaaaaa"),
        (r"(a|ab)(?:\1\1)+b", "d", "abababb"),
        (r"(?:(a)|(ab))(?:\1\1)*(?:\2\2)+", "d", "ababab"),
        (r"(a)(b)(?:\1\1)*(?:\2\2)*", "d", "abaaaabbbb"),
        (r"(a)(b)(?:\1\1)*?(?:\2\2)*?", "d", "abaaaabbbb"),
        (r"(?:\1\1)+(a)", "d", "a"),
        (r"(\1\1)+a\1", "d", "a"),
        (r"()(?:\1\1){2,3}", "d", "q"),
        (r"(?:(?<x>a)|(?<x>ab))(?<last>\k<x>\k<x>)+b", "d", "abababb"),
        (r"(?<x>\k<x>\k<x>)+", "dgi", "q"),
        (
            r"(?<x>a)(?<last>(?<before>)\k<x>\k<x>(?<after>))+",
            "dy",
            "aaaaa",
        ),
        (r"^(?<x>.)(?:\k<x>\k<x>\k<x>)+$", "dis", "µΜµΜ"),
    ] {
        let source = JsString::from(source);
        let flags = JsString::from(flags);
        let text = JsString::from(text);
        let program = format!(
            "let r=new RegExp({source:?},{flags:?}),a=r.exec({text:?});JSON.stringify(a===null?{{match:null,lastIndex:r.lastIndex}}:{{matches:[...a],index:a.index,input:a.input,groups:a.groups,indices:a.indices,indicesGroups:a.indices.groups,lastIndex:r.lastIndex,source:r.source}})"
        );
        let Value::String(value) = Realm::default().eval(&program).unwrap() else {
            panic!("expected JSON")
        };
        writeln!(rows, "{source:?} flags={flags:?} input={text:?} {value:?}").unwrap();
    }
    insta::assert_snapshot!(rows, @r#"
        "(a)(?:\u005c1\u005c1)*" flags="d" input="aaaa" "{\u0022matches\u0022:[\u0022aaa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaa\u0022,\u0022indices\u0022:[[0,3],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1\u005c\u005c1)*\u0022}"
        "(a)(?:\u005c1\u005c1)*?" flags="d" input="aaaa" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaa\u0022,\u0022indices\u0022:[[0,1],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1\u005c\u005c1)*?\u0022}"
        "(a)(?:\u005c1\u005c1)+" flags="d" input="a" "{\u0022match\u0022:null,\u0022lastIndex\u0022:0}"
        "(a)(?:\u005c1\u005c1)+?" flags="d" input="aaaa" "{\u0022matches\u0022:[\u0022aaa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaa\u0022,\u0022indices\u0022:[[0,3],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1\u005c\u005c1)+?\u0022}"
        "(a)(?:\u005c1\u005c1)?" flags="d" input="aa" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aa\u0022,\u0022indices\u0022:[[0,1],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1\u005c\u005c1)?\u0022}"
        "(a)(?:\u005c1\u005c1)??" flags="d" input="aa" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aa\u0022,\u0022indices\u0022:[[0,1],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1\u005c\u005c1)??\u0022}"
        "(ab)(?:\u005c1\u005c1){2,3}" flags="d" input="abababababab" "{\u0022matches\u0022:[\u0022ababababab\u0022,\u0022ab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abababababab\u0022,\u0022indices\u0022:[[0,10],[0,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(ab)(?:\u005c\u005c1\u005c\u005c1){2,3}\u0022}"
        "(ab)(?:\u005c1\u005c1){1,3}?" flags="d" input="abababababab" "{\u0022matches\u0022:[\u0022ababab\u0022,\u0022ab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abababababab\u0022,\u0022indices\u0022:[[0,6],[0,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(ab)(?:\u005c\u005c1\u005c\u005c1){1,3}?\u0022}"
        "(a)(?:\u005c1\u005c1)*ab" flags="d" input="qaaaab" "{\u0022matches\u0022:[\u0022aaaab\u0022,\u0022a\u0022],\u0022index\u0022:1,\u0022input\u0022:\u0022qaaaab\u0022,\u0022indices\u0022:[[1,6],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1\u005c\u005c1)*ab\u0022}"
        "(a)(?:\u005c1\u005c1)*?ab" flags="d" input="qaaaab" "{\u0022matches\u0022:[\u0022aaaab\u0022,\u0022a\u0022],\u0022index\u0022:1,\u0022input\u0022:\u0022qaaaab\u0022,\u0022indices\u0022:[[1,6],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1\u005c\u005c1)*?ab\u0022}"
        "((a)(\u005c2\u005c2)+)\u005c1" flags="d" input="aaaaaa" "{\u0022matches\u0022:[\u0022aaaaaa\u0022,\u0022aaa\u0022,\u0022a\u0022,\u0022aa\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaaaa\u0022,\u0022indices\u0022:[[0,6],[0,3],[0,1],[1,3]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022((a)(\u005c\u005c2\u005c\u005c2)+)\u005c\u005c1\u0022}"
        "((a)(\u005c2\u005c2)+?)\u005c1" flags="d" input="aaaaaa" "{\u0022matches\u0022:[\u0022aaaaaa\u0022,\u0022aaa\u0022,\u0022a\u0022,\u0022aa\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaaaa\u0022,\u0022indices\u0022:[[0,6],[0,3],[0,1],[1,3]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022((a)(\u005c\u005c2\u005c\u005c2)+?)\u005c\u005c1\u0022}"
        "(a|ab)(?:\u005c1\u005c1)+b" flags="d" input="abababb" "{\u0022matches\u0022:[\u0022abababb\u0022,\u0022ab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abababb\u0022,\u0022indices\u0022:[[0,7],[0,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a|ab)(?:\u005c\u005c1\u005c\u005c1)+b\u0022}"
        "(?:(a)|(ab))(?:\u005c1\u005c1)*(?:\u005c2\u005c2)+" flags="d" input="ababab" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022,null],\u0022index\u0022:0,\u0022input\u0022:\u0022ababab\u0022,\u0022indices\u0022:[[0,1],[0,1],null],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(?:(a)|(ab))(?:\u005c\u005c1\u005c\u005c1)*(?:\u005c\u005c2\u005c\u005c2)+\u0022}"
        "(a)(b)(?:\u005c1\u005c1)*(?:\u005c2\u005c2)*" flags="d" input="abaaaabbbb" "{\u0022matches\u0022:[\u0022abaaaabbbb\u0022,\u0022a\u0022,\u0022b\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abaaaabbbb\u0022,\u0022indices\u0022:[[0,10],[0,1],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(b)(?:\u005c\u005c1\u005c\u005c1)*(?:\u005c\u005c2\u005c\u005c2)*\u0022}"
        "(a)(b)(?:\u005c1\u005c1)*?(?:\u005c2\u005c2)*?" flags="d" input="abaaaabbbb" "{\u0022matches\u0022:[\u0022ab\u0022,\u0022a\u0022,\u0022b\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abaaaabbbb\u0022,\u0022indices\u0022:[[0,2],[0,1],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(b)(?:\u005c\u005c1\u005c\u005c1)*?(?:\u005c\u005c2\u005c\u005c2)*?\u0022}"
        "(?:\u005c1\u005c1)+(a)" flags="d" input="a" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022a\u0022,\u0022indices\u0022:[[0,1],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(?:\u005c\u005c1\u005c\u005c1)+(a)\u0022}"
        "(\u005c1\u005c1)+a\u005c1" flags="d" input="a" "{\u0022matches\u0022:[\u0022a\u0022,\u0022\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022a\u0022,\u0022indices\u0022:[[0,1],[0,0]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(\u005c\u005c1\u005c\u005c1)+a\u005c\u005c1\u0022}"
        "()(?:\u005c1\u005c1){2,3}" flags="d" input="q" "{\u0022matches\u0022:[\u0022\u0022,\u0022\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022q\u0022,\u0022indices\u0022:[[0,0],[0,0]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022()(?:\u005c\u005c1\u005c\u005c1){2,3}\u0022}"
        "(?:(?<x>a)|(?<x>ab))(?<last>\u005ck<x>\u005ck<x>)+b" flags="d" input="abababb" "{\u0022matches\u0022:[\u0022abababb\u0022,null,\u0022ab\u0022,\u0022abab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abababb\u0022,\u0022groups\u0022:{\u0022x\u0022:\u0022ab\u0022,\u0022last\u0022:\u0022abab\u0022},\u0022indices\u0022:[[0,7],null,[0,2],[2,6]],\u0022indicesGroups\u0022:{\u0022x\u0022:[0,2],\u0022last\u0022:[2,6]},\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(?:(?<x>a)|(?<x>ab))(?<last>\u005c\u005ck<x>\u005c\u005ck<x>)+b\u0022}"
        "(?<x>\u005ck<x>\u005ck<x>)+" flags="dgi" input="q" "{\u0022matches\u0022:[\u0022\u0022,\u0022\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022q\u0022,\u0022groups\u0022:{\u0022x\u0022:\u0022\u0022},\u0022indices\u0022:[[0,0],[0,0]],\u0022indicesGroups\u0022:{\u0022x\u0022:[0,0]},\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(?<x>\u005c\u005ck<x>\u005c\u005ck<x>)+\u0022}"
        "(?<x>a)(?<last>(?<before>)\u005ck<x>\u005ck<x>(?<after>))+" flags="dy" input="aaaaa" "{\u0022matches\u0022:[\u0022aaaaa\u0022,\u0022a\u0022,\u0022aa\u0022,\u0022\u0022,\u0022\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaaa\u0022,\u0022groups\u0022:{\u0022x\u0022:\u0022a\u0022,\u0022last\u0022:\u0022aa\u0022,\u0022before\u0022:\u0022\u0022,\u0022after\u0022:\u0022\u0022},\u0022indices\u0022:[[0,5],[0,1],[3,5],[3,3],[5,5]],\u0022indicesGroups\u0022:{\u0022x\u0022:[0,1],\u0022last\u0022:[3,5],\u0022before\u0022:[3,3],\u0022after\u0022:[5,5]},\u0022lastIndex\u0022:5,\u0022source\u0022:\u0022(?<x>a)(?<last>(?<before>)\u005c\u005ck<x>\u005c\u005ck<x>(?<after>))+\u0022}"
        "^(?<x>.)(?:\u005ck<x>\u005ck<x>\u005ck<x>)+$" flags="dis" input="\u00b5\u039c\u00b5\u039c" "{\u0022matches\u0022:[\u0022\u00b5\u039c\u00b5\u039c\u0022,\u0022\u00b5\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022\u00b5\u039c\u00b5\u039c\u0022,\u0022groups\u0022:{\u0022x\u0022:\u0022\u00b5\u0022},\u0022indices\u0022:[[0,4],[0,1]],\u0022indicesGroups\u0022:{\u0022x\u0022:[0,1]},\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022^(?<x>.)(?:\u005c\u005ck<x>\u005c\u005ck<x>\u005c\u005ck<x>)+$\u0022}"
        "#);
}

#[test]
fn whole_reference_body_retries_keep_original_named_ranges_and_aliases() {
    assert_true(
        r#"
            let a = /(?<x>a)(?<last>\k<x>\k<x>)+\k<last>/d.exec('aaaaaa');
            a[0] === 'aaaaa' && a.groups.last === 'aa' && a.indices.groups.last === a.indices[2] && a
                .indices[2][0] === 1 && a.indices[2][1] === 3
        "#,
    );
    assert_true(
        r#"
            let a = /((?<x>a)(?<last>\k<x>\k<x>)+?)\1/d.exec('aaaaaa');
            a[0] === 'aaaaaa' && a[1] === 'aaa' && a.groups.last === 'aa' && a.indices.groups.last === a
                .indices[3] && a.indices[3][0] === 1 && a.indices[3][1] === 3
        "#,
    );
    assert_true(
        r#"
            let a = /(?:(?<x>a)|(?<x>ab))(?<last>\k<x>\k<x>)+b/d.exec('qabababb');
            a.index === 1 && a[0] === 'abababb' && a[1] === undefined && a.groups.x === 'ab' && a.groups
                .last === 'abab' && a.indices.groups.x === a.indices[2] && a.indices.groups.last === a
                .indices[3] && a.indices[3][0] === 3 && a.indices[3][1] === 7
        "#,
    );
    assert_true(
        r#"
            let a = /(?<x>a)(?<last>(?<before>)\k<x>\k<x>(?<after>))+/d.exec('aaaaa');
            a.groups.last === 'aa' && a.groups.before === '' && a.groups.after === '' && a.indices.groups
                .before === a.indices[3] && a.indices[3][0] === 3 && a.indices.groups.after === a.indices[
                    4] && a.indices[4][0] === 5 && /^(a)(?:\1\1)+$/.exec('aaaa') === null
        "#,
    );
    assert_true(
        r#"
            let a = /(?<x>.)(?<last>\k<x>\k<x>)+/d.exec('\uD800\uD800\uD800');
            a[0].length === 3 && a.groups.last.length === 2 && a.indices.groups.last === a.indices[2] && a
                .indices[2][0] === 1 && a.indices[2][1] === 3
        "#,
    );
}

#[test]
fn repeated_reference_body_consumers_and_empty_targets_keep_source() {
    assert_true(
        r#"
            let r = /(?<x>a)(?<last>\k<x>\k<x>)+/dg,
                a = [...'aaaaa aaa'.matchAll(r)];
            a.length === 2 && a[0][0] === 'aaaaa' && a[1][0] === 'aaa' && a[0].groups.last === 'aa' && a[0]
                .indices.groups.last === a[0].indices[2] && a[0].indices[2][0] === 3 && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            'qaaaaa'.replace(/(?<x>a)(?<last>\k<x>\k<x>)+/, '<$<last>>') === 'q<aa>'
                && 'qaaaaa'.search(/(a)(?:\1\1)+/) === 1
                && 'qaaaaaZ'.split(/(a)(\1\1)+/).join(',') === 'q,a,aa,Z';
        "#,
    );
    assert_true(
        r#"
            let r = /(?<x>a)(?<last>\k<x>\k<x>)+/dy;
            r.lastIndex = 1;
            let copy = new RegExp(r),
                a = r.exec('qaaaaa');
            a[0] === 'aaaaa' && a.indices[2][0] === 4 && r.lastIndex === 6 && r.exec('qaaaaa') === null &&
                r.lastIndex === 0 && copy.source === r.source && copy.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let a = [...'q'.matchAll(/(?<x>)(?<last>\k<x>\k<x>)*/dg)],
                b = /(?<self>\k<self>\k<self>)+/d.exec('q');
            a.length === 2 && a[0].groups.last === undefined && a[1].index === 1 && b.groups.self === '' &&
                b.indices.groups.self === b.indices[1]
        "#,
    );
}

#[test]
fn explicit_reference_body_work_aborts_before_last_index_and_handlers() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm.eval(r"let marker=0,r=/(?<x>a)(?<last>\k<x>\k<x>)*b/g;r.lastIndex=1;let text='a'.repeat(10000)").unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
}

#[test]
fn other_reference_bodies_match_reference_results_and_plain_failures_return_null() {
    for source in [
        r"/(?:(?:(?:(a)(b)(?:\1\2)+){2})|){2,3}/.test('abab')",
        r"/(?:(?:(?:(a)(?:a\1\1)+){2})|){2,3}/.test('aaa')",
        r"/(a)(?:\1|\1){2,3}/.test('aaa')",
        r"/(a)(?:\1+\1){2,3}/.test('aaa')",
        r"/(?:(?:(?:(a)(?:\1()\1)+){2})|){2,3}/.test('aaa')",
        r"/(a)(?:\1\1)+/u.test('aaa')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
    assert_true(r"/(a)(?:\1\1)+/.exec('ab')===null");
}
