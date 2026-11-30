//! Outside word predicates compose with proved one-character alternatives.
use crate::common::assert_true;
#[test]
fn unicode_noncapturing_branch_sequence_words_counts_and_scopes() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r"let m=/\b(\b\b(?:a)|(?:b)\b\b)+\B/{mode}.exec('aaa');m[0]==='a'&&m[1]==='a'&&m.index===0"
        ));
        assert_true(&format!(
            r"let m=/\B(^^(?:a)|(?:b)$$)+\b/{mode}m.exec('aa\nbb');m[0]==='b'&&m[1]==='b'&&m.index===4"
        ));
        assert_true(&format!(
            r"let m=/\B(\B^\B(?:.)$$|\b\b(?:a)\b\b)+\B/{mode}ms.exec('\r\n');m[0]==='\r\n'&&m[1]==='\n'"
        ));
    }
}

#[test]
fn unicode_noncapturing_branch_sequence_words_contradictions_empty_counts_and_literals() {
    assert_true(r"let r=/\b(\b\B(?:a)|b)+\b/v;r.exec('a')===null&&r.exec('b')[0]==='b'");
    assert_true(r"let r=/\b((?:a)\b\B|b)+\b/u;r.exec('a')===null&&r.exec('b')[0]==='b'");
    assert_true(
        r#"
            let m = /\b(\b\B(?:a)|\b\B(?:b))*\b/dv.exec('ab');
            m[0] === '' && m[1] === undefined && m.indices[1] === undefined &&
                /\b(\b\B(?:a)|\b\B(?:b))+\b/v.exec('ab') === null
        "#,
    );
    assert_true(
        r#"
            let m = /\B(?<whole>(\b\B(?:a)|(?:b)\b\B)*)\B/du.exec('');
            m[0] === '' && m[1] === '' && m.groups.whole === '' && m[2] === undefined && m.indices[1][
                0
            ] === 0 && m.indices[1][1] === 0 && m.indices[2] === undefined
        "#,
    );
}
