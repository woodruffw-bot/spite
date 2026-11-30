//! Complete noncapturing branches consume one character with scoped predicates.
use crate::common::assert_true;
#[test]
fn unicode_repeated_atom_noncapturing_branches_counts_and_branch_scopes() {
    for mode in ["u", "v"] {
        assert_true(&format!(
            r"let m=/((?:a)|(?:b))+/{mode}.exec('abba');m[0]==='abba'&&m[1]==='a'&&m.index===0"
        ));
        assert_true(&format!(
            r#"
                let m = /((?:\ba)|(?:b\b))+/{mode}.exec('aaa bbb');
                m[0] === 'a' && m[1] === 'a' && /((?:\ba)|(?:b\b)){{2}}/{mode}.exec('aaa bbb') ===
                    null
            "#
        ));
        assert_true(&format!(
            r"let m=/((?:^a)|(?:b$))+/{mode}m.exec('aa\nbb');m[0]==='a'&&m[1]==='a'&&m.index===0"
        ));
        assert_true(&format!(
            r"let m=/(((?:a)|(?:b)))*?/{mode}.exec('ab');m[0]===''&&m[1]===undefined&&m[2]===undefined"
        ));
        assert_true(&format!(
            r#"
                let m = /((?:a)|(?:b)){{2,3}}/{mode}.exec('abba');
                m[0] === 'abb' && m[1] === 'b' && /((?:a)|(?:b)){{2,3}}?/{mode}.exec('abba')[0] ===
                    'ab'
            "#
        ));
        assert_true(&format!(
            r"let m=/((?:[a\|])|(?:b))+/{mode}.exec('a|b');m[0]==='a|b'&&m[1]==='b'"
        ));
        assert_true(&format!(
            r"let m=/((?:\|)|(?:a))+/{mode}.exec('|aa');m[0]==='|aa'&&m[1]==='a'"
        ));
        assert_true(&format!(
            r"let m=/((?:^\B.$)|(?:\ba\b))+/{mode}ms.exec('\r\n');m[0]==='\r\n'&&m[1]==='\n'"
        ));
    }
}
