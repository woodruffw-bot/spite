//! Complete noncapturing branches consume one character with scoped predicates.
use crate::common::assert_true;
#[test]
fn unicode_repeated_atom_noncapturing_branch_lines_counts_and_branch_scopes() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r"let m=/(^(?:a)|(?:b)$)+/{mode}m.exec('aa\nbb');m[0]==='a'&&m[1]==='a'&&m.index===0"
        ));
        assert_true(&format!(
            r"let m=/(^(?:\B.)$|(?:\ba\b))+/{mode}ms.exec('\r\n');m[0]==='\r\n'&&m[1]==='\n'"
        ));
    }
}
