//! Label grammar and control-target early errors.

use spite_parser::{MAX_DEPTH, parse_script};
use spite_source::DiagnosticKind;

#[test]
fn labelled_syntax_snapshot() {
    let script =
        parse_script(r"a: b: while (true) { if (false) continue \u0061; break b; }").unwrap();
    insta::assert_debug_snapshot!(script);
}

#[test]
fn labelled_diagnostics_snapshot() {
    let errors: Vec<_> = [
        "a: { a: ; }",
        "while (false) break missing;",
        "a: { while (false) continue a; }",
        "'use strict'; yield: ;",
        "a: function* f() {}",
    ]
    .map(|s| parse_script(s).unwrap_err())
    .into();
    insta::assert_debug_snapshot!(errors, @r#"
        [
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 5,
                    end: 6,
                },
                message: "duplicate label",
            },
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 20,
                    end: 27,
                },
                message: "undefined label",
            },
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 28,
                    end: 29,
                },
                message: "continue target is not an iteration label",
            },
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 14,
                    end: 19,
                },
                message: "reserved label in strict mode",
            },
            Diagnostic {
                kind: Syntax,
                span: Span {
                    start: 3,
                    end: 11,
                },
                message: "labelled functions are not allowed",
            },
        ]
        "#);
}

#[test]
fn labels_are_scoped_and_separate_from_binding_names() {
    for source in [
        "a: ; a: ;",
        "a: { break a; } a: {}",
        "let a; a: { let a; break a; }",
        "a: b: while (false) continue a;",
        "a: b: do continue b; while (false);",
        "a: if (true) break a; else ;",
        "a\n: { break a; }",
        "'use strict'; eval: arguments: { break eval; }",
        "await: { break await; }",
        "yield: { break yield; }",
        "let: { break let; }",
    ] {
        assert!(parse_script(source).is_ok(), "{source}");
    }
    for source in [
        "a: a: ;",
        "a: { a: ; }",
        "a: if (true) a: ;",
        "a: while (false) a: ;",
        "a: ; break a;",
        "break a; a: ;",
        "a: { break b; }",
        "a: { break; }",
        "a: continue a;",
        "a: { while (false) continue a; }",
        "a: if (true) while (false) continue a;",
        "a: b: { while (false) continue b; }",
        "a: while (false) ; while (false) continue a;",
        "a: let x;",
        "a: const x = 1;",
    ] {
        assert_eq!(
            parse_script(source).unwrap_err().kind,
            DiagnosticKind::Syntax,
            "{source}"
        );
    }
    for source in ["a: function f() {}", "a: b: function f() {}"] {
        assert_eq!(
            parse_script(source).is_ok(),
            cfg!(feature = "annex_b"),
            "{source}"
        );
        assert_eq!(
            parse_script(&format!("'use strict';{source}"))
                .unwrap_err()
                .kind,
            DiagnosticKind::Syntax,
            "{source}"
        );
    }
}

#[test]
fn label_names_are_decoded_without_normalization() {
    for source in [
        r"\u0061: { break a; }",
        r"a: { break \u0061; }",
        r"\u03c0: while (false) continue π;",
        r"𐐀: while (false) continue \u{10400};",
        "é: e\u{301}: { break é; }",
        "A: a: { break A; }",
    ] {
        assert!(parse_script(source).is_ok(), "{source}");
    }
    for source in [
        r"a: \u0061: ;",
        r"\u0061: a: ;",
        "é: { break e\u{301}; }",
        r"while (false) break \u0069f;",
        r"\u0069f: ;",
        "'use strict'; let: ;",
        "'use strict'; while (false) break yield;",
        "'use strict'; implements: ;",
        r"'use strict'; y\u0069eld: ;",
    ] {
        assert_eq!(
            parse_script(source).unwrap_err().kind,
            DiagnosticKind::Syntax,
            "{source}"
        );
    }
}

#[test]
fn labels_remain_subject_to_the_nesting_limit() {
    let source = (0..MAX_DEPTH * 2)
        .map(|i| format!("label{i}: "))
        .collect::<String>()
        + ";";
    assert_eq!(
        parse_script(&source).unwrap_err().kind,
        DiagnosticKind::Limit
    );
}
