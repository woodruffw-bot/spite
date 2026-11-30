//! Public feature selection through the embedding facade.

use spite::{Error, JsString, Realm, Value};

#[test]
fn annex_b_feature_controls_legacy_builtins_through_the_facade() {
    let expected = if cfg!(feature = "annex_b") {
        "function"
    } else {
        "undefined"
    };
    let mut realm = Realm::default();
    for expression in [
        "typeof escape",
        "typeof unescape",
        "typeof String.prototype.substr",
        "typeof String.prototype.anchor",
        "typeof String.prototype.trimLeft",
        "typeof String.prototype.trimRight",
        "typeof Date.prototype.getYear",
        "typeof Date.prototype.setYear",
        "typeof Date.prototype.toGMTString",
        "typeof RegExp.prototype.compile",
    ] {
        assert_eq!(
            realm.eval(expression),
            Ok(Value::String(JsString::from(expected))),
            "{expression}"
        );
    }
}

#[test]
fn annex_b_feature_controls_legacy_syntax_through_the_facade() {
    for source in [
        "<!-- hidden\n7",
        r"/\a/.test('a') ? 7 : 0",
        "if (true) function f() { return 7; } f()",
        "try { throw 0; } catch (x) { var x = 7; x; }",
        "for (var x = 7 in null) {} x",
        "let f = () => 0; try { f() = 9; } catch (e) { e instanceof ReferenceError ? 7 : 0; }",
    ] {
        let result = Realm::default().eval(source);
        if cfg!(feature = "annex_b") {
            assert_eq!(result, Ok(Value::Number(7.0)), "{source}");
        } else {
            assert!(
                matches!(result, Err(Error::Parse(_))),
                "{source}: {result:?}"
            );
        }
    }
}
