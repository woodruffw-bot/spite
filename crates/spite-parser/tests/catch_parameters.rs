//! Catch binding identifiers and the early-error rules of 14.15.1.

use spite_parser::parse_script;
use spite_source::DiagnosticKind;

#[test]
fn catch_parameter_syntax_snapshot() {
    insta::assert_debug_snapshot!(
        parse_script(r"try { throw 7; } catch (\u0065) { e += 1; e; } finally { 0; }").unwrap()
    );
}

#[test]
fn catch_parameters_have_a_separate_binding_scope() {
    for source in [
        "let e; try {} catch (e) {}",
        "var e; try {} catch (e) {}",
        "try { var e; } catch (e) {} finally { var e; }",
        "try {} catch (e) { { let e; } }",
        "try {} catch (e) { try {} catch (e) {} }",
        "try {} catch (e) { var other; }",
        "try {} catch (e) { for (let e = 0; e < 1; e++) {} }",
        "try {} catch (e) { switch (0) { default: let e; } }",
        "loop: while (false) try {} catch (e) { continue loop; }",
    ] {
        for prefix in ["", "'use strict'; "] {
            assert!(
                parse_script(&format!("{prefix}{source}")).is_ok(),
                "{source}"
            );
        }
    }
    for name in ["let", "yield", "await", "eval", "arguments", "π"] {
        assert!(parse_script(&format!("try {{}} catch ({name}) {{}}")).is_ok());
    }
    let script =
        parse_script("try { var before; } catch (error) { var inside; } finally { var after; }")
            .unwrap();
    assert_eq!(
        script
            .var_declarations()
            .iter()
            .map(|b| b.name)
            .collect::<Vec<_>>(),
        ["before", "inside", "after"]
    );
}

#[test]
fn catch_var_conflicts_allow_simple_parameters_with_annex_b() {
    for (body, var) in [
        ("let e;", false),
        ("const e = 0;", false),
        ("var e;", true),
        ("{ var e; }", true),
        ("if (false) var e;", true),
        ("for (var e = 0; false;) {}", true),
        ("switch (0) { case 0: var e; }", true),
        ("try {} catch { var e; }", true),
        ("try {} finally { var e; }", true),
        ("label: { var e; }", true),
    ] {
        for prefix in ["", "'use strict'; "] {
            for parameter in ["e", "[e]"] {
                let source = format!("{prefix}try {{}} catch ({parameter}) {{ {body} }}");
                let result = parse_script(&source);
                if cfg!(feature = "annex_b") && parameter == "e" && var {
                    assert!(result.is_ok(), "{source}: {result:?}");
                } else {
                    assert_eq!(result.unwrap_err().kind, DiagnosticKind::Syntax, "{source}");
                }
            }
        }
    }
    let errors: Vec<_> = [
        "try {} catch (e) { let e; }",
        "try {} catch ([e]) { var e; }",
        "'use strict'; try {} catch (eval) {}",
    ]
    .map(|s| parse_script(s).unwrap_err())
    .into();
    insta::assert_debug_snapshot!(errors, @r#"
        [
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 23,
                    end: 24,
                },
                message: "catch parameter conflicts with lexical declaration",
            },
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 25,
                    end: 26,
                },
                message: "catch parameter conflicts with var declaration",
            },
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 28,
                    end: 32,
                },
                message: "invalid binding in strict mode",
            },
        ]
        "#);
}

#[test]
fn invalid_bindings_and_strict_reserved_names_are_early_errors() {
    for parameter in [
        "",
        "e, f",
        "e = 1",
        "...e",
        "e.x",
        "(e)",
        "1",
        "'e'",
        "null",
        "true",
        "var",
        "for",
        r"\u0066or",
    ] {
        let source = format!("try {{}} catch ({parameter}) {{}}");
        assert_eq!(
            parse_script(&source).unwrap_err().kind,
            DiagnosticKind::Syntax,
            "{source}"
        );
    }
    for parameter in [
        "eval",
        "arguments",
        "let",
        "yield",
        "implements",
        "private",
        r"\u0065val",
    ] {
        let source = format!("'use strict'; try {{}} catch ({parameter}) {{}}");
        assert_eq!(
            parse_script(&source).unwrap_err().kind,
            DiagnosticKind::Syntax,
            "{source}"
        );
    }
    for parameter in ["[e]", "{e}"] {
        assert!(parse_script(&format!("try {{}} catch ({parameter}) {{}}")).is_ok());
    }
    for source in [
        "try {} catch (e) ;",
        "try {} catch (e)",
        "try {} catch (e {}",
    ] {
        assert_eq!(
            parse_script(source).unwrap_err().kind,
            DiagnosticKind::Syntax
        );
    }
}
