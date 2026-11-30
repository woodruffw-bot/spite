//! Noncapturing empty sequences reuse the complete nullable repetition proofs.
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};

use crate::common::assert_true;
use crate::common::regexp_matches::indexed_exec_matrix;

#[test]
fn unicode_noncapturing_empty_sequence_nullable_alternative_results_snapshot() {
    let patterns = [r"(a|(?:)(?:(?:)(?:))){0003,000999999999999999999999999}"]
        .map(|atom| format!("(?<whole>{atom})"));
    let flags = ["dug", "diumg", "divmg", "divy", "dsumg", "disvmy"];
    let inputs = [
        JsString::from("Aaaa\nAA"),
        JsString::from("baaa$\u{200c}"),
        JsString::from("😀??aaſK"),
        JsString::from_code_units(vec![0x61, 0xd800, 0x61, 0xdc00]),
        JsString::from(""),
    ];
    let rows = indexed_exec_matrix(patterns, &flags, inputs);
    insta::assert_snapshot!(rows);
}

#[test]
fn unicode_noncapturing_empty_sequence_nullable_alternative_names_scopes_and_surrogates() {
    assert_true(
        r#"
            let p = '(a|(?:)(?:)){0003,000999999999999999999999999}?',
                r = new RegExp(p, 'dvg'),
                c = new RegExp(r),
                m = c.exec('aaaa');
            c.source === p && c.flags === 'dgv' && m[0] === 'aaa' && m[1] === 'a'
        "#,
    );
}

#[test]
fn unicode_noncapturing_empty_sequence_nullable_alternative_opt_in_work_aborts_before_mutation() {
    let mut realm = Realm::new(Limits {
        max_steps: Some(30000),
        ..Limits::default()
    });
    realm
        .eval(r"let r=/(.|(?:)(?:(?:)(?:))){3,1001}?$/usg,marker=0")
        .unwrap();
    realm
        .eval(r"let text='😀'.repeat(10000);r.lastIndex=1")
        .unwrap();
    assert!(matches!(
        realm.eval("try{r.test(text)}catch(e){marker=1}finally{marker=2}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(
        realm.eval("marker===0&&r.lastIndex===1"),
        Ok(Value::Boolean(true))
    );
}
