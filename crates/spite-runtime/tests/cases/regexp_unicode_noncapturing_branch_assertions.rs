//! Complete noncapturing branches consume one character with scoped predicates.
use crate::common::assert_true;
#[test]
fn unicode_noncapturing_branch_assertions_counts_and_branch_scopes() {
    assert_true(r"let r=/(\b(?:\Ba)|b)+/v;r.exec('a')===null&&r.exec('b')[0]==='b'");
    assert_true(r"let r=/((?:a\b)\B|b)+/u;r.exec('a')===null&&r.exec('b')[0]==='b'");
    for mode in ["u", "v"] {
        assert_true(&format!(
            r#"
                let m = /(\b(?:a)|(?:b)\b)+/{mode}.exec('aaa bbb');
                m[0] === 'a' && m[1] === 'a' && /(\b(?:a)|(?:b)\b){{2}}/{mode}.exec('aaa bbb') ===
                    null
            "#
        ));
        assert_true(&format!(
            r"let m=/(^\B(?:.)$|\b(?:a)\b)+/{mode}ms.exec('\r\n');m[0]==='\r\n'&&m[1]==='\n'"
        ));
    }
}
