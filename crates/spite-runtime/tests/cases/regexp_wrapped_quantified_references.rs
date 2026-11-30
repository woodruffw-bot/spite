//! Transparent noncapturing wrappers retain quantified reference semantics.

use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};
use std::fmt::Write;

use crate::common::assert_true;

#[test]
fn wrapped_quantified_reference_result_snapshot() {
    let mut rows = String::new();
    for (source, flags, text) in [
        (r"(a)(?:\1)*", "d", "aaaa"),
        (r"(a)(?:\1)*?", "d", "aaaa"),
        (r"(a)(?:\1)+", "d", "a"),
        (r"(a)(?:\1)+?", "d", "aaaa"),
        (r"(a)(?:\1)?", "d", "aa"),
        (r"(a)(?:\1)??", "d", "aa"),
        (r"(ab)(?:(?:\1)){2,3}", "d", "abababab"),
        (r"(ab)(?:(?:\1)){1,3}?", "d", "abababab"),
        (r"(a)(?:(?:)\1(?:))*ab", "d", "qaaaab"),
        (r"(a)(?:(?:)\1(?:))*?ab", "d", "qaaaab"),
        (r"((a)(?:\2)+)\1", "d", "aaaaaa"),
        (r"((a)(?:(?:\2))+?)\1", "d", "aaaaaa"),
        (r"(a|ab)(?:\1)+b", "d", "ababb"),
        (r"(?:(a)|(ab))(?:\1)*(?:\2)+", "d", "abab"),
        (r"(a)(b)(?:\1)*(?:\2)*", "d", "abaaabbb"),
        (r"(a)(b)(?:\1)*?(?:\2)*?", "d", "abaaabbb"),
        (r"(?:\1)+(a)", "d", "a"),
        (r"((?:(?:\1))+a)\1", "d", "aa"),
        (r"()(?:\1){2,3}", "d", "q"),
        (r"(?:(?<x>a)|(?<x>ab))(?:\k<x>)+b", "d", "ababb"),
        (r"(?<x>(?:(?:\k<x>))+a)(?:\k<x>)+", "dgi", "aAaA"),
        (r"(?<x>a)(?<y>b)(?:\k<x>)*(?:\k<y>)*", "dy", "qabaaabbb"),
        (r"^(?<x>.)(?:(?:)\k<x>(?:))+$", "dis", "µΜµ"),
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
        "(a)(?:\u005c1)*" flags="d" input="aaaa" "{\u0022matches\u0022:[\u0022aaaa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaa\u0022,\u0022indices\u0022:[[0,4],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1)*\u0022}"
        "(a)(?:\u005c1)*?" flags="d" input="aaaa" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaa\u0022,\u0022indices\u0022:[[0,1],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1)*?\u0022}"
        "(a)(?:\u005c1)+" flags="d" input="a" "{\u0022match\u0022:null,\u0022lastIndex\u0022:0}"
        "(a)(?:\u005c1)+?" flags="d" input="aaaa" "{\u0022matches\u0022:[\u0022aa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaa\u0022,\u0022indices\u0022:[[0,2],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1)+?\u0022}"
        "(a)(?:\u005c1)?" flags="d" input="aa" "{\u0022matches\u0022:[\u0022aa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aa\u0022,\u0022indices\u0022:[[0,2],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1)?\u0022}"
        "(a)(?:\u005c1)??" flags="d" input="aa" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aa\u0022,\u0022indices\u0022:[[0,1],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:\u005c\u005c1)??\u0022}"
        "(ab)(?:(?:\u005c1)){2,3}" flags="d" input="abababab" "{\u0022matches\u0022:[\u0022abababab\u0022,\u0022ab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abababab\u0022,\u0022indices\u0022:[[0,8],[0,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(ab)(?:(?:\u005c\u005c1)){2,3}\u0022}"
        "(ab)(?:(?:\u005c1)){1,3}?" flags="d" input="abababab" "{\u0022matches\u0022:[\u0022abab\u0022,\u0022ab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abababab\u0022,\u0022indices\u0022:[[0,4],[0,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(ab)(?:(?:\u005c\u005c1)){1,3}?\u0022}"
        "(a)(?:(?:)\u005c1(?:))*ab" flags="d" input="qaaaab" "{\u0022matches\u0022:[\u0022aaaab\u0022,\u0022a\u0022],\u0022index\u0022:1,\u0022input\u0022:\u0022qaaaab\u0022,\u0022indices\u0022:[[1,6],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:(?:)\u005c\u005c1(?:))*ab\u0022}"
        "(a)(?:(?:)\u005c1(?:))*?ab" flags="d" input="qaaaab" "{\u0022matches\u0022:[\u0022aaaab\u0022,\u0022a\u0022],\u0022index\u0022:1,\u0022input\u0022:\u0022qaaaab\u0022,\u0022indices\u0022:[[1,6],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(?:(?:)\u005c\u005c1(?:))*?ab\u0022}"
        "((a)(?:\u005c2)+)\u005c1" flags="d" input="aaaaaa" "{\u0022matches\u0022:[\u0022aaaaaa\u0022,\u0022aaa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaaaa\u0022,\u0022indices\u0022:[[0,6],[0,3],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022((a)(?:\u005c\u005c2)+)\u005c\u005c1\u0022}"
        "((a)(?:(?:\u005c2))+?)\u005c1" flags="d" input="aaaaaa" "{\u0022matches\u0022:[\u0022aaaa\u0022,\u0022aa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aaaaaa\u0022,\u0022indices\u0022:[[0,4],[0,2],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022((a)(?:(?:\u005c\u005c2))+?)\u005c\u005c1\u0022}"
        "(a|ab)(?:\u005c1)+b" flags="d" input="ababb" "{\u0022matches\u0022:[\u0022ababb\u0022,\u0022ab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022ababb\u0022,\u0022indices\u0022:[[0,5],[0,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a|ab)(?:\u005c\u005c1)+b\u0022}"
        "(?:(a)|(ab))(?:\u005c1)*(?:\u005c2)+" flags="d" input="abab" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022,null],\u0022index\u0022:0,\u0022input\u0022:\u0022abab\u0022,\u0022indices\u0022:[[0,1],[0,1],null],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(?:(a)|(ab))(?:\u005c\u005c1)*(?:\u005c\u005c2)+\u0022}"
        "(a)(b)(?:\u005c1)*(?:\u005c2)*" flags="d" input="abaaabbb" "{\u0022matches\u0022:[\u0022abaaabbb\u0022,\u0022a\u0022,\u0022b\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abaaabbb\u0022,\u0022indices\u0022:[[0,8],[0,1],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(b)(?:\u005c\u005c1)*(?:\u005c\u005c2)*\u0022}"
        "(a)(b)(?:\u005c1)*?(?:\u005c2)*?" flags="d" input="abaaabbb" "{\u0022matches\u0022:[\u0022ab\u0022,\u0022a\u0022,\u0022b\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022abaaabbb\u0022,\u0022indices\u0022:[[0,2],[0,1],[1,2]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(a)(b)(?:\u005c\u005c1)*?(?:\u005c\u005c2)*?\u0022}"
        "(?:\u005c1)+(a)" flags="d" input="a" "{\u0022matches\u0022:[\u0022a\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022a\u0022,\u0022indices\u0022:[[0,1],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(?:\u005c\u005c1)+(a)\u0022}"
        "((?:(?:\u005c1))+a)\u005c1" flags="d" input="aa" "{\u0022matches\u0022:[\u0022aa\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aa\u0022,\u0022indices\u0022:[[0,2],[0,1]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022((?:(?:\u005c\u005c1))+a)\u005c\u005c1\u0022}"
        "()(?:\u005c1){2,3}" flags="d" input="q" "{\u0022matches\u0022:[\u0022\u0022,\u0022\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022q\u0022,\u0022indices\u0022:[[0,0],[0,0]],\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022()(?:\u005c\u005c1){2,3}\u0022}"
        "(?:(?<x>a)|(?<x>ab))(?:\u005ck<x>)+b" flags="d" input="ababb" "{\u0022matches\u0022:[\u0022ababb\u0022,null,\u0022ab\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022ababb\u0022,\u0022groups\u0022:{\u0022x\u0022:\u0022ab\u0022},\u0022indices\u0022:[[0,5],null,[0,2]],\u0022indicesGroups\u0022:{\u0022x\u0022:[0,2]},\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022(?:(?<x>a)|(?<x>ab))(?:\u005c\u005ck<x>)+b\u0022}"
        "(?<x>(?:(?:\u005ck<x>))+a)(?:\u005ck<x>)+" flags="dgi" input="aAaA" "{\u0022matches\u0022:[\u0022aAaA\u0022,\u0022a\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022aAaA\u0022,\u0022groups\u0022:{\u0022x\u0022:\u0022a\u0022},\u0022indices\u0022:[[0,4],[0,1]],\u0022indicesGroups\u0022:{\u0022x\u0022:[0,1]},\u0022lastIndex\u0022:4,\u0022source\u0022:\u0022(?<x>(?:(?:\u005c\u005ck<x>))+a)(?:\u005c\u005ck<x>)+\u0022}"
        "(?<x>a)(?<y>b)(?:\u005ck<x>)*(?:\u005ck<y>)*" flags="dy" input="qabaaabbb" "{\u0022match\u0022:null,\u0022lastIndex\u0022:0}"
        "^(?<x>.)(?:(?:)\u005ck<x>(?:))+$" flags="dis" input="\u00b5\u039c\u00b5" "{\u0022matches\u0022:[\u0022\u00b5\u039c\u00b5\u0022,\u0022\u00b5\u0022],\u0022index\u0022:0,\u0022input\u0022:\u0022\u00b5\u039c\u00b5\u0022,\u0022groups\u0022:{\u0022x\u0022:\u0022\u00b5\u0022},\u0022indices\u0022:[[0,3],[0,1]],\u0022indicesGroups\u0022:{\u0022x\u0022:[0,1]},\u0022lastIndex\u0022:0,\u0022source\u0022:\u0022^(?<x>.)(?:(?:)\u005c\u005ck<x>(?:))+$\u0022}"
        "#);
}

#[test]
fn wrapped_reference_retries_keep_enclosing_ranges_and_name_aliases() {
    assert_true(
        r#"
            let a = /((?<x>a)(?:(?:)\k<x>(?:))+)\1/d.exec('aaaaaa');
            a[0] === 'aaaaaa' && a[1] === 'aaa' && a.groups.x === 'a' && a.indices[1][1] === 3 && a.indices
                .groups.x === a.indices[2]
        "#,
    );
    assert_true(
        r#"
            let a = /((?<x>a)(?:(?:\k<x>))+?)\1/d.exec('aaaaaa');
            a[0] === 'aaaa' && a[1] === 'aa' && a.indices[1][1] === 2 && a.groups.x === 'a'
        "#,
    );
    assert_true(
        r#"
            let a = /(?:(?<x>a)|(?<x>ab))(?:(?:)\k<x>(?:))+b/d.exec('qabababb');
            a.index === 1 && a[0] === 'abababb' && a[1] === undefined && a.groups.x === 'ab' && a.indices
                .groups.x === a.indices[2]
        "#,
    );
    assert_true(
        r#"
            let a = /(?<x>a)(?<y>b)(?:(?:\k<x>))*(?:\k<y>)*c/d.exec('abaaabbbc');
            a[0] === 'abaaabbbc' && a.groups.x === 'a' && a.groups.y === 'b' && a.indices.groups.x === a
                .indices[1] && a.indices.groups.y === a.indices[2]
        "#,
    );
    assert_true(
        r#"
            let a = /(?<x>.)(?:(?:)\k<x>(?:))+/d.exec('\uD800\uD800\uD800');
            a[0].length === 3 && a.groups.x.charCodeAt(0) === 0xD800 && a.indices.groups.x === a.indices[
                1] && a.indices[1][1] === 1
        "#,
    );
}

#[test]
fn wrapped_consumers_and_empty_targets_keep_original_sources_and_aliases() {
    assert_true(
        r#"
            let r = /(?<x>a)(?:(?:\k<x>))+/dg,
                a = [...'aaa aa'.matchAll(r)];
            a.length === 2 && a[0][0] === 'aaa' && a[1][0] === 'aa' && a[0].groups.x === 'a' && a[0]
                .indices.groups.x === a[0].indices[1] && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            'qaaaa'.replace(/(?<x>a)(?:\k<x>)+/, '<$<x>>') === 'q<a>'
                && 'qaaaa'.search(/(a)(?:\1)+/) === 1
                && 'qaaaaZ'.split(/(a)(?:\1)+/).join(',') === 'q,a,Z';
        "#,
    );
    assert_true(
        r#"
            let r = /(?<x>a)(?:\k<x>)+/dy;
            r.lastIndex = 1;
            let copy = new RegExp(r),
                a = r.exec('qaaa');
            a[0] === 'aaa' && r.lastIndex === 4 && r.exec('qaaa') === null && r.lastIndex === 0 && copy
                .source === r.source && copy.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            let a = [...'q'.matchAll(/(?<x>)(?:(?:)\k<x>(?:))+/dg)];
            a.length === 2 && a[0].index === 0 && a[1].index === 1 && a[0].groups.x === '' && a[0].indices
                .groups.x === a[0].indices[1]
        "#,
    );
}

#[test]
fn explicit_wrapped_reference_work_aborts_before_last_index_and_handlers() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval(r"let r=/(?<x>a)(?:(?:)\k<x>(?:))*b/g,flag=0,text='a'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.exec(text)}catch{flag=1}finally{flag=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("flag===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
}

#[test]
fn captured_or_composite_reference_repetitions_match_reference_results() {
    for source in [
        r"/(?:(?:(?:(a)(\1)+){2})|){2,3}/.test('aa')",
        r"/(?:(?:(?:(a)(?:\1\1)+){2})|){2,3}/.test('aaa')",
        r"/(?:(?:(?:(a)(?:a\1)+){2})|){2,3}/.test('aaa')",
        r"/(a)(?:\1|b){2,3}/.test('aa')",
        r"/(a)(?:\1*){2,3}/.test('aa')",
        r"/(?<x>a)(?:\k<x>)+/u.test('aa')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
    assert_true(r"/(?<x>a)(?:\k<x>)+b/.exec('aaa')===null");
}
