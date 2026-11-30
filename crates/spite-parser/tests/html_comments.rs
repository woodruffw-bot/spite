//! Lexical goal and line boundaries for HTML-like comments (B.1.1).

use spite_parser::{parse_dynamic_function, parse_module, parse_script};
use spite_source::DiagnosticKind;

#[test]
fn comments_are_script_trivia_including_at_the_initial_lexical_goal() {
    for source in [
        "<!-- @\n42",
        "  /* comment */ --> @\n42",
        "'use strict';\nx\u{2028}/**/--> @\n42",
        "x /* comment\n*/ /**/--> @\n42",
    ] {
        let parsed = parse_script(source);
        assert_eq!(parsed.is_ok(), cfg!(feature = "annex_b"), "{source:?}");
        assert_eq!(
            parse_module(source).unwrap_err().kind,
            DiagnosticKind::Syntax,
            "{source:?}"
        );
    }
    assert!(parse_script("x-->0;").is_ok());
}

#[test]
fn dynamic_function_fragments_have_distinct_initial_line_boundaries() {
    for (parameters, body) in [("", "-->"), ("\n-->", ""), ("<!--", "")] {
        let parsed = parse_dynamic_function(parameters, body);
        assert_eq!(
            parsed.is_ok(),
            cfg!(feature = "annex_b"),
            "{parameters:?}, {body:?}"
        );
    }
    assert_eq!(
        parse_dynamic_function("-->", "").unwrap_err().kind,
        DiagnosticKind::Syntax
    );
}
