//! Relational in and the grammar's context-sensitive In parameter.

use spite_parser::ast::{BinaryOp, ExprKind, StatementKind};
use spite_parser::parse_script;
use spite_source::DiagnosticKind;

#[test]
fn in_is_left_associative_at_relational_precedence() {
    let script = parse_script("'x' in a in b === true").unwrap();
    let StatementKind::Expression(expression) = &script.statements()[0].kind else {
        panic!("expression")
    };
    let ExprKind::BinaryChain { head, steps } = &expression.kind else {
        panic!("left-associated binary chain")
    };
    assert!(matches!(head.kind, ExprKind::Literal(_)));
    assert_eq!(
        steps.iter().map(|step| step.op).collect::<Vec<_>>(),
        vec![BinaryOp::In, BinaryOp::In, BinaryOp::StrictEqual]
    );
    assert!(matches!(&steps[0].right.kind, ExprKind::Identifier(name) if name == "a"));
    assert!(matches!(&steps[1].right.kind, ExprKind::Identifier(name) if name == "b"));
    insta::assert_debug_snapshot!(script, @r#"
        Script {
            statements: [
                Statement {
                    kind: Expression(
                        Expr {
                            depth: 2,
                            kind: BinaryChain {
                                head: Expr {
                                    depth: 1,
                                    kind: Literal(
                                        String(
                                            "x",
                                        ),
                                    ),
                                    span: Span {
                                        start: 0,
                                        end: 3,
                                    },
                                },
                                steps: [
                                    BinaryStep {
                                        op: In,
                                        right: Expr {
                                            depth: 1,
                                            kind: Identifier(
                                                "a",
                                            ),
                                            span: Span {
                                                start: 7,
                                                end: 8,
                                            },
                                        },
                                        span: Span {
                                            start: 0,
                                            end: 8,
                                        },
                                    },
                                    BinaryStep {
                                        op: In,
                                        right: Expr {
                                            depth: 1,
                                            kind: Identifier(
                                                "b",
                                            ),
                                            span: Span {
                                                start: 12,
                                                end: 13,
                                            },
                                        },
                                        span: Span {
                                            start: 0,
                                            end: 13,
                                        },
                                    },
                                    BinaryStep {
                                        op: StrictEqual,
                                        right: Expr {
                                            depth: 1,
                                            kind: Literal(
                                                Boolean(
                                                    true,
                                                ),
                                            ),
                                            span: Span {
                                                start: 18,
                                                end: 22,
                                            },
                                        },
                                        span: Span {
                                            start: 0,
                                            end: 22,
                                        },
                                    },
                                ],
                            },
                            span: Span {
                                start: 0,
                                end: 22,
                            },
                        },
                    ),
                    span: Span {
                        start: 0,
                        end: 22,
                    },
                },
            ],
            strict: false,
        }
        "#);
}

#[test]
fn grammar_subexpressions_restore_in_inside_a_for_initializer() {
    for initializer in [
        "('x' in o)",
        "o['x' in other]",
        "{x: 'x' in o}",
        "{['x' in o]: 1}",
        "`${'x' in o}`",
        "true ? 'x' in o : false",
        "x = ('x' in o)",
    ] {
        for prefix in ["", "let x = ", "var x = ", "const x = "] {
            let source = format!("for ({prefix}{initializer}; false; 'x' in o) {{}}");
            assert!(
                parse_script(&source).is_ok(),
                "{source}: {:?}",
                parse_script(&source)
            );
        }
    }
    assert!(parse_script("for (;;'x' in o) ; 'x' in o").is_ok());
}

#[test]
fn for_in_headers_distinguish_reference_targets_from_initializers() {
    for source in [
        "for (x in o) ;",
        "for (var x in o) ;",
        "for (let x in o) ;",
        "for (const x in o) ;",
        "for ((x) in o) ;",
    ] {
        assert!(parse_script(source).is_ok(), "{source}");
    }
    for source in [
        "for (x = 'x' in o) ;",
        "for (let x = 'x' in o) ;",
        "for (true ? false : 'x' in o) ;",
    ] {
        assert_eq!(
            parse_script(source).unwrap_err().kind,
            DiagnosticKind::Syntax,
            "{source}"
        );
    }
}

#[test]
fn in_requires_operands_and_an_unescaped_terminal() {
    for source in ["'x' in", "'x' in ;", r"'x' \u0069n o", "('x' in o) = 1"] {
        assert_eq!(
            parse_script(source).unwrap_err().kind,
            DiagnosticKind::Syntax,
            "{source}"
        );
    }
    assert!(parse_script("o.in; o['in']; 'x'\nin\no").is_ok());
    assert_eq!(
        parse_script("x instanceof").unwrap_err().kind,
        DiagnosticKind::Syntax
    );
}
