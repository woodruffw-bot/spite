//! Direct PerformEval's caller and declaration semantics (19.2.1.1–3).
use crate::common;
use spite_core::JsString;
use spite_runtime::{Error, Limits, Realm, Value};

use crate::common::assert_true;

#[test]
fn direct_reference_forms_use_caller_bindings_after_all_argument_effects() {
    for call in ["eval", "(eval)", "e\\u0076al"] {
        assert_true(&format!(
            "let x=1;function f(){{let x=7,n=0;return {call}('x+n',n++)===8 && n===1;}}f()"
        ));
    }
    assert_true("let x=1;function f(eval){let x=7;return eval('x')===7;}f(globalThis.eval)");
    assert_true(
        "let x=1;function f(){let x=7;with({eval:globalThis.eval}){return eval('x')===7;}}f()",
    );
    assert_true(
        r#"
            let x = 1;

            function f() {
                let x = 7,
                    indirect = eval;
                return indirect('x') === 1 && globalThis.eval('x') === 1 && eval?.('x') === 1 && eval(
                    'x') === 7;
            }
            f()
        "#,
    );
    assert_true("eval('')===undefined && eval('/*comment*/')===undefined && eval('1;var x;')===1");
}

#[test]
fn regexp_flag_early_errors_throw_before_eval_effects_and_pattern_gaps_remain_host_failures() {
    assert_true(
        "let marker=0;let result=eval('marker=1; /./g.test(0);');marker===1 && result===true",
    );
    for flags in ["G", "gig", "uv", "vu"] {
        assert_true(&format!(
            r#"
                let effects = 0,
                    caught = false;
                try {{
                    eval('effects=1; /./{flags};');
                }} catch (e) {{
                    caught = e instanceof SyntaxError;
                }}
                caught && effects === 0
            "#
        ));
    }
    let mut realm = Realm::default();
    realm.eval("var marker=0;").unwrap();
    realm
        .eval(
            r#"
                try {
                    eval('marker=1; /(?:(?:((?:(?:.a*b*){2}){2}){2}){2})|){2,3}/g.test(0);');
                } catch {
                    marker = 2;
                } finally {
                    marker = 3;
                }
            "#,
        )
        .unwrap();
    assert_eq!(realm.eval("marker"), Ok(Value::Number(3.0)));
}

#[test]
fn regexp_pattern_early_errors_throw_before_eval_effects_without_catching_host_gaps() {
    assert_true(
        "let marker=0;let result=eval('marker=1; /[a-z]/.test(0);');marker===1 && result===false",
    );
    for (pattern, flags) in [
        ("(", ""),
        ("a{2,1}", ""),
        ("(?=a)*", "u"),
        ("(?i-i:a)", ""),
        ("[z-a]", ""),
        ("[a-\\\\d]", "u"),
        ("(?<a>a)(?<a>b)", ""),
        ("(?<42>a)", ""),
    ] {
        assert_true(&format!(
            r#"
                let effects = 0,
                    caught = false;
                try {{
                    eval('effects=1; /{pattern}/{flags};');
                }} catch (e) {{
                    caught = e instanceof SyntaxError;
                }}
                caught && effects === 0
            "#
        ));
    }
    for pattern in [
        "(?:(?:ab|c)*){2}",
        "(?:(?:((?:(?:[a-z]a+b+){2}){2}){2})|){2,3}",
        "(?:(?:(?:(?<a>a)|(?<a>b)(?:\\\\k<a>)+){2})|){2,3}",
    ] {
        let mut realm = Realm::default();
        realm.eval("var marker=0;").unwrap();
        realm.eval(&format!("try{{eval('marker=1; /{pattern}/.test(0);');}}catch{{marker=2;}}finally{{marker=3;}}")).unwrap();
        assert_eq!(realm.eval("marker"), Ok(Value::Number(3.0)));
    }
}

#[test]
fn unicode_class_errors_precede_eval_effects_and_valid_unions_execute() {
    for pattern in ["[z-a]", r"[^\q{}]", r"[a-\d]", "[!!]", "[a&&]", "[a&&b--c]"] {
        let code = format!("effects=1; /{pattern}/v;");
        assert_true(&format!(
            r#"
                let effects = 0,
                    caught = false;
                try {{
                    eval({code:?});
                }} catch (e) {{
                    caught = e instanceof SyntaxError;
                }}
                caught && effects === 0
            "#
        ));
    }
    for (pattern, input, expected) in [
        (r"[^\q{ab}&&a]", "a", true),
        ("[a&&b]", "a", false),
        ("[[a]b]", "a", true),
        ("[[a]b]", "b", true),
        ("[[a]b]", "c", false),
        (r"[\q{a|b}]", "a", true),
        (r"[^\q{a|b}]", "a", false),
    ] {
        let code = format!("marker=1; /{pattern}/v.test('{input}');");
        assert_true(&format!(
            r#"
                let marker = 0,
                    result;
                try {{
                    result = eval({code:?})
                }} catch {{
                    marker = 2
                }} finally {{
                    marker = 3
                }}
                marker === 3 && result === {expected}
            "#
        ));
    }
    {
        let pattern = r"([\u{1f600}])+b";
        let mut realm = Realm::default();
        realm.eval("var marker=0;").unwrap();
        let code = format!("marker=1; /{pattern}/v.test('a');");
        assert_eq!(
            realm.eval(&format!(
                "try{{eval({code:?});}}catch{{marker=2;}}finally{{marker=3;}}"
            )),
            Ok(Value::Boolean(false))
        );
        assert_eq!(realm.eval("marker"), Ok(Value::Number(3.0)));
    }
}

#[test]
fn unicode_property_errors_precede_eval_effects_and_valid_patterns_execute() {
    for (pattern, flags) in [
        (r"\p{Invalid}", "u"),
        (r"\p{WSpace}", "v"),
        (r"\p{Alphabetic=Yes}", "u"),
        (r"\p{sc=Letter}", "v"),
        (r"\P{RGI_Emoji}", "v"),
        (r"[^\p{Basic_Emoji}]", "v"),
        (r"[a-\p{Letter}]", "u"),
    ] {
        let code = format!("effects=1; /{pattern}/{flags};");
        assert_true(&format!(
            r#"
                let effects = 0,
                    caught = false;
                try {{
                    eval({code:?});
                }} catch (e) {{
                    caught = e instanceof SyntaxError;
                }}
                caught && effects === 0
            "#
        ));
    }
    for (pattern, flags, expected) in [
        (r"\p{Script_Extensions=Latin}", "u", true),
        (r"[\P{scx=Latin}]", "u", false),
    ] {
        let code = format!("marker=1; /{pattern}/{flags}.test('a');");
        assert_true(&format!(
            r#"
                let marker = 0,
                    result;
                try {{
                    result = eval({code:?})
                }} catch {{
                    marker = 2
                }} finally {{
                    marker = 3
                }}
                marker === 3 && result === {expected}
            "#
        ));
    }
    for (pattern, flags, expected) in [
        (r"\p{RGI_Emoji}", "v", false),
        (r"[^\p{Basic_Emoji}&&\p{Letter}]", "v", true),
    ] {
        let mut realm = Realm::default();
        realm.eval("var marker=0;").unwrap();
        let code = format!("marker=1; /{pattern}/{flags}.test('a');");
        assert_eq!(
            realm.eval(&format!(
                "try{{eval({code:?});}}catch{{marker=2;}}finally{{marker=3;}}"
            )),
            Ok(Value::Boolean(expected))
        );
        assert_eq!(realm.eval("marker"), Ok(Value::Number(3.0)));
    }
}

#[test]
fn sloppy_declarations_enter_the_caller_variable_environment_and_are_deletable() {
    for body in [
        "var x=delete(x);x===true&&delete x",
        "var x;x=(delete x,7);x===7&&delete x",
        "var x=3;x+=(delete x,4);x===7&&delete x",
        "var x=undefined;x??=(delete x,7);x===7&&delete x",
        r#"
            var x = 3;

            function remove() {
                return delete x;
            }

            function assign() {
                'use strict';
                x = remove();
            }
            var caught = false;
            try {
                assign()
            } catch (e) {
                caught = e instanceof ReferenceError
            }
            caught && x === 19
        "#,
    ] {
        assert_true(&format!(
            "let x=19;function f(){{return eval({body:?})}}f()&&x===19&&!Object.hasOwn(globalThis,'x')"
        ));
    }
    // Destructuring resolves the target after evaluating its RHS, so deletion
    // deliberately exposes the outer binding instead of recreating the old one.
    assert_true(
        r#"
            let x = 19;

            function f() {
                return eval('var x;var [x]=(delete x,[7]);x===7&&!delete x')
            }
            f() && x === 7 && !Object.hasOwn(globalThis, 'x')
        "#,
    );
    assert_true(
        r#"
            function f() {
                eval('var x=7;function g(){return x;}function g(){return x+1;}');
                return x === 7 && g() === 8 && delete x && delete g && typeof x === 'undefined' &&
                    typeof g === 'undefined';
            }
            f() && typeof x === 'undefined' && typeof g === 'undefined'
        "#,
    );
    assert_true(
        r#"
            function f() {
                var x = 3;
                eval('var x;function g(){return 7;}');
                return x === 3 && !delete x && delete g;
            }
            f()
        "#,
    );
    assert_true(
        r#"
            function f(x) {
                eval('var x=7;');
                if (arguments[0] !== 7 || delete x) return false;
                eval('function x(){return 9;}');
                return x() === 9 && arguments[0] === x && !delete x;
            }
            f(3)
        "#,
    );
    assert_true("let x=19;function f(){eval('var x=7;');return x===7;}f() && x===19");
    assert_true(
        r#"
            eval('var x=7;function g(){return x;}');
            Object.getOwnPropertyDescriptor(globalThis, 'x').configurable && delete g && delete x
        "#,
    );
}

#[test]
fn eval_lexicals_are_fresh_with_tdz_and_function_closures_capture_them() {
    assert_true(
        r#"
            function f() {
                let x = 19;
                eval('let x=7;const y=2;function saved(){return x+y;}');
                eval('let x=33;');
                return x === 19 && saved() === 9 && typeof y === 'undefined';
            }
            f()
        "#,
    );
    assert_true(
        r#"
            function f() {
                let x = 7,
                    caught = false;
                try {
                    eval('x;let x;');
                } catch (e) {
                    caught = e instanceof ReferenceError;
                }
                return caught && x === 7;
            }
            f()
        "#,
    );
    assert_true(
        r#"
            function f() {
                let caught = false;
                try {
                    eval('const x=7;x=9;');
                } catch (e) {
                    caught = e instanceof TypeError;
                }
                return caught && typeof x === 'undefined';
            }
            f()
        "#,
    );
    assert_true("function f(){let x=7;return eval('let x=9;()=>x')()===9 && x===7;}f()");
}

#[test]
fn lexical_conflicts_are_checked_before_declarations_and_effects() {
    for body in [
        "var fresh;var x;",
        "function fresh(){};function x(){}",
        "var fresh;{var x;}",
    ] {
        assert_true(&format!(
            r#"
                function f() {{
                    let x = 7,
                        caught = false;
                    try {{
                        eval('{body}globalThis.effect=9;');
                    }} catch (e) {{
                        caught = e instanceof SyntaxError;
                    }}
                    return caught && typeof fresh === 'undefined' && !('effect' in globalThis);
                }}
                f()
            "#
        ));
    }
    assert_true(
        r#"
            let caught = false;
            {
                let x = 7;
                try {
                    eval('var x;');
                } catch (e) {
                    caught = e instanceof SyntaxError;
                }
            }
            caught && !('x' in globalThis)
        "#,
    );
    assert_true(
        r#"
            function f() {
                try {
                    throw 7;
                } catch (error) {
                    let x = error;
                    try {
                        eval('var fresh;var x;');
                    } catch (e) {
                        return e instanceof SyntaxError && typeof fresh === 'undefined' && x === 7;
                    }
                }
            }
            f()
        "#,
    );
    assert_true(
        "function f(){try{eval('var x;');}catch(e){return e instanceof SyntaxError;}let x;}f()",
    );
}

#[test]
fn eval_var_and_function_declarations_cross_catch_parameters_with_annex_b() {
    let mut realm = Realm::default();
    for parameter in ["x", "[x]"] {
        let thrown = if parameter == "x" { "1" } else { "[1]" };
        let result = realm.eval(&format!(
            r#"
                (function() {{
                    let capture;
                    try {{
                        try {{ throw {thrown}; }} catch ({parameter}) {{
                            eval('var x = 2;');
                            capture = () => x;
                            eval('function x() {{ return 3; }}');
                        }}
                        return capture() === 2 && x() === 3;
                    }} catch (error) {{
                        if (!(error instanceof SyntaxError)) throw error;
                        return false;
                    }}
                }})()
            "#
        ));
        assert_eq!(
            result,
            Ok(Value::Boolean(cfg!(feature = "annex_b"))),
            "{parameter}"
        );
    }
}

#[test]
#[cfg(feature = "annex_b")]
fn eval_block_function_write_checks_the_live_global_property() {
    assert_true(
        r#"
            let seen, trace = '';
            const marker = {};
            const original = Object.getPrototypeOf(globalThis);
            const prototype = new Proxy(Object.create(original), {
                has(object, key) {
                    if (key === 'annexAlias') { trace += 'has'; throw marker; }
                    return Reflect.has(object, key);
                },
                set(object, key, value, receiver) {
                    if (key === 'annexAlias') trace += 'set';
                    return Reflect.set(object, key, value, receiver);
                }
            });
            try {
                eval(`
                    delete globalThis.annexAlias;
                    Object.setPrototypeOf(globalThis, prototype);
                    { function annexAlias() {} }
                `);
            } catch (error) {
                seen = error;
            } finally {
                Object.setPrototypeOf(globalThis, original);
            }
            trace === 'has' && seen === marker && !Object.hasOwn(globalThis, 'annexAlias')
        "#,
    );
}

#[test]
#[cfg(feature = "annex_b")]
fn legacy_global_writes_use_lexical_bindings_added_by_reentrant_scripts() {
    let mut realm = Realm::default();
    crate::common::native_host::install_script_evaluator(&mut realm);
    common::assert_true_in(
        &mut realm,
        r#"
            eval(`
                evalTestScript('let annexAlias = 7');
                { function annexAlias() { return 42; } }
            `);
            eval(`
                for (var initialized = (evalTestScript('let initialized = 8'), 9) in null) {}
            `);
            annexAlias() === 42 && globalThis.annexAlias === undefined &&
                initialized === 9 && globalThis.initialized === undefined
        "#,
    );
}

#[test]
fn with_environments_are_skipped_for_conflicts_and_initializers_resolve_live() {
    assert_true(
        r#"
            function f() {
                let object = {
                    x: 3
                };
                with(object) {
                    eval('var x=7;function g(){return x;}');
                }
                return object.x === 7 && x === undefined && g() === 7 && delete x && delete g;
            }
            f()
        "#,
    );
    assert_true(
        r#"
            function f() {
                let count = 0,
                    object = {
                        get x() {
                            count++;
                            return 3;
                        }
                    };
                with(object) {
                    eval('var x;');
                }
                return count === 0 && x === undefined && delete x;
            }
            f()
        "#,
    );
    assert_true(
        r#"
            function f() {
                let object = {
                    x: 3,
                    [Symbol.unscopables]: {
                        x: true
                    }
                };
                with(object) {
                    eval('var x=7;');
                }
                return object.x === 3 && x === 7;
            }
            f()
        "#,
    );
}

#[test]
fn strictness_is_inherited_and_eval_vars_remain_local() {
    assert_true(
        r#"
            function f() {
                'use strict';
                let x = 19;
                let read = eval('var x=7;function g(){return x;}g;');
                return x === 19 && read() === 7 && typeof g === 'undefined';
            }
            f()
        "#,
    );
    assert_true(
        r#"function f(){let x=19;let read=eval('"use strict";var x=7;()=>x;');return x===19 && read()===7;}f()"#,
    );
    for body in [
        "with({}){}",
        "var eval;",
        "var arguments;",
        "010;",
        "'\\1';",
        "delete x;",
    ] {
        assert_true(&format!(
            r#"
                function f() {{
                    'use strict';
                    let caught = false;
                    try {{
                        eval({body:?});
                    }} catch (e) {{
                        caught = e instanceof SyntaxError;
                    }}
                    return caught;
                }}
                f()
            "#
        ));
    }
    assert_true(r#"function f(){'use strict';return eval('this')===undefined;}f()"#);
    assert_true(
        r#"
            function f() {
                'use strict';
                let caught = false;
                try {
                    eval('missing=7;');
                } catch (e) {
                    caught = e instanceof ReferenceError;
                }
                return caught && typeof missing === 'undefined';
            }
            f()
        "#,
    );
}

#[test]
fn parameter_default_eval_uses_separate_parameter_and_body_environments() {
    for function in ["function f", "let f="] {
        let head = if function == "function f" {
            "function f"
        } else {
            "let f="
        };
        let arrow = if function == "function f" { "" } else { "=>" };
        assert_true(&format!(
            "{head}(a=eval('var x=7;'),read=()=>x){arrow}{{var x;return read()===7 && x===undefined && !delete x;}};f() && typeof x==='undefined'"
        ));
        assert_true(&format!(
            "{head}(a=eval('var x=7;')){arrow}{{return x===7 && delete x && typeof x==='undefined';}};f()"
        ));
        assert_true(&format!(
            "{head}(a=eval('var a;')){arrow}{{return false;}};let caught=false;try{{f();}}catch(e){{caught=e instanceof SyntaxError;}}caught"
        ));
    }
    assert_true(
        "function f(a=eval('var x=7;'),read=()=>x){var x=9;return read()===7 && x===9;}f()",
    );
    assert_true("function f(a=7,b=eval('a=9;')){var a;return a===9;}f()");
    assert_true(
        r#"
            function f(a = eval('var arguments;')) {}
            let caught = false;
            try {
                f();
            } catch (e) {
                caught = e instanceof SyntaxError;
            }
            caught
        "#,
    );
    assert_true("function f(...x){eval('var x;');return x[0]===7 && !delete x;}f(7)");
}

#[test]
fn this_and_new_target_follow_the_nearest_non_arrow_function() {
    assert_true(
        "let object={x:7,m(){return eval('this.x')===7 && eval('new.target')===undefined;}};object.m()",
    );
    assert_true(
        r#"
            function F() {
                this.ok = eval('new.target') === F && eval('(()=>new.target)()') === F && (() => eval(
                    'new.target'))() === F;
            }
            new F().ok
        "#,
    );
    assert_true(
        "function f(){return eval('new.target')===undefined && (()=>eval('new.target'))()===undefined;}f()",
    );
    assert_true("let object={x:7,m(){return (()=>eval('this.x'))()===7;}};object.m()");
    for source in [
        "eval('new.target')",
        "(()=>eval('new.target'))()",
        "eval('return 7;')",
        "function f(){eval('return 7;');}f()",
    ] {
        assert_true(&format!(
            "let caught=false;try{{{source};}}catch(e){{caught=e instanceof SyntaxError;}}caught"
        ));
    }
}

#[test]
fn method_super_context_is_inherited_only_through_arrows() {
    for source in [
        "({m(){return eval('super.x');}}).m()===undefined",
        "({m(){return (()=>eval('super.x'))();}}).m()===undefined",
        "({get x(){return eval('super.x');}}).x===undefined",
    ] {
        assert_true(source);
    }
    for source in [
        "eval('super.x')",
        "function f(){eval('super.x');}f()",
        "({m(){return function(){eval('super.x');};}}).m()()",
        "({m(){eval('super()');}}).m()",
    ] {
        assert_true(&format!(
            "let caught=false;try{{{source};}}catch(e){{caught=e instanceof SyntaxError;}}caught"
        ));
    }
}

#[test]
fn nested_eval_and_abrupt_completions_restore_caller_context() {
    assert_true(
        r#"
            function f() {
                let x = 7;
                eval('eval("var y=9;");');
                return x === 7 && y === 9 && delete y;
            }
            f() && typeof y === 'undefined'
        "#,
    );
    assert_true(
        r#"
            function f() {
                'use strict';
                let x = 7;
                try {
                    eval('throw 9;');
                } catch (e) {
                    if (e !== 9) return false;
                }
                let caught = false;
                try {
                    missing = 1;
                } catch (e) {
                    caught = e instanceof ReferenceError;
                }
                return caught && x === 7;
            }
            f()
        "#,
    );
    assert_true(
        r#"
            function f() {
                let x = 7;
                try {
                    eval('"use strict";throw 9;');
                } catch (e) {
                    if (e !== 9) return false;
                }
                eval('var y=3;');
                return x === 7 && y === 3 && delete y;
            }
            f()
        "#,
    );
    assert_true(
        r#"
            function f() {
                let saved;
                try {
                    eval('let x=7;saved=()=>x;throw 9;');
                } catch (e) {
                    if (e !== 9) return false;
                }
                return saved;
            }
            f()() === 7
        "#,
    );
    assert_true(
        r#"
            function f() {
                let caught = false;
                try {
                    eval('var effect=7;throw 9;');
                } catch (e) {
                    caught = e === 9;
                }
                return caught && effect === 7;
            }
            f()
        "#,
    );
}

#[test]
fn utf16_source_and_captured_environments_survive_collection() {
    let mut realm = Realm::default();
    realm
        .eval(
            r#"
                function make() {
                    let text = '\uD800',
                        generated = eval("function f(){return '" + text + "';}f;");
                    return generated;
                }
                let saved = make();
                delete make;
                let object = {
                    m() {
                        return () => eval('new.target');
                    }
                };
                let arrow = object.m();
                object = null;
            "#,
        )
        .unwrap();
    realm.collect(usize::MAX).unwrap();
    assert_eq!(
        realm.eval("saved()"),
        Ok(Value::String(JsString::from_code_units(vec![0xd800])))
    );
    assert_true(
        r#"let text='\uD800';let result=eval("function f(){return '"+text+"';}f;");result.toString()==="function f(){return '"+text+"';}""#,
    );
    assert_eq!(realm.eval("arrow()===undefined"), Ok(Value::Boolean(true)));
}

#[test]
fn direct_eval_shares_opt_in_limits_and_restores_state_after_host_failures() {
    assert_true("eval('/*'+'a'.repeat(1050000)+'*/7;')===7");
    for (limits, source) in [
        (
            Limits {
                max_steps: Some(10000),
                ..Limits::default()
            },
            "try{eval('while(true){}');}catch{marker=1;}finally{marker=2;}",
        ),
        (
            Limits {
                max_source_bytes: Some(180),
                ..Limits::default()
            },
            "try{eval('/*'+'a'.repeat(200)+'*/7;');}catch{marker=1;}finally{marker=2;}",
        ),
        (
            Limits {
                max_heap_entries: Some(common::REALM_ENTRIES),
                ..Limits::default()
            },
            "try{eval('7;');}catch{marker=1;}finally{marker=2;}",
        ),
    ] {
        let mut realm = Realm::new(limits);
        realm.eval("var marker=0;").unwrap();
        assert!(
            matches!(realm.eval(source), Err(Error::Limit { .. })),
            "{limits:?}"
        );
        assert_eq!(realm.eval("marker"), Ok(Value::Number(0.0)));
    }
    let mut realm = Realm::default();
    realm.eval("var marker=0,code='eval(code)';").unwrap();
    assert!(matches!(
        realm.eval("try{eval(code);}catch{marker=1;}finally{marker=2;}"),
        Err(Error::Limit { .. })
    ));
    assert_eq!(realm.eval("marker"), Ok(Value::Number(0.0)));
    assert_eq!(realm.eval("eval('7')"), Ok(Value::Number(7.0)));
}
