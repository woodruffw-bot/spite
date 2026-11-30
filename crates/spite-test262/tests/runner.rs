//! Phase matching, realm isolation, and non-passing infrastructure outcomes.

use spite_core::Span;
use spite_runtime::{Error, ExceptionKind, Limits, Realm, Value};
use spite_test262::{Mode, ModuleSource, Outcome, ParseExpectation, Runner, Stage};

fn source(metadata: &str, body: &str) -> String {
    format!("/*---\n{metadata}\n---*/\n{body}")
}
fn raw(body: &str) -> Outcome {
    Runner::default()
        .run(&source("flags: [raw]", body), None, |_| {
            panic!("raw test loaded harness")
        })
        .unwrap()
        .remove(0)
        .outcome
}
fn negative(phase: &str, error_type: &str, body: &str) -> Outcome {
    Runner::default()
        .run(
            &source(
                &format!("flags: [raw]\nnegative:\n  phase: {phase}\n  type: {error_type}"),
                body,
            ),
            None,
            |_| panic!("raw test loaded harness"),
        )
        .unwrap()
        .remove(0)
        .outcome
}

#[test]
fn unavailable_child_globals_cannot_satisfy_runtime_type_error_negatives() {
    for operation in [
        "child.$DONE()",
        "Reflect.get(child,'$DONE')()",
        "(new Proxy(child,{})).$DONE()",
    ] {
        let outcome = negative(
            "runtime",
            "TypeError",
            &format!("const child=$262.createRealm().global;{operation}"),
        );
        assert!(
            matches!(
                outcome,
                Outcome::Unsupported {
                    stage: Stage::Runtime,
                    ..
                }
            ),
            "{operation}: {outcome:?}"
        );
    }
}

#[test]
fn default_execution_has_no_work_cutoff() {
    assert_eq!(
        raw("if('a'.repeat(2000).indexOf('a'.repeat(999)+'b')!==-1)throw 1;"),
        Outcome::Passed
    );
}

#[test]
fn runtime_negatives_match_both_phase_and_error_type() {
    for (body, kind) in [
        ("missing", "ReferenceError"),
        ("1n + 1", "TypeError"),
        ("1n / 0n", "RangeError"),
        ("let Infinity;", "SyntaxError"),
    ] {
        assert_eq!(negative("runtime", kind, body), Outcome::Passed);
        assert!(matches!(
            negative("runtime", "Test262Error", body),
            Outcome::Failed {
                stage: Stage::Runtime,
                ..
            }
        ));
        assert!(matches!(
            negative("parse", kind, body),
            Outcome::Failed {
                stage: Stage::Parse,
                ..
            }
        ));
        assert!(matches!(
            raw(body),
            Outcome::Failed {
                stage: Stage::Runtime,
                ..
            }
        ));
    }
    assert!(matches!(
        negative("runtime", "SyntaxError", "const x;"),
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    ));
    assert!(matches!(
        negative("runtime", "ReferenceError", "1"),
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
    assert!(matches!(
        negative("runtime", "ReferenceError", "throw 'ReferenceError'"),
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
    assert_eq!(raw("let x = 1n; x += 2n;"), Outcome::Passed);
}

#[test]
fn runtime_negatives_inspect_explicit_errors_rethrows_and_current_constructor_names() {
    for (body, name) in [
        ("throw new Error('explicit')", "Error"),
        ("throw new TypeError('explicit')", "TypeError"),
        ("try{+1n;}catch(e){throw e;}", "TypeError"),
        (
            "TypeError.prototype.constructor=RangeError;+1n",
            "RangeError",
        ),
        (
            "TypeError.prototype.constructor={name:'Custom'};+1n",
            "Custom",
        ),
        (
            "let T=TypeError;delete globalThis.TypeError;throw T('saved')",
            "TypeError",
        ),
    ] {
        assert_eq!(negative("runtime", name, body), Outcome::Passed, "{body}");
        assert!(
            matches!(
                negative("runtime", "WrongError", body),
                Outcome::Failed {
                    stage: Stage::Runtime,
                    ..
                }
            ),
            "{body}"
        );
        assert!(
            matches!(
                raw(body),
                Outcome::Failed {
                    stage: Stage::Runtime,
                    ..
                }
            ),
            "{body}"
        );
    }
    for body in [
        "throw 1",
        "throw null",
        "throw {__proto__:null,name:'TypeError'}",
        "throw {constructor:undefined}",
        "throw {constructor:{name:123}}",
        "TypeError.prototype.constructor=null;+1n",
    ] {
        assert!(
            matches!(
                negative("runtime", "TypeError", body),
                Outcome::Failed {
                    stage: Stage::Runtime,
                    ..
                }
            ),
            "{body}"
        );
    }
    // A name property on the thrown object is not its constructor's name.
    assert!(matches!(
        negative("runtime", "TypeError", "throw {name:'TypeError'}"),
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
}

#[test]
fn parse_negatives_require_the_reviewed_rejection_in_every_mode() {
    let original = source("negative:\n  phase: parse\n  type: SyntaxError", "@");
    let offset = original.find('@').unwrap();
    let mut review = ParseExpectation {
        span: Span::new(offset, offset + 1),
        message: "unexpected character".into(),
    };
    let run = |review: Option<&ParseExpectation>| {
        Runner::default()
            .run(&original, review, |_| {
                panic!("parse-negative loaded harness")
            })
            .unwrap()
    };
    let cases = run(Some(&review));
    assert_eq!(
        cases.iter().map(|case| case.mode).collect::<Vec<_>>(),
        [Mode::Script, Mode::StrictScript]
    );
    assert!(cases.iter().all(|case| case.outcome == Outcome::Passed));
    assert!(
        run(None)
            .iter()
            .all(|case| matches!(case.outcome, Outcome::UnverifiedSyntax(_)))
    );
    review.message = "unrelated syntax error".into();
    assert!(run(Some(&review)).iter().all(|case| matches!(
        case.outcome,
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    )));
    review.message = "unexpected character".into();
    review.span = Span::new(0, 1);
    assert!(run(Some(&review)).iter().all(|case| matches!(
        case.outcome,
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    )));
    assert!(matches!(
        negative("parse", "TypeError", "@"),
        Outcome::Failed { .. }
    ));
}

#[test]
fn unsupported_and_limits_are_never_negative_passes() {
    // A newly supported production must now fail a parse-negative expectation.
    assert!(matches!(
        negative("parse", "SyntaxError", "function f() {}"),
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    ));
    assert!(matches!(
        negative("parse", "SyntaxError", "function* f() {}"),
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    ));
    assert!(matches!(
        negative("parse", "SyntaxError", "async function* f() {}"),
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    ));
    assert!(matches!(
        negative("runtime", "TypeError", "async function* f() {}"),
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
    assert!(matches!(
        negative("runtime", "TypeError", "async function* f() {};f()"),
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
    assert!(matches!(
        negative(
            "runtime",
            "TypeError",
            "async function* f(){yield*[]};f().next()"
        ),
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
    assert!(matches!(
        negative("runtime", "TypeError", "$DONE"),
        Outcome::Unsupported {
            stage: Stage::Runtime,
            ..
        }
    ));
    assert!(matches!(
        negative(
            "parse",
            "SyntaxError",
            "async function f(){await using value=null}"
        ),
        Outcome::Unsupported {
            stage: Stage::Parse,
            ..
        }
    ));
    assert!(matches!(
        negative("runtime", "ReferenceError", "$DONE"),
        Outcome::Unsupported {
            stage: Stage::Runtime,
            ..
        }
    ));
    let runner = Runner {
        limits: Limits {
            max_steps: Some(20),
            ..Limits::default()
        },
    };
    let original = source(
        "flags: [raw]\nnegative:\n  phase: runtime\n  type: RangeError",
        "while (true) {}",
    );
    assert!(matches!(
        runner.run(&original, None, |_| unreachable!()).unwrap()[0].outcome,
        Outcome::Limit {
            // The same small allowance now expires during native host setup.
            stage: Stage::Harness,
            ..
        }
    ));
    let runner = Runner {
        limits: Limits {
            max_source_bytes: Some(1024),
            ..runner.limits
        },
    };
    let oversized = source(
        "flags: [raw]\nnegative:\n  phase: parse\n  type: SyntaxError",
        &" ".repeat(1024),
    );
    assert!(matches!(
        runner.run(&oversized, None, |_| unreachable!()).unwrap()[0].outcome,
        Outcome::Limit {
            stage: Stage::Parse,
            ..
        }
    ));
}

#[test]
fn variants_are_isolated_and_strict_prefix_is_effective() {
    let original = source("description: independent realms", "let once = 1; once = 2;");
    let mut loads = Vec::new();
    let cases = Runner::default()
        .run(&original, None, |name| {
            loads.push(name.to_owned());
            Ok(String::new())
        })
        .unwrap();
    assert!(cases.iter().all(|case| case.outcome == Outcome::Passed));
    assert_eq!(loads, ["assert.js", "sta.js", "assert.js", "sta.js"]);
    let cases = Runner::default()
        .run(
            &source("description: strict test", "unbound = 1;"),
            None,
            |_| Ok(String::new()),
        )
        .unwrap();
    assert_eq!(cases[0].outcome, Outcome::Passed);
    assert!(matches!(
        cases[1].outcome,
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
}

#[test]
fn harness_runs_in_order_in_the_same_realm_but_its_errors_are_setup_failures() {
    let original = source(
        "flags: [noStrict]\nincludes: [first.js, second.js]",
        "if (order !== 'as12') throw order;",
    );
    let cases = Runner::default()
        .run(&original, None, |name| {
            Ok(match name {
                "assert.js" => "let order = 'a';",
                "sta.js" => "order += 's';",
                "first.js" => "order += '1';",
                "second.js" => "order += '2';",
                _ => unreachable!(),
            }
            .into())
        })
        .unwrap();
    assert_eq!(cases[0].outcome, Outcome::Passed);
    let original = source(
        "flags: [noStrict]\nnegative:\n  phase: runtime\n  type: ReferenceError",
        "missing",
    );
    for harness in ["missing", "throw 'failure'", "const x;"] {
        let cases = Runner::default()
            .run(&original, None, |_| Ok(harness.into()))
            .unwrap();
        assert!(matches!(cases[0].outcome, Outcome::SetupFailure(_)));
    }
    let cases = Runner::default()
        .run(&original, None, |_| Err("file unavailable".into()))
        .unwrap();
    assert!(matches!(cases[0].outcome, Outcome::SetupFailure(_)));
    let cases = Runner::default()
        .run(&original, None, |_| Ok("function* f() {}".into()))
        .unwrap();
    assert_eq!(cases[0].outcome, Outcome::Passed);
    let cases = Runner::default()
        .run(&original, None, |_| Ok("async function* f() {}".into()))
        .unwrap();
    assert_eq!(cases[0].outcome, Outcome::Passed);
    let cases = Runner::default()
        .run(&original, None, |_| Ok("$DONE".into()))
        .unwrap();
    assert!(matches!(
        cases[0].outcome,
        Outcome::Unsupported {
            stage: Stage::Harness,
            ..
        }
    ));
    let runner = Runner {
        limits: Limits {
            max_steps: Some(20),
            ..Limits::default()
        },
    };
    let cases = runner
        .run(&original, None, |_| Ok("while (true) {}".into()))
        .unwrap();
    assert!(matches!(
        cases[0].outcome,
        Outcome::Limit {
            stage: Stage::Harness,
            ..
        }
    ));
}

#[test]
fn unsupported_host_helpers_never_appear_missing_or_undefined() {
    for body in [
        "$DONE",
        "typeof $DONE",
        "$262.AbstractModuleSource",
        "typeof $262.AbstractModuleSource",
        "delete $DONE",
        "$DONE = 1",
        "var $DONE",
    ] {
        assert!(
            matches!(
                negative("runtime", "ReferenceError", body),
                Outcome::Unsupported {
                    stage: Stage::Runtime,
                    ..
                }
            ),
            "{body}"
        );
    }
    assert_eq!(
        raw("let print = 1; let $262 = 2; if (print + $262 !== 3) throw 0;"),
        Outcome::Passed
    );
    assert_eq!(
        raw("if($262.global!==globalThis||typeof $262.detachArrayBuffer!=='function')throw 1"),
        Outcome::Passed
    );
    assert!(matches!(
        Realm::default().eval("print"),
        Err(Error::Exception {
            kind: ExceptionKind::ReferenceError,
            ..
        })
    ));
    assert!(matches!(
        Realm::default().eval("$262"),
        Err(Error::Exception {
            kind: ExceptionKind::ReferenceError,
            ..
        })
    ));
    let mut realm = Realm::default();
    realm.reserve_unsupported_global("Infinity");
    assert_eq!(realm.eval("Infinity"), Ok(Value::Number(f64::INFINITY)));
}

#[test]
fn nonsuspending_agent_flag_runs_real_wait_validation_and_exception_checks() {
    let body = "let caught=false;try{Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,0)}catch(e){caught=e instanceof TypeError}if(!caught)throw 7";
    let cases = Runner::default()
        .run(&source("flags: [CanBlockIsFalse]", body), None, |_| {
            Ok("".into())
        })
        .unwrap();
    assert!(
        cases
            .iter()
            .all(|case| matches!(case.outcome, Outcome::Passed)),
        "{cases:?}"
    );
    for (body, passed) in [
        (
            "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,0)",
            true,
        ),
        ("throw new RangeError()", false),
    ] {
        let cases = Runner::default()
            .run(
                &source(
                    "flags: [CanBlockIsFalse]\nnegative:\n  phase: runtime\n  type: TypeError",
                    body,
                ),
                None,
                |_| Ok("".into()),
            )
            .unwrap();
        assert_eq!(
            cases
                .iter()
                .all(|case| matches!(case.outcome, Outcome::Passed)),
            passed,
            "{cases:?}"
        );
    }
}

#[test]
fn suspending_agent_flags_run_real_waits_and_preserve_negative_accounting() {
    let run = |metadata: &str, body: &str| {
        Runner::default()
            .run(&source(metadata, body), None, |_| Ok("".into()))
            .unwrap()
    };
    for flags in [
        "[]",
        "[CanBlockIsTrue]",
        "[CanBlockIsTrue, module]",
        "[CanBlockIsTrue, raw]",
    ] {
        let cases = run(
            &format!("flags: {flags}"),
            "let a=new Int32Array(new SharedArrayBuffer(8)),b=new BigInt64Array(a.buffer);if(Atomics.wait(a,0,1,1)!=='not-equal'||Atomics.wait(a,0,0,0)!=='timed-out'||Atomics.wait(b,0,0n,true)!=='timed-out')throw 7",
        );
        assert!(
            cases
                .iter()
                .all(|case| matches!(case.outcome, Outcome::Passed)),
            "{cases:?}"
        );
    }
    for (body, passed) in [
        ("Atomics.wait(new Int32Array(4),0,0,0)", true),
        (
            "Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,0)",
            false,
        ),
    ] {
        let cases = run(
            "flags: [CanBlockIsTrue]\nnegative:\n  phase: runtime\n  type: TypeError",
            body,
        );
        assert_eq!(
            cases
                .iter()
                .all(|case| matches!(case.outcome, Outcome::Passed)),
            passed,
            "{cases:?}"
        );
    }
    let cases = run(
        "flags: [CanBlockIsTrue]\nnegative:\n  phase: runtime\n  type: TypeError",
        "try{$262.createRealm().AbstractModuleSource}catch(e){throw new TypeError()}finally{throw new TypeError()}",
    );
    assert!(
        cases
            .iter()
            .all(|case| matches!(case.outcome, Outcome::Unsupported { .. })),
        "{cases:?}"
    );
}

#[test]
fn runtime_modes_and_unsafe_harness_paths_are_classified() {
    let cases = Runner::default()
        .run(&source("flags: [async, raw]", "throw 7"), None, |_| {
            panic!("raw test loaded harness")
        })
        .unwrap();
    assert!(cases.iter().all(|case| matches!(
        case.outcome,
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    )));
    for flags in ["[module]", "[module, raw]"] {
        let cases = Runner::default()
            .run(&source(&format!("flags: {flags}"), "throw 7"), None, |_| {
                Ok("".into())
            })
            .unwrap();
        assert!(cases.iter().all(|case| matches!(
            case.outcome,
            Outcome::Failed {
                stage: Stage::Runtime,
                ..
            }
        )));
    }
    for path in [
        "../secret.js",
        "/tmp/secret.js",
        "sub/../../secret.js",
        "sub//file.js",
    ] {
        let cases = Runner::default()
            .run(&source(&format!("includes: [{path}]"), "1"), None, |_| {
                panic!("unsafe include loaded harness")
            })
            .unwrap();
        assert!(
            cases
                .iter()
                .all(|case| matches!(case.outcome, Outcome::SetupFailure(_)))
        );
    }
}

#[test]
fn raw_async_scripts_keep_source_and_require_one_print_completion() {
    let original = "#!/usr/bin/env js\n/*---\nflags: [raw, async]\n---*/\n\
        if((function(){return this})()!==globalThis)throw 1;\n\
        if(Reflect.ownKeys(globalThis).includes('assert')||Reflect.ownKeys(globalThis).includes('$DONE'))throw 2;\n\
        let pd=Object.getOwnPropertyDescriptor(globalThis,'print');\n\
        if(!pd.writable||pd.enumerable||!pd.configurable||pd.value!==globalThis.print)throw 3;\n\
        let print=7;Promise.resolve().then(()=>globalThis.print('Test262:AsyncTestComplete'));";
    let cases = Runner::default()
        .run(original, None, |_| panic!("raw test loaded harness"))
        .unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].mode, Mode::Script);
    assert_eq!(cases[0].outcome, Outcome::Passed);
    for (body, passed) in [
        ("print('Test262:AsyncTestComplete')", true),
        (
            "(async()=>{await 0;print('Test262:AsyncTestComplete')})()",
            true,
        ),
        (
            "let $DONE=()=>print('Test262:AsyncTestComplete');Promise.resolve().then($DONE)",
            true,
        ),
        (
            "try{print({toString(){throw 7}})}catch(e){if(e!==7)throw e}print('Test262:AsyncTestComplete')",
            true,
        ),
        (
            "try{print({toString(){print('Test262:AsyncTestComplete');throw 7}})}catch(e){if(e!==7)throw e}",
            true,
        ),
        (
            "print('Test262:AsyncTestComplete');try{print({toString(){throw 7}})}catch{}print('Test262:AsyncTestFailure: must be observed')",
            false,
        ),
        (
            "print('Test262:AsyncTestComplete');try{print({toString(){throw 7}})}catch{}print('Test262:AsyncTestComplete')",
            false,
        ),
        (
            "print({toString(){print('Test262:AsyncTestComplete');return 'Test262:AsyncTestComplete'}})",
            false,
        ),
        ("1", false),
        (
            "print('Test262:AsyncTestComplete');print('Test262:AsyncTestComplete')",
            false,
        ),
        (
            "print('Test262:AsyncTestComplete');Promise.resolve().then(()=>print('Test262:AsyncTestComplete'))",
            false,
        ),
        ("print('Test262:AsyncTestFailure:TypeError: failed')", false),
    ] {
        let cases = Runner::default()
            .run(&source("flags: [raw, async]", body), None, |_| {
                panic!("raw test loaded harness")
            })
            .unwrap();
        assert_eq!(cases.len(), 1);
        if passed {
            assert_eq!(cases[0].outcome, Outcome::Passed, "{body}");
        } else {
            assert!(
                matches!(
                    cases[0].outcome,
                    Outcome::Failed {
                        stage: Stage::Runtime,
                        ..
                    }
                ),
                "{body}: {cases:?}"
            );
        }
    }
}

#[test]
fn raw_async_failures_keep_language_host_and_printed_outcomes_separate() {
    for (body, kind) in [
        ("throw new TypeError()", 0),
        (
            "print('Test262:AsyncTestComplete');throw new TypeError()",
            0,
        ),
        ("print('diagnostic');throw new TypeError()", 0),
        ("print('Test262:AsyncTestFailure:TypeError: failed')", 1),
        (
            "print('Test262:AsyncTestFailure: explicit failure');throw new TypeError()",
            1,
        ),
        (
            "print('Test262:AsyncTestComplete');print('Test262:AsyncTestComplete');throw new TypeError()",
            1,
        ),
        (
            "throw {get constructor(){print('Test262:AsyncTestFailure: constructor');return TypeError}}",
            1,
        ),
        (
            "throw {constructor:{get name(){print('Test262:AsyncTestFailure: name');return 'TypeError'}}}",
            1,
        ),
        ("$DONE()", 2),
        ("print('Test262:AsyncTestFailure: failed');$DONE()", 2),
        (
            "throw {get constructor(){print('Test262:AsyncTestFailure: failed');$DONE()}}",
            2,
        ),
    ] {
        let error_type = if kind == 2 {
            "ReferenceError"
        } else {
            "TypeError"
        };
        let metadata =
            format!("flags: [raw, async]\nnegative:\n  phase: runtime\n  type: {error_type}");
        let cases = Runner::default()
            .run(&source(&metadata, body), None, |_| {
                panic!("raw test loaded harness")
            })
            .unwrap();
        assert_eq!(cases.len(), 1);
        match kind {
            0 => assert_eq!(cases[0].outcome, Outcome::Passed),
            1 => assert!(matches!(
                cases[0].outcome,
                Outcome::Failed {
                    stage: Stage::Runtime,
                    ..
                }
            )),
            2 => assert!(matches!(
                cases[0].outcome,
                Outcome::Unsupported {
                    stage: Stage::Runtime,
                    ..
                }
            )),
            _ => unreachable!(),
        }
    }
    for prefix in ["", "print('Test262:AsyncTestFailure: failed');"] {
        let cases = Runner {
            limits: Limits {
                max_steps: Some(100_000),
                ..Limits::default()
            },
        }
        .run(
            &source(
                "flags: [raw, async]\nnegative:\n  phase: runtime\n  type: TypeError",
                &format!("{prefix}Promise.resolve().then(()=>{{while(true){{}}}})"),
            ),
            None,
            |_| panic!("raw test loaded harness"),
        )
        .unwrap();
        assert_eq!(cases.len(), 1);
        assert!(
            matches!(
                cases[0].outcome,
                Outcome::Limit {
                    stage: Stage::Runtime,
                    ..
                }
            ),
            "{cases:?}"
        );
    }
}

#[test]
fn raw_async_modules_await_without_harness_injection() {
    for (body, passed) in [
        ("await 0;throw new TypeError()", true),
        (
            "await 0;print('Test262:AsyncTestFailure: rejected');throw new TypeError()",
            false,
        ),
        (
            "await 0;throw {get constructor(){print('Test262:AsyncTestFailure: constructor');return TypeError}}",
            false,
        ),
    ] {
        let cases = Runner::default()
            .run(
                &source(
                    "flags: [module, raw, async]\nnegative:\n  phase: runtime\n  type: TypeError",
                    body,
                ),
                None,
                |_| panic!("raw test loaded harness"),
            )
            .unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].mode, Mode::Module);
        if passed {
            assert_eq!(cases[0].outcome, Outcome::Passed);
        } else {
            assert!(
                matches!(
                    cases[0].outcome,
                    Outcome::Failed {
                        stage: Stage::Runtime,
                        ..
                    }
                ),
                "{body}: {cases:?}"
            );
        }
    }
    for (body, passed) in [
        (
            "if(this!==undefined)throw 1;await 0;print('Test262:AsyncTestComplete')",
            true,
        ),
        ("await new Promise(()=>{})", false),
        ("await 0", false),
    ] {
        let cases = Runner::default()
            .run(&source("flags: [module, raw, async]", body), None, |_| {
                panic!("raw test loaded harness")
            })
            .unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].mode, Mode::Module);
        if passed {
            assert_eq!(cases[0].outcome, Outcome::Passed);
        } else {
            assert!(
                matches!(
                    cases[0].outcome,
                    Outcome::Failed {
                        stage: Stage::Runtime,
                        ..
                    }
                ),
                "{body}: {cases:?}"
            );
        }
    }
    for (flags, body, dependency, passed) in [
        (
            "flags: [raw, async]",
            "import('leaf').then(ns=>{if(ns.value!==42)throw 1;print('Test262:AsyncTestComplete')})",
            "export const value=42",
            true,
        ),
        (
            "flags: [module, raw, async]",
            "import{value}from'leaf';if(value!==42)throw 1;await 0;print('Test262:AsyncTestComplete')",
            "await 0;export const value=42",
            true,
        ),
        (
            "flags: [module, raw, async]",
            "import{value}from'leaf';print('Test262:AsyncTestComplete')",
            "print('Test262:AsyncTestComplete');export const value=42",
            false,
        ),
    ] {
        let cases = Runner::default()
            .run_with_module_loader(
                &source(flags, body),
                None,
                "root",
                |_| panic!("raw test loaded harness"),
                |referrer, request| {
                    assert_eq!(referrer, "root");
                    assert_eq!(request.specifier.to_utf8().unwrap(), "leaf");
                    Ok(ModuleSource {
                        identifier: "leaf".into(),
                        source: dependency.into(),
                    })
                },
            )
            .unwrap();
        assert_eq!(cases.len(), 1);
        if passed {
            assert_eq!(cases[0].outcome, Outcome::Passed, "{body}");
        } else {
            assert!(
                matches!(
                    cases[0].outcome,
                    Outcome::Failed {
                        stage: Stage::Runtime,
                        ..
                    }
                ),
                "{cases:?}"
            );
        }
    }
}

#[test]
fn outcome_snapshot_keeps_non_passing_categories_visible() {
    let outcomes = [
        raw("1"),
        raw("throw 1"),
        negative("runtime", "ReferenceError", "$DONE"),
        negative("parse", "SyntaxError", "@"),
    ];
    insta::assert_debug_snapshot!(outcomes, @r#"
        [
            Passed,
            Failed {
                stage: Runtime,
                message: "uncaught throw: 1",
            },
            Unsupported {
                stage: Runtime,
                message: "Unsupported at 75..80: $DONE is not implemented",
            },
            UnverifiedSyntax(
                Diagnostic {
                    kind: Syntax,
                    span: Span {
                        start: 70,
                        end: 71,
                    },
                    message: "unexpected character",
                },
            ),
        ]
        "#);
}

#[test]
fn module_parse_negatives_require_the_exact_module_goal_rejection_without_a_script_prefix() {
    let text = source(
        "flags: [module]\nnegative:\n  phase: parse\n  type: SyntaxError",
        "import.meta = 1",
    );
    let start = text.rfind("import.meta").unwrap();
    let review = ParseExpectation {
        span: Span::new(start, start + 11),
        message: "invalid assignment target".into(),
    };
    let run = |review: Option<&ParseExpectation>| {
        Runner::default()
            .run(&text, review, |_| {
                panic!("Module parse test loaded harness")
            })
            .unwrap()
            .remove(0)
    };
    let case = run(Some(&review));
    assert_eq!(case.mode, Mode::Module);
    assert_eq!(case.outcome, Outcome::Passed);
    assert!(matches!(run(None).outcome, Outcome::UnverifiedSyntax(_)));
    let mismatched = ParseExpectation {
        span: Span::new(start + 14, start + 25),
        ..review
    };
    assert!(matches!(
        run(Some(&mismatched)).outcome,
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    ));
}

#[test]
fn valid_modules_and_unimplemented_declarations_never_satisfy_parse_negatives() {
    for body in [
        "import.meta",
        "await 1",
        "using value=null",
        "import 'source'",
        "export {}",
        "export var value",
        "export function value(){}",
        "export default 1",
        "export default function(){}",
        "export default async function* gap(){}",
    ] {
        let text = source(
            "flags: [module]\nnegative:\n  phase: parse\n  type: SyntaxError",
            body,
        );
        let cases = Runner::default()
            .run(&text, None, |_| panic!("Module negative loaded harness"))
            .unwrap();
        assert!(matches!(
            cases[0].outcome,
            Outcome::Failed {
                stage: Stage::Parse,
                ..
            }
        ));
    }
    {
        let body = "await using value=null";
        let text = source(
            "flags: [module]\nnegative:\n  phase: parse\n  type: SyntaxError",
            body,
        );
        let cases = Runner::default()
            .run(&text, None, |_| panic!("unsupported Module loaded harness"))
            .unwrap();
        assert!(matches!(
            cases[0].outcome,
            Outcome::Unsupported {
                stage: Stage::Parse,
                ..
            }
        ));
    }
    let text = source("flags: [module]", "throw 7");
    let cases = Runner::default()
        .run(&text, None, |_| Ok("".into()))
        .unwrap();
    assert!(matches!(
        cases[0].outcome,
        Outcome::Failed {
            stage: Stage::Runtime,
            ..
        }
    ));
}

#[test]
fn module_source_limits_and_phase_mismatches_preserve_nonpassing_outcomes() {
    let text = source(
        "flags: [module]\nnegative:\n  phase: parse\n  type: SyntaxError",
        "import.meta = 1",
    );
    let runner = Runner {
        limits: Limits {
            max_source_bytes: Some(text.len() - 1),
            ..Default::default()
        },
    };
    assert!(matches!(
        runner
            .run(&text, None, |_| panic!("limited Module loaded harness"))
            .unwrap()[0]
            .outcome,
        Outcome::Limit {
            stage: Stage::Parse,
            ..
        }
    ));
    let text = source(
        "flags: [module]\nnegative:\n  phase: runtime\n  type: SyntaxError",
        "with({}){}",
    );
    assert!(matches!(
        Runner::default()
            .run(&text, None, |_| panic!(
                "Module phase mismatch loaded harness"
            ))
            .unwrap()[0]
            .outcome,
        Outcome::Failed {
            stage: Stage::Parse,
            ..
        }
    ));
}

#[test]
fn module_evaluation_checks_await_rejection_pending_jobs_and_async_completion() {
    for (frontmatter, body, passes) in [
        ("flags: [module]", "export default 1", true),
        ("flags: [module]", "import.meta", true),
        (
            "flags: [module]\nnegative:\n  phase: runtime\n  type: TypeError",
            "export default 1",
            false,
        ),
        (
            "flags: [module]",
            "await Promise.resolve(1);export let x=2",
            true,
        ),
        (
            "flags: [module]\nnegative:\n  phase: runtime\n  type: TypeError",
            "await Promise.reject(new TypeError())",
            true,
        ),
        ("flags: [module]", "await new Promise(()=>{})", false),
        ("flags: [module, async]", "await 1;$DONE()", true),
        ("flags: [module, async]", "await 1", false),
        (
            "flags: [module, async]",
            "$DONE();await new Promise(()=>{})",
            false,
        ),
    ] {
        let cases = Runner::default().run(&source(frontmatter, body), None, |name| {
            if name=="doneprintHandle.js" {
                Ok("function $DONE(error){print(error ? 'Test262:AsyncTestFailure: '+error : 'Test262:AsyncTestComplete')}".into())
            } else { Ok("".into()) }
        }).unwrap();
        assert_eq!(
            cases[0].outcome == Outcome::Passed,
            passes,
            "{body}: {:?}",
            cases[0].outcome
        );
    }
    for body in ["import 'other'", "await $DONE"] {
        let cases = Runner::default()
            .run(
                &source(
                    "flags: [module]\nnegative:\n  phase: runtime\n  type: TypeError",
                    body,
                ),
                None,
                |_| Ok("".into()),
            )
            .unwrap();
        assert!(
            matches!(
                cases[0].outcome,
                Outcome::Unsupported {
                    stage: Stage::Runtime,
                    ..
                }
            ),
            "{body}"
        );
    }
}

#[test]
fn worker_hosts_run_reports_and_retire_busy_agents_across_source_modes() {
    let runner = Runner {
        limits: Limits {
            max_steps: Some(20000),
            ..Limits::default()
        },
    };
    for flags in ["[]", "[raw]", "[module]"] {
        let body = r#"
                $262.agent.start(
                    "Promise.resolve().then(()=>{$262.agent.report(9);$262.agent.leaving()})"
                );
                let message;
                while ((message = $262.agent.getReport()) === null) $262.agent.sleep(1);
                if (message !== '9') throw 7;
                $262.agent.start(
                    "$262.agent.report('ready');Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0)"
                );
                while ((message = $262.agent.getReport()) === null) $262.agent.sleep(1);
                if (message !== 'ready') throw 8;
            "#;
        let cases = runner
            .run(&source(&format!("flags: {flags}"), body), None, |_| {
                Ok("".into())
            })
            .unwrap();
        assert!(
            cases
                .iter()
                .all(|case| matches!(case.outcome, Outcome::Passed)),
            "{flags}: {cases:?}"
        );
    }
}

#[test]
fn worker_exceptions_and_unsupported_syntax_cannot_satisfy_main_runtime_negatives() {
    let runner = Runner {
        limits: Limits {
            max_steps: Some(20000),
            ..Limits::default()
        },
    };
    let metadata = "negative:\n  phase: runtime\n  type: TypeError";
    let cases = runner
        .run(&source(metadata, "$262.agent.start(0)"), None, |_| {
            Ok("".into())
        })
        .unwrap();
    assert!(
        cases
            .iter()
            .all(|case| matches!(case.outcome, Outcome::Passed)),
        "{cases:?}"
    );
    let body = "$262.agent.start(\"throw new TypeError('worker')\");while($262.agent.getReport()===null)$262.agent.sleep(1)";
    let cases = runner
        .run(&source(metadata, body), None, |_| Ok("".into()))
        .unwrap();
    assert!(
        cases
            .iter()
            .all(|case| matches!(case.outcome, Outcome::SetupFailure(_))),
        "{cases:?}"
    );
    // Strict code rejects initialized for-in declarations in both feature settings.
    // Worker startup reports the error before acknowledging readiness.
    let body =
        "$262.agent.start(\"'use strict';for(var value=0 in {}){}\");throw new TypeError('main')";
    let cases = runner
        .run(&source(metadata, body), None, |_| Ok("".into()))
        .unwrap();
    assert!(
        cases.iter().all(|case| matches!(
            &case.outcome,
            Outcome::SetupFailure(message) if message.contains("SyntaxError")
        )),
        "{cases:?}"
    );
    // A genuinely unsupported form remains separate from worker syntax errors.
    let body = "$262.agent.start(\"async function gap(){await using resource=null;}\");throw new TypeError('main')";
    let cases = runner
        .run(&source(metadata, body), None, |_| Ok("".into()))
        .unwrap();
    assert!(
        cases
            .iter()
            .all(|case| matches!(case.outcome, Outcome::Unsupported { .. })),
        "{cases:?}"
    );
}

#[test]
fn child_realm_globals_intrinsics_and_shared_symbols_work_in_both_runner_modes() {
    let cases = Runner::default()
        .run(
            &source(
                "",
                r#"
        let child=$262.createRealm();child.evalScript('var own=7');
        if(child.global===globalThis || typeof own!=='undefined' ||
            Object.getPrototypeOf(child.evalScript('[]'))!==child.global.Array.prototype ||
            Symbol.for('shared')!==child.global.Symbol.for('shared'))throw new Error('child Realm');
    "#,
            ),
            None,
            |_| Ok("".into()),
        )
        .unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        assert!(matches!(case.outcome, Outcome::Passed), "{case:?}");
    }
}

#[test]
fn synchronous_print_captures_diagnostics_without_async_completion_requirements() {
    let original = source("flags: [raw]", "print('diagnostic')");
    let cases = Runner {
        limits: Limits {
            max_source_bytes: Some(original.len()),
            ..Limits::default()
        },
    }
    .run(&original, None, |_| panic!("raw test requested a harness"))
    .unwrap();
    assert_eq!(cases[0].outcome, Outcome::Passed);
    assert_eq!(
        raw(
            "let seen='';let result=print({toString(){seen+='s';return 'diagnostic'}});print('Test262:AsyncTestFailure: ordinary diagnostic');if(seen!=='s'||result!==undefined||typeof print!=='function')throw 1"
        ),
        Outcome::Passed
    );
    assert!(matches!(
        negative("runtime", "ReferenceError", "$DONE"),
        Outcome::Unsupported {
            stage: Stage::Runtime,
            ..
        }
    ));
}
