//! Outside word predicates compose with proved one-character alternatives.
use crate::common::assert_true;
#[test]
fn unicode_noncapturing_branch_scoped_assertions_counts_and_scopes() {
    assert_true(r"let r=/\b(\b(?:\Ba)|b)+\b/v;r.exec('a')===null&&r.exec('b')[0]==='b'");
    assert_true(r"let r=/\b((?:a\b)\B|b)+\b/u;r.exec('a')===null&&r.exec('b')[0]==='b'");

    for mode in ["u", "v"] {
        assert_true(&format!(
            r"let m=/\b(\b(?:a)|(?:b)\b)+\B/{mode}.exec('aaa');m[0]==='a'&&m[1]==='a'&&m.index===0"
        ));
        assert_true(&format!(
            r"let m=/\B(^\B(?:.)$|\b(?:a)\b)+\B/{mode}ms.exec('\r\n');m[0]==='\r\n'&&m[1]==='\n'"
        ));
    }
}
