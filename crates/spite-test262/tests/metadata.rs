//! Execution metadata must not silently change the modes or setup of a test.

use spite_test262::{Metadata, MetadataErrorKind, Mode, Negative, Phase};
use std::borrow::Cow;
use std::fs;
use std::path::Path;

fn source(frontmatter: &str) -> String {
    format!("/*---\n{frontmatter}\n---*/\n1;")
}
fn metadata(frontmatter: &str) -> Metadata {
    Metadata::parse(&source(frontmatter)).unwrap()
}

#[test]
fn flags_plan_all_required_execution_variants() {
    for (flags, modes) in [
        ("[]", vec![Mode::Script, Mode::StrictScript]),
        (
            "[generated, non-deterministic]",
            vec![Mode::Script, Mode::StrictScript],
        ),
        ("[noStrict]", vec![Mode::Script]),
        ("[onlyStrict]", vec![Mode::StrictScript]),
        ("[raw]", vec![Mode::Script]),
        ("[module]", vec![Mode::Module]),
        ("[module, raw]", vec![Mode::Module]),
    ] {
        assert_eq!(metadata(&format!("flags: {flags}")).modes(), modes);
    }
    assert_eq!(
        metadata("description: default modes").modes(),
        [Mode::Script, Mode::StrictScript]
    );
}

#[test]
fn raw_and_module_sources_preserve_exact_bytes() {
    let original = "#! hashbang\r\n/*---\nflags: [raw]\n---*/\n'usestrict';\u{2028}1;";
    let meta = Metadata::parse(original).unwrap();
    let mode = meta.modes()[0];
    assert!(matches!(mode.prepare_source(original), Cow::Borrowed(_)));
    assert_eq!(
        mode.prepare_source(original).as_bytes(),
        original.as_bytes()
    );
    assert_eq!(
        Mode::Module.prepare_source(original).as_bytes(),
        original.as_bytes()
    );
    assert_eq!(
        Mode::StrictScript.prepare_source(original),
        format!("\"use strict\";\n{original}")
    );
    // A raw Script can contain its own strict directive; the runner never removes it.
    let raw = "'use strict'; /*---\nflags: [raw]\n---*/";
    assert_eq!(meta.modes()[0].prepare_source(raw), raw);
}

#[test]
fn execution_metadata_accepts_cr_lf_and_crlf_without_rewriting_source() {
    let header = "description: |\n  flags: [raw]\nflags: [onlyStrict]\nincludes:\n  - first.js\n  - second.js\nnegative:\n  phase: runtime\n  type: TypeError";
    for newline in ["\r", "\n", "\r\n"] {
        let original = format!(
            "/*---{newline}{}{newline}---*/{newline}function f() {{{newline}}}",
            header.replace('\n', newline)
        );
        let meta = Metadata::parse(&original).unwrap();
        assert_eq!(meta.modes(), [Mode::StrictScript]);
        assert_eq!(meta.includes, ["first.js", "second.js"]);
        assert_eq!(
            meta.negative,
            Some(Negative {
                phase: Phase::Runtime,
                error_type: "TypeError".into()
            })
        );
        assert_eq!(
            meta.modes()[0].prepare_source(&original),
            format!("\"use strict\";\n{original}")
        );
    }
}

#[test]
fn common_header_indentation_preserves_nested_field_boundaries() {
    let fields = "description: |\n  flags: [raw]\nflags: [onlyStrict]\nincludes:\n  - first.js\nnegative:\n  phase: parse\n  type: SyntaxError";
    let expected = metadata(fields);
    for indentation in [" ", "   "] {
        for newline in ["\n", "\r", "\r\n"] {
            let indented = fields
                .lines()
                .map(|line| format!("{indentation}{line}"))
                .collect::<Vec<_>>()
                .join(newline);
            assert_eq!(metadata(&format!("# comment\n{indented}")), expected);
        }
    }
}

#[test]
fn harness_files_keep_default_async_and_declared_order() {
    let meta = metadata("flags: [async]\nincludes: [first.js, second.js, first.js]");
    assert_eq!(
        meta.harness_files(),
        [
            "assert.js",
            "sta.js",
            "doneprintHandle.js",
            "first.js",
            "second.js",
            "first.js"
        ]
    );
    assert_eq!(
        metadata("includes:\n  - first.js\n  - 'second.js'").harness_files(),
        ["assert.js", "sta.js", "first.js", "second.js"]
    );
    assert!(
        metadata("flags: [raw]\nincludes: [ignored.js]")
            .harness_files()
            .is_empty()
    );
}

#[test]
fn negative_metadata_retains_phase_and_type() {
    for (phase, expected, flags) in [
        ("parse", Phase::Parse, "[]"),
        ("runtime", Phase::Runtime, "[]"),
        ("resolution", Phase::Resolution, "[module]"),
    ] {
        let meta = metadata(&format!(
            "flags: {flags}\nnegative:\n  type: SyntaxError\n  phase: {phase}"
        ));
        assert_eq!(
            meta.negative,
            Some(Negative {
                phase: expected,
                error_type: "SyntaxError".into()
            })
        );
    }
}

#[test]
fn descriptive_blocks_cannot_inject_execution_metadata() {
    let meta = metadata(
        "description: >\n  A test with fake metadata in its description.\n  flags: [onlyStrict]\ninfo: |\n  negative:\n    phase: runtime\n    type: TypeError\nfeatures: ['BigInt', \"numeric-separator-literal\"]\nlocale:\n  - en-US\n  - ar",
    );
    assert_eq!(meta.modes(), [Mode::Script, Mode::StrictScript]);
    assert!(meta.negative.is_none());
    assert_eq!(meta.features, ["BigInt", "numeric-separator-literal"]);
    assert_eq!(meta.locales, ["en-US", "ar"]);
    insta::assert_debug_snapshot!(meta, @r#"
        Metadata {
            flags: {},
            includes: [],
            features: [
                "BigInt",
                "numeric-separator-literal",
            ],
            locales: [
                "en-US",
                "ar",
            ],
            negative: None,
        }
        "#);
}

#[test]
fn contradictory_duplicate_and_incomplete_metadata_is_invalid() {
    for frontmatter in [
        "flags: [onlyStrict, noStrict]",
        "flags: [raw, onlyStrict]",
        "flags: [module, noStrict]",
        "flags: [module, onlyStrict]",
        "flags: [CanBlockIsTrue, CanBlockIsFalse]",
        "flags: [raw, raw]",
        "flags: []\nflags: []",
        "negative:\n  phase: parse",
        "negative:\n  type: SyntaxError",
        "negative:\n  phase: parse\n  phase: parse\n  type: SyntaxError",
        "negative:\n  phase: resolution\n  type: SyntaxError",
        "negative:\n  phase: nonsense\n  type: SyntaxError",
    ] {
        assert_eq!(
            Metadata::parse(&source(frontmatter)).unwrap_err().kind,
            MetadataErrorKind::Invalid,
            "{frontmatter}"
        );
    }
    for original in ["1;", "/*---\nflags: []"] {
        assert_eq!(
            Metadata::parse(original).unwrap_err().kind,
            MetadataErrorKind::Invalid
        );
    }
}

#[test]
fn unknown_semantics_and_unsupported_yaml_never_default_to_a_normal_test() {
    for frontmatter in [
        "flags: [newFlag]",
        "newField: value",
        "flags: &flags [raw]",
        "flags: *flags",
        "flags: !!seq [raw]",
        "flags: [\"r\\u0061w\"]",
        "flags: [raw] # trailing comment",
        "negative: {phase: parse, type: SyntaxError}",
        "features: [true]",
        "features: [123]",
        "features: [1e3]",
        "features: [2026-01-01]",
        "features: [-1.5]",
        "features: [.NaN]",
        "features: [-.Inf]",
        "features: [YES]",
        "features: [Off]",
        "includes:\n  - one.js\n    - two.js",
        "includes:\n\t- one.js",
        "negative:\n  phase: parse\n    type: SyntaxError",
        "negative:\n  phase: parse\n  type: SyntaxError\n  extra: value",
        "flags: [raw]\n  nested: ignored",
        "description: text\n  flags: [raw]",
        " description: text\nflags: [raw]",
        "\tflags: [raw]",
    ] {
        assert_eq!(
            Metadata::parse(&source(frontmatter)).unwrap_err().kind,
            MetadataErrorKind::Unsupported,
            "{frontmatter}"
        );
    }
    assert_eq!(metadata("features: ['true']").features, ["true"]);
    assert_eq!(
        metadata("features: ['1e3', '2026-01-01', '.NaN', 'YES']").features,
        ["1e3", "2026-01-01", ".NaN", "YES"]
    );
}

#[test]
fn frontmatter_size_limits_are_opt_in() {
    let source = source(&format!("description: {}", "a".repeat(65_536)));
    assert!(Metadata::parse(&source).is_ok());
    assert_eq!(
        Metadata::parse_with_frontmatter_limit(&source, 65_536)
            .unwrap_err()
            .kind,
        MetadataErrorKind::Limit
    );
}

// Imported support sources may intentionally contain syntax errors. Check
// their exact rejection rather than accepting an unrelated parser failure.
fn verify_module_fixture(path: &str, original: &str) {
    let expected = match path {
        "test/language/module-code/instn-resolve-empty-export_FIXTURE.js"
        | "test/language/module-code/instn-resolve-empty-import_FIXTURE.js"
        | "test/language/module-code/instn-resolve-err-syntax-2_FIXTURE.js"
        | "test/language/module-code/instn-resolve-order-depth-reference_FIXTURE.js"
        | "test/language/module-code/instn-resolve-order-src-reference_FIXTURE.js" => {
            Some((139, 140, "invalid update target"))
        }
        "test/language/module-code/instn-resolve-err-syntax-1_FIXTURE.js"
        | "test/language/module-code/instn-resolve-order-depth-syntax_FIXTURE.js"
        | "test/language/module-code/instn-resolve-order-src-syntax_FIXTURE.js" => {
            Some((139, 145, "break requires an enclosing loop or switch"))
        }
        "test/language/expressions/dynamic-import/catch/script-code_FIXTURE.js" => {
            Some((339, 345, "lexical declaration conflicts with var"))
        }
        _ => None,
    };
    let parsed = spite_parser::parse_module(original);
    if let Some((start, end, message)) = expected {
        let error = parsed.unwrap_err();
        assert_eq!(error.kind, spite_core::DiagnosticKind::Syntax, "{path}");
        assert_eq!(error.span, spite_core::Span::new(start, end), "{path}");
        assert_eq!(error.message, message, "{path}");
    } else {
        parsed.unwrap_or_else(|error| panic!("{path}: {error:?}"));
    }
}

#[test]
fn all_pinned_fixture_metadata_is_read_without_rewriting_sources() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/test262");
    let manifest = fs::read_to_string(root.join("manifest.tsv")).unwrap();
    let mut count = 0;
    let mut harness_count = 0;
    for line in manifest
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let fields: Vec<_> = line.split('\t').collect();
        if fields[0] == "harness" {
            assert!(fields[2].starts_with("harness/"));
            harness_count += 1;
            continue;
        }
        let original = fs::read_to_string(root.join("upstream").join(fields[2])).unwrap();
        if fields[0] == "module-fixture" {
            if fields[2].ends_with(".json") {
                // Support text includes deliberately invalid JSON. It never
                // enters metadata or JavaScript parsing; byte hashes are pinned.
                assert!(fields[2].ends_with("_FIXTURE.json"));
            } else {
                verify_module_fixture(fields[2], &original);
            }
            count += 1;
            continue;
        }
        let meta =
            Metadata::parse(&original).unwrap_or_else(|error| panic!("{}: {error}", fields[2]));
        if fields[0].starts_with("raw-") {
            assert_eq!(
                meta.modes(),
                [if meta.has_flag("module") {
                    Mode::Module
                } else {
                    Mode::Script
                }]
            );
            assert!(meta.has_flag("raw"));
        }
        if fields[0] == "script-pass" {
            assert!(!meta.has_flag("raw"));
            assert!(meta.negative.is_none());
        }
        if fields[0] == "script-runtime-error" {
            assert!(!meta.has_flag("raw"));
            let error_type = match fields[2] {
                "test/language/module-code/eval-rqstd-abrupt.js"
                | "test/language/module-code/top-level-await/await-dynamic-import-rejection.js"
                | "test/language/module-code/top-level-await/module-import-rejection-body.js"
                | "test/language/module-code/top-level-await/module-import-rejection.js" => {
                    "TypeError"
                }
                "test/language/module-code/top-level-await/module-import-rejection-tick.js" => {
                    "RangeError"
                }
                "test/language/module-code/eval-self-abrupt.js"
                | "test/language/module-code/eval-export-dflt-expr-err-eval.js"
                | "test/annexB/language/comments/multi-line-html-close.js"
                | "test/annexB/language/comments/single-line-html-close-asi.js"
                | "test/annexB/language/comments/single-line-html-close-unicode-separators.js"
                | "test/annexB/language/comments/single-line-html-close.js"
                | "test/annexB/language/comments/single-line-html-open.js"
                | "test/language/line-terminators/comment-multi-lf.js"
                | "test/language/line-terminators/comment-multi-ls.js"
                | "test/language/line-terminators/comment-multi-ps.js"
                | "test/language/line-terminators/comment-single-cr.js"
                | "test/language/line-terminators/comment-single-lf.js"
                | "test/language/line-terminators/comment-single-ls.js"
                | "test/language/line-terminators/comment-single-ps.js" => "Test262Error",
                "test/language/module-code/eval-export-dflt-expr-err-get-value.js"
                | "test/language/statements/switch/scope-lex-async-function.js"
                | "test/language/statements/switch/scope-lex-async-generator.js"
                | "test/language/statements/switch/scope-lex-class.js"
                | "test/language/statements/switch/scope-lex-const.js"
                | "test/language/statements/switch/scope-lex-generator.js"
                | "test/language/statements/switch/scope-lex-let.js"
                | "test/language/statements/const/global-use-before-initialization-in-declaration-statement.js"
                | "test/language/statements/const/global-use-before-initialization-in-prior-statement.js"
                | "test/language/statements/let/global-use-before-initialization-in-declaration-statement.js"
                | "test/language/statements/let/global-use-before-initialization-in-prior-statement.js"
                | "test/language/statements/using/global-use-before-initialization-in-declaration-statement.js"
                | "test/language/statements/using/global-use-before-initialization-in-prior-statement.js"
                | "test/language/identifier-resolution/assign-to-global-undefined.js" => {
                    "ReferenceError"
                }
                _ => "SyntaxError",
            };
            assert_eq!(
                meta.negative,
                Some(Negative {
                    phase: Phase::Runtime,
                    error_type: error_type.into()
                }),
                "{}",
                fields[2]
            );
        }
        if fields[0] == "script-resolution-error" {
            assert_eq!(meta.modes(), [Mode::Module]);
            assert_eq!(
                meta.has_flag("raw"),
                fields[2] == "test/language/module-code/import-attributes/allow-nlt-before-with.js",
                "{}",
                fields[2]
            );
            assert_eq!(
                meta.negative,
                Some(Negative {
                    phase: Phase::Resolution,
                    error_type: "SyntaxError".into()
                }),
                "{}",
                fields[2]
            );
        }
        if fields[0] == "raw-syntax-error" {
            assert_eq!(
                meta.negative,
                Some(Negative {
                    phase: Phase::Parse,
                    error_type: "SyntaxError".into()
                })
            );
        }
        count += 1;
    }
    assert_eq!(count, 44201);
    assert_eq!(harness_count, 37);
}
