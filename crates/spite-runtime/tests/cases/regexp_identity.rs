//! IdentityEscape grammar and its Annex B extension.

use spite_runtime::Realm;

use crate::common::assert_true;

#[test]
fn escaped_punctuation_and_whitespace_match_as_original_literal_characters() {
    assert_true(
        r#"
            let r = /\!\#\%\&\,\:\;\<\=\>\@\`\~/dg,
                m = r.exec('x!#%&,:;<=>@`~');
            m[0] === '!#%&,:;<=>@`~' && m.index === 1 && m.indices[0][1] === 14 && r.lastIndex === 14
        "#,
    );
    assert_true(r"/(?:\!)(?:\ )/.exec('x! ')[0]==='! ' && /\$\-\/\\/.exec('x$-/\\')[0]==='$-/\\'");
    assert_true(
        r#"
            'a b'.split(/\ /).join(',') === 'a,b'
                && 'a!b!'.replaceAll(/\!/g, '-') === 'a-b-'
                && [...'!!'.matchAll(/\!/g)].map(m => m.index).join(',') === '0,1';
        "#,
    );
}

#[test]
fn constructor_escapes_preserve_line_terminators_and_surrogate_code_units() {
    assert_true(
        r#"
            [9, 10, 13, 160, 8232, 8233, 9731, 55296, 56320].every(code => {
                let s = String.fromCharCode(code),
                    r = new RegExp('\\' + s, 'd'),
                    m = r.exec('x' + s);
                return (
                    m[0] === s
                    && m.index === 1
                    && m.indices[0][0] === 1
                    && m.indices[0][1] === 2
                );
            });
        "#,
    );
    assert_true(
        r#"
            let r = new RegExp('\\' + String.fromCharCode(56320), 'd'),
                m = r.exec(String.fromCharCode(55296, 56320));
            m.index === 1
                && m[0] === String.fromCharCode(56320)
                && m.indices[0][1] === 2;
        "#,
    );
}

#[test]
fn legacy_identity_escape_applies_only_to_non_unicode_patterns() {
    assert_true(
        r#"
            ['a', '_', String.fromCharCode(0x200c), String.fromCharCode(0x200d), String.fromCharCode(
                0x301), String.fromCharCode(0x660)].every(s => {
                try {
                    return typeof escape === 'function' && new RegExp('\\' + s).test(s);
                } catch (e) {
                    return typeof escape === 'undefined' && e instanceof SyntaxError;
                }
            })
        "#,
    );
    assert_true(
        r#"
            ['u', 'v'].every(flags => {
                try {
                    new RegExp('\\ ', flags);
                    return false;
                } catch (e) {
                    return e instanceof SyntaxError;
                }
            })
        "#,
    );
    assert_true(r"/\$/.test('$')");
}

#[test]
fn class_quantifiers_assertions_and_backreferences_remain_distinct_from_identity_escapes() {
    assert_true(
        r#"
            /\d/.test('1') && /\d/.exec('d') === null && /\w/.test('a') && /\w/.exec('-') === null && /\s/
                .test(' ') && /\s/.exec('s') === null
        "#,
    );
    assert_true(
        r#"
            /\d\d/.test('11') && !/\d\d/.test('1') && /\w\w/.test('ab') && !/\w\w/.test('a') && /\s\s/
                .test('  ') && !/\s\s/.test(' ')
        "#,
    );
    for source in [
        r"/(?:(?:((?:(?:\d+[a]+){2}){2}){2})|){2,3}/.test('1')",
        r"/(?:(?:((?:(?:\w+[a]+){2}){2}){2})|){2,3}/.test('a')",
        r"/(?:(?:((?:(?:\s+[a]+){2}){2}){2})|){2,3}/.test(' ')",
        r"/(?:(?:((?:(?:a+$b+){2}){2}){2})|){2,3}/.test('ab')",
    ] {
        crate::common::regexp_oracle::assert_matches_reference(&mut Realm::default(), source);
    }
}
