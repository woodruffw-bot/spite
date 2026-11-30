//! Complete noncapturing branches consume one character with scoped predicates.
use crate::common::assert_true;
#[test]
fn unicode_noncapturing_branch_nested_assertions_counts_and_branch_scopes() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let m = /((?:\b(?:\ba))|(?:(?:b\b)\b))+/{mode}.exec('aaa bbb');
                m[0] === 'a' && m[1] === 'a' && /((?:\b(?:\ba))|(?:(?:b\b)\b)){{2}}/{mode}.exec(
                    'aaa bbb') === null
            "#
        ));
        assert_true(&format!(
            r"let m=/((?:^(?:^a))|(?:(?:b$)$))+/{mode}m.exec('aa\nbb');m[0]==='a'&&m[1]==='a'&&m.index===0"
        ));
        assert_true(&format!(
            r"let m=/((?:\B^(?:\B.$)$)|(?:\b(?:\ba\b)\b))+/{mode}ms.exec('\r\n');m[0]==='\r\n'&&m[1]==='\n'"
        ));
    }
}

#[test]
fn unicode_noncapturing_branch_nested_assertions_contradictions_and_empty_counts() {
    assert_true(r"let r=/((?:\b(?:\Ba))|b)+/v;r.exec('a')===null&&r.exec('b')[0]==='b'");
    assert_true(r"let r=/((?:(?:a\b)\B)|b)+/u;r.exec('a')===null&&r.exec('b')[0]==='b'");
    assert_true(
        r#"
            let m = /((?:\b(?:\Ba))|(?:\b(?:\Bb)))*/dv.exec('ab');
            m[0] === '' && m[1] === undefined && m.indices[1] === undefined &&
                /((?:\b(?:\Ba))|(?:\b(?:\Bb)))+/v.exec('ab') === null
        "#,
    );
    assert_true(
        r#"
            let m = /(?<whole>((?:\b(?:\Ba))|(?:(?:b\b)\B))*)/du.exec('');
            m[0] === '' && m[1] === '' && m.groups.whole === '' && m[2] === undefined && m.indices[1][
                0
            ] === 0 && m.indices[1][1] === 0 && m.indices[2] === undefined
        "#,
    );
}
