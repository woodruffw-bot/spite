//! Public feature selection through the embedding facade.

use spite::{JsString, Realm, Value};

#[test]
fn annex_b_feature_controls_legacy_globals_through_the_facade() {
    let expected = if cfg!(feature = "annex_b") {
        "function function"
    } else {
        "undefined undefined"
    };
    let value = Realm::default().eval("typeof escape + ' ' + typeof unescape");
    assert_eq!(value, Ok(Value::String(JsString::from(expected))));
}
