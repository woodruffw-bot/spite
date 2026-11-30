//! Outside word predicates compose with proved one-character alternatives.
use crate::common::assert_true;
#[test]
fn unicode_repeated_atom_noncapturing_branch_line_words_counts_and_scopes() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r"let m=/\B(^(?:a)|(?:b)$)+\b/{mode}m.exec('aa\nbb');m[0]==='b'&&m[1]==='b'&&m.index===4"
        ));
        assert_true(&format!(
            r"let m=/\B(^(?:\B.)$|(?:\ba\b))+\B/{mode}ms.exec('\r\n');m[0]==='\r\n'&&m[1]==='\n'"
        ));
    }
}
