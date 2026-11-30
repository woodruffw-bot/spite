//! Common outside line predicates retain whole-choice scope and capture values.
use crate::common::assert_true;
use spite_core::JsString;
use spite_runtime::{Realm, Value};
#[test]
fn common_line_asserted_string_class_layouts_preserve_selected_branch_and_lexical_ranges() {
    let repeat_count = 2;
    for (class, input, words, empty_matches) in [
        (
            r"[\q{a|ab|abc}]",
            "abc",
            [
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|ab|abc}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{ab}\q{a|abc}]",
            "abc",
            [
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{ab}\q{a|abc}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[x\q{a|ab}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[x\q{a|ab}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[a-z\q{ab|abc}]",
            "abc",
            [
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[a-z\q{ab|abc}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{a|ab}][x\q{abc}]]",
            "abc",
            [
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{a|ab}][x\q{abc}]]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|ab|abc}--\q{ab}]",
            "abc",
            [
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("a"),
                None,
                None,
                Some("a"),
                None,
                None,
                None,
                None,
                None,
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
                Some("abc"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|ab|abc}--\q{ab}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{a|ab}x]&&[\q{ab|x}]]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{a|ab}x]&&[\q{ab|x}]]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|b|ab}--[b-z]]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|b|ab}--[b-z]]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{😀|😀a|a}]",
            "😀a",
            [
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{😀|😀a|a}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{\u{10428}|\u{10428}a}]",
            "𐐨a",
            [
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{\u{10428}|\u{10428}a}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{s|sa|k|ka}]",
            "sa",
            [
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("s"),
                None,
                None,
                Some("s"),
                None,
                None,
                None,
                None,
                None,
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("sa"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{s|sa|k|ka}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{ab}--\q{ab}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}--\q{}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}--\q{}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|ab}&&\q{ab}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|ab}&&\q{ab}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{ab}\q{}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{ab}\q{}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[x\q{|ab}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[x\q{|ab}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[a-z\q{|ab}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[a-z\q{|ab}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{|ab}][x\q{a}]]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{|ab}][x\q{a}]]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}--\q{a}]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}--\q{a}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{|a|ab}x]&&[\q{|ab|x}]]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{|a|ab}x]&&[\q{|ab|x}]]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}--[a-z]]",
            "abc",
            [
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
                None,
                None,
                None,
                Some("ab"),
                None,
                None,
                Some("ab"),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|ab}--[a-z]]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|😀|😀a}]",
            "😀a",
            [
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
                Some("😀a"),
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|😀|😀a}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|\u{10428}|\u{10428}a}]",
            "𐐨a",
            [
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
                Some("𐐨a"),
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|\u{10428}|\u{10428}a}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|s|sa|k|ka}]",
            "sa",
            [
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("s"),
                None,
                None,
                Some("s"),
                None,
                None,
                None,
                None,
                None,
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("sa"),
                Some("sa"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|s|sa|k|ka}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{}]",
            "abc",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|ab}--\q{ab}]",
            "abc",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|ab}--\q{ab}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{a|\n|\na}]",
            "\na",
            [
                Some("\na"),
                Some("\na"),
                Some("\na"),
                None,
                None,
                None,
                None,
                None,
                None,
                Some("\n"),
                None,
                None,
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
            ],
            [
                true, true, true, true, true, true, true, true, true, false, false, false, false,
                false, false, true, true, true,
            ],
        ),
        (
            r"[\q{a|\n|\na}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|\n|\na}]",
            "\na",
            [
                Some("\na"),
                Some("\na"),
                Some("\na"),
                None,
                None,
                None,
                Some(""),
                Some(""),
                Some(""),
                Some("\n"),
                Some(""),
                Some(""),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
            ],
            [
                true, true, true, true, true, true, true, true, true, false, false, false, false,
                false, false, true, true, true,
            ],
        ),
        (
            r"[\q{|a|\n|\na}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\n\q{a|\na}]",
            "\na",
            [
                Some("\na"),
                Some("\na"),
                Some("\na"),
                None,
                None,
                None,
                None,
                None,
                None,
                Some("\n"),
                None,
                None,
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
            ],
            [
                true, true, true, true, true, true, true, true, true, false, false, false, false,
                false, false, true, true, true,
            ],
        ),
        (
            r"[\n\q{a|\na}]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|a\n}--\q{a}]",
            "a\n",
            [
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                None,
                None,
                None,
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
                Some("a\n"),
            ],
            [
                true, false, false, false, false, false, true, false, false, true, false, false,
                true, false, false, true, false, false,
            ],
        ),
        (
            r"[\q{|a|a\n}--\q{a}]",
            "!",
            [
                None,
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                None,
                None,
                None,
                Some(""),
                None,
                None,
                Some(""),
                None,
                None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
        (
            r"[[\q{a|\na}\n]&&[\q{|\n|\na}]]",
            "\na",
            [
                Some("\na"),
                Some("\na"),
                Some("\na"),
                None,
                None,
                None,
                None,
                None,
                None,
                Some("\n"),
                None,
                None,
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
                Some("\na"),
            ],
            [
                true, true, true, true, true, true, true, true, true, false, false, false, false,
                false, false, true, true, true,
            ],
        ),
        (
            r"[[\q{a|\na}\n]&&[\q{|\n|\na}]]",
            "!",
            [
                None, None, None, None, None, None, None, None, None, None, None, None, None, None,
                None, None, None, None,
            ],
            [
                true, false, false, true, false, false, true, false, false, false, false, false,
                false, false, false, true, false, false,
            ],
        ),
    ] {
        for (mode, (cp, cs, ep, es, outer_head, outer_tail)) in [
            (r"^", r"$", r"", r"", r"^", r""),
            (r"^", r"$", r"", r"", r"", r"$"),
            (r"^", r"$", r"", r"", r"^", r"$"),
            (r"\b", r"\B", r"\B", r"", r"^", r""),
            (r"\b", r"\B", r"\B", r"", r"", r"$"),
            (r"\b", r"\B", r"\B", r"", r"^", r"$"),
            (r"", r"\B", r"^", r"", r"^", r""),
            (r"", r"\B", r"^", r"", r"", r"$"),
            (r"", r"\B", r"^", r"", r"^", r"$"),
            (r"$", r"^", r"\b", r"", r"^", r""),
            (r"$", r"^", r"\b", r"", r"", r"$"),
            (r"$", r"^", r"\b", r"", r"^", r"$"),
            (r"", r"", r"\b", r"", r"^", r""),
            (r"", r"", r"\b", r"", r"", r"$"),
            (r"", r"", r"\b", r"", r"^", r"$"),
            (r"", r"", r"", r"", r"^", r""),
            (r"", r"", r"", r"", r"", r"$"),
            (r"", r"", r"", r"", r"^", r"$"),
        ]
        .into_iter()
        .enumerate()
        {
            for empty_first in [false, true] {
                for layout in 0..6 {
                    for frame in 0..3 {
                        let (character, empty, characters, before, after, empties, never) =
                            match layout {
                                0 => (class.to_owned(), String::new(), "", "", "", "", ""),
                                1 => (
                                    format!("(?<part>{class})"),
                                    "(?<empty>)".to_owned(),
                                    "part",
                                    "",
                                    "",
                                    "empty",
                                    "",
                                ),
                                2 => (
                                    format!("(?<before>)(?<part>{class})(?<after>)"),
                                    "(?<empty>)".to_owned(),
                                    "part",
                                    "before",
                                    "after",
                                    "empty",
                                    "",
                                ),
                                3 => (
                                    format!("(?<part>{class})"),
                                    "(?<empty>(?<first>)|(?<later>))(?<optional>)?".to_owned(),
                                    "part",
                                    "",
                                    "",
                                    "empty,first",
                                    "later,optional",
                                ),
                                4 => (
                                    class.to_owned(),
                                    format!("(?<empty>(?<deep>)?)(?<required>){{{repeat_count}}}"),
                                    "",
                                    "",
                                    "",
                                    "empty,required",
                                    "deep",
                                ),
                                _ => (
                                    format!("(?:|)(?<part>(?<deep>{class}))(?<after>)"),
                                    format!("(?:(?:)|(?:)){{{repeat_count}}}"),
                                    "part,deep",
                                    "",
                                    "after",
                                    "",
                                    "",
                                ),
                            };

                        let c = format!("{cp}{character}{cs}");
                        let e = format!("{ep}{empty}{es}");
                        let source = if empty_first {
                            format!("{e}|{c}")
                        } else {
                            format!("{c}|{e}")
                        };
                        let enclosed = match frame {
                            0 => format!("(?<enclosing>{source})"),
                            1 => format!("(?:(?<enclosing>{source}))"),
                            _ => format!("(?<enclosing>(?:(?<inner>{source})))"),
                        };
                        let pattern =
                            JsString::from(format!("{outer_head}{enclosed}{outer_tail}").as_str());
                        let choice = if empty_first && empty_matches[mode] {
                            Some(false)
                        } else if words[mode].is_some() {
                            Some(true)
                        } else {
                            empty_matches[mode].then_some(false)
                        };
                        let matched = choice.is_some();
                        let class_selected = choice == Some(true);
                        let whole = JsString::from(if class_selected {
                            words[mode].unwrap()
                        } else {
                            ""
                        });
                        let end = whole.len();
                        let text = JsString::from(input);
                        let named = true;
                        assert_true(&format!(
                            r#"
                                var r = new RegExp({pattern:?}, 'dvgym'),
                                    m = r.exec({text:?}),
                                    ok = true;
                                if ({matched}) {{
                                    if ({named}) {{
                                        var keys = Object.keys(m.groups),
                                            characters = '{characters}'.split(','),
                                            before = '{before}'.split(','),
                                            after = '{after}'.split(','),
                                            empty = '{empties}'.split(','),
                                            never = '{never}'.split(',');
                                        for (var name of keys) {{
                                            var slot = keys.indexOf(name) + 1,
                                                expected = undefined,
                                                from = -1,
                                                to = -1;
                                            if ({class_selected} && characters.indexOf(name) !== -1) {{
                                                expected = {whole:?};
                                                from = 0;
                                                to = {end}
                                            }}
                                            if ({class_selected} && before.indexOf(name) !== -1) {{
                                                expected = '';
                                                from = 0;
                                                to = 0
                                            }}
                                            if ({class_selected} && after.indexOf(name) !== -1) {{
                                                expected = '';
                                                from = {end};
                                                to = {end}
                                            }}
                                            if (!{class_selected} && empty.indexOf(name) !== -1) {{
                                                expected = '';
                                                from = 0;
                                                to = 0
                                            }}
                                            if (['enclosing', 'inner'].indexOf(name) !== -1) {{
                                                expected = {whole:?};
                                                from = 0;
                                                to = {end}
                                            }}
                                            if (never.indexOf(name) !== -1) expected = undefined;
                                            ok = ok && m[slot] === expected && m.groups[name] === expected && m.indices.groups[
                                                name] === m.indices[slot] && Object.hasOwn(m.indices.groups, name);
                                            if (expected === undefined) ok = ok && m.indices[slot] === undefined;
                                            else ok = ok && m.indices[slot][0] === from && m.indices[slot][1] === to;
                                        }}
                                        ok = ok && m.length === keys.length + 1;
                                    }} else ok = ok && m.length === 1 && m.groups === undefined && m.indices.groups ===
                                        undefined;
                                    ok = ok && m[0] === {whole:?} && m.index === 0 && m.indices[0][1] === {end} &&
                                        r.lastIndex === {end};
                                }} else ok = m === null && r.lastIndex === 0;
                                ok && r.source === {pattern:?}
                            "#
                        ));
                    }
                }
            }
        }
    }
}
#[test]
fn common_line_asserted_string_class_consumers_keep_global_line_scope_and_prefix_aliases() {
    let expected_serialized_output = JsString::from(concat!(
        r#"[[false,"ab!",null,0],"#,
        r#"[false,"","#,
        r#"{"values":["","","","<undefined>",""],"#,
        r#""indices":[[0,0],[0,0],[0,0],"<undefined>",[0,0]],"index":0},0],[false,"\n",null,0],"#,
        r#"[false,"x\nab",null,0],[true,"ab!",null,0],"#,
        r#"[true,"","#,
        r#"{"values":["","","","<undefined>",""],"#,
        r#""indices":[[0,0],[0,0],[0,0],"<undefined>",[0,0]],"index":0},0],"#,
        r#"[true,"\n","#,
        r#"{"values":["","","","<undefined>",""],"#,
        r#""indices":[[0,0],[0,0],[0,0],"<undefined>",[0,0]],"index":0},0],"#,
        r#"[true,"x\nab","#,
        r#"{"values":["ab","ab","ab","ab","<undefined>"],"#,
        r#""indices":[[2,4],[2,4],[2,4],[2,4],"<undefined>"],"index":2},4]]"#,
    ));
    let expected_serialized_output_2 = JsString::from(concat!(
        r#"[[false,"ab!",null,0],"#,
        r#"[false,"","#,
        r#"{"values":["","","","<undefined>","",""],"#,
        r#""indices":[[0,0],[0,0],[0,0],"<undefined>",[0,0],[0,0]],"index":0},0],"#,
        r#"[false,"\n",null,0],[false,"x\nab",null,0],[true,"ab!",null,0],"#,
        r#"[true,"","#,
        r#"{"values":["","","","<undefined>","",""],"#,
        r#""indices":[[0,0],[0,0],[0,0],"<undefined>",[0,0],[0,0]],"index":0},0],"#,
        r#"[true,"\n","#,
        r#"{"values":["","","","<undefined>","",""],"#,
        r#""indices":[[0,0],[0,0],[0,0],"<undefined>",[0,0],[0,0]],"index":0},0],"#,
        r#"[true,"x\nab","#,
        r#"{"values":["ab","ab","ab","ab","<undefined>",""],"#,
        r#""indices":[[2,4],[2,4],[2,4],[2,4],"<undefined>",[4,4]],"index":2},4]]"#,
    ));
    let expected_serialized_output_3 = JsString::from(concat!(
        r#"[[false,"aaaaaa",null,0],[false,"ababa",null,0],[false,"\nab\n",null,0],"#,
        r#"[false,"","#,
        r#"{"values":["","<undefined>","<undefined>","<undefined>","<undefined>"],"#,
        r#""indices":[[0,0],"<undefined>","<undefined>","<undefined>","<undefined>"],"index":0},"#,
        r#"0],[true,"aaaaaa",null,0],[true,"ababa",null,0],"#,
        r#"[true,"\nab\n","#,
        r#"{"values":["","<undefined>","<undefined>","<undefined>","<undefined>"],"#,
        r#""indices":[[0,0],"<undefined>","<undefined>","<undefined>","<undefined>"],"index":0},"#,
        r#"0],"#,
        r#"[true,"","#,
        r#"{"values":["","<undefined>","<undefined>","<undefined>","<undefined>"],"#,
        r#""indices":[[0,0],"<undefined>","<undefined>","<undefined>","<undefined>"],"index":0},"#,
        r#"0]]"#,
    ));

    assert_true(
        r#"
            var m = /^(?<enclosing>(?<empty>)|(?<part>[\q{a|ab}]))$/dv.exec('ab');
            m[0] === 'ab' && m.groups.enclosing === 'ab' && m.groups.empty === undefined && m.groups
                .part === 'ab' && Object.keys(m.groups).join(',') === 'enclosing,empty,part' && m.indices
                .groups.part === m.indices[3]
        "#,
    );
    assert_true(
        r#"
            var m = /(?<enclosing>(?<part>[\q{a|ab}])|(?<empty>))$/dv.exec('ab!');
            m.index === 3 && m[0] === '' && m.groups.enclosing === '' && m.groups.part === undefined && m
                .groups.empty === '' && m.indices.groups.enclosing[0] === 3 && m.indices.groups.empty[
                0] === 3
        "#,
    );
    assert_true(
        r#"
            var r = /^(?<enclosing>(?<part>[\q{a|ab}])|(?<empty>))/dvgy;
            r.lastIndex = 1;
            var m = r.exec('!ab');
            m === null && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            var r = /^(?<enclosing>(?<empty>)|(?<part>[\q{a|ab}]))$/dvgm,
                a = Array.from('\n'.matchAll(r));
            a.length === 2 && a[0].index === 0 && a[1].index === 1 && a.every(m => m.groups.enclosing ===
                '' && m.groups.empty === '' && m.groups.part === undefined) && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            var r = /^(?<enclosing>(?<part>[\q{😀|😀a}])|(?<empty>))$/dvgy;
            r.lastIndex = 1;
            var m = r.exec('😀a');
            m.index === 0 && m[0] === '😀a' && m.groups.enclosing === m[0] && m.groups.part === m[0] && m
                .groups.empty === undefined && m.indices.groups.enclosing[1] === 3 && m.indices.groups
                .part === m.indices[2] && r.lastIndex === 3
        "#,
    );
    assert_true(
        r#"
            var r = /^(?<enclosing>(?<\u{1D49C}>[\q{s|sa|k|ka}])|(?<empty>))$/dvi,
                m = r.exec('ſ');
            m[0] === 'ſ' && m.groups.enclosing === 'ſ' && m.groups.𝒜 === 'ſ' && m.groups.empty ===
                undefined && m.indices.groups.𝒜 === m.indices[2] && r.source.indexOf('1D49C') !== -1
        "#,
    );
    assert_true(
        r#"
            var m = /(?<enclosing>(?<part>[\q{a|a\n}])|(?<empty>))$/dvm.exec('a\nx');
            m[0] === 'a' && m.index === 0 && m.groups.enclosing === 'a' && m.groups.part === 'a' && m
                .groups.empty === undefined && m.indices.groups.part[1] === 1
        "#,
    );
    assert_true(
        r#"
            var m = /(?<enclosing>(?<part>[\q{a|ab|abc}])\B|(?<empty>))$/dv.exec('abc');
            m.index === 3 && m[0] === '' && m.groups.enclosing === '' && m.groups.part === undefined && m
                .groups.empty === '' && m.indices.groups.empty === m.indices[3]
        "#,
    );
    assert_true(
        r#"
            var r = /^(?<enclosing>(?<part>[\q{a|ab}])|(?<empty>))$/dvgm,
                a = Array.from('ab\n\nx\na'.matchAll(r));
            a.length === 3 && a.map(m => m.index + ':' + m[0]).join('|') === '0:ab|3:|6:a' && a.every(m =>
                    m.groups.enclosing === m[0]) && a[1].groups.part === undefined && a[1].groups.empty ===
                '' && a[1].indices.groups.empty === a[1].indices[3] && r.lastIndex === 0
        "#,
    );
    assert_true(
        r#"
            var calls = 0,
                out = 'ab\n\nx\na'.replace(/^(?<enclosing>(?<part>[\q{a|ab}])|(?<empty>))$/vgm, function(
                    all, outer, p, e, offset, input, groups) {
                    calls++;
                    return arguments.length === 7 && outer === all && groups.enclosing === all &&
                        groups.part === p && groups.empty === e && input === 'ab\n\nx\na' ? (p ===
                            undefined ? '<E>' : '<' + p + '>') : 'bad'
                });
            out === '<ab>\n<E>\nx\n<a>' && calls === 3
        "#,
    );
    assert_true(
        r#"
            var r = /(?<enclosing>(?<part>[\q{a|ab}])|(?<empty>))$/vg;
            r.lastIndex = 9;
            var a = 'ab!'.split(r);
            '!ab'.search(r) === 1 && r.lastIndex === 9 && a.length === 1 && a[0] === 'ab!'
        "#,
    );
    assert_true(
        r#"
            var r = /^(([\q{|a|ab}])|())$/vg;
            Object.defineProperty(r, 'lastIndex', {
                writable: false
            });
            var caught = false;
            try {
                r.exec('')
            } catch (e) {
                caught = e instanceof TypeError
            }
            caught && r.lastIndex === 0
        "#,
    );
    let mut realm = Realm::default();
    realm.eval(r"var r=/^(?<enclosing>(?<empty>)|(?<part>[\q{a|ab}]))$/dvg,clone=new RegExp(r),m=r.exec('ab')").unwrap();
    realm.collect(usize::MAX).unwrap();
    assert_eq!(
        realm.eval(
            r#"
                var n = clone.exec('');
                m.groups.enclosing === 'ab'
                    && m.groups.part === 'ab'
                    && m.groups.empty === undefined
                    && m.indices.groups.part === m.indices[3]
                    && n.groups.enclosing === ''
                    && n.groups.empty === ''
                    && n.groups.part === undefined
                    && n.indices.groups.empty === n.indices[2]
                    && clone.source === r.source
                    && r.lastIndex === 2;
            "#,
        ),
        Ok(Value::Boolean(true))
    );
    assert_true(
        r#"
            var marker = 0,
                m;
            try {
                m = /^\b((([\q{a|ab}])|()))$/dv.exec('ab')
            } finally {
                marker = 3
            }
            marker === 3 && m.length === 5 && m[0] === 'ab' && m[1] === 'ab' && m[2] === 'ab' && m[3] ===
                'ab' && m[4] === undefined && m.indices[1][1] === 2 && /^\b((([\q{a|ab}])|()))$/v.exec(
                '') === null
        "#,
    );
    assert_true(
        r#"
            var marker = 0,
                m;
            try {
                m = /^((([\q{a|ab}])|()))\b$/dv.exec('ab')
            } finally {
                marker = 3
            }
            marker === 3 && m.length === 5 && m[0] === 'ab' && m[1] === 'ab' && m[2] === 'ab' && m[3] ===
                'ab' && m[4] === undefined && m.indices[1][1] === 2 && /^((([\q{a|ab}])|()))\b$/v.exec(
                '') === null
        "#,
    );
    assert_true(&format!(
        r#"
            var marker = 0,
                ok = false;
            try {{
                ok = (function() {{
                    var pattern = "^^((([\\q{{a|ab}}])|()))$$",
                        rows = [],
                        metadata = true;
                    for (var multi of [false, true]) {{
                        var r = new RegExp(pattern, 'dvg' + (multi ? 'm' : ''));
                        metadata = metadata && r.source === pattern;
                        for (var input of ['ab!', '', '\n', 'x\nab']) {{
                            r.lastIndex = 0;
                            var m = r.exec(input),
                                result = null;
                            if (m !== null) result = {{
                                values: Array.from(m, v => v === undefined ? '<undefined>' :
                                    v),
                                indices: Array.from(m.indices, v => v === undefined ?
                                    '<undefined>' : v),
                                index: m.index
                            }};
                            rows.push([multi, input, result, r.lastIndex]);
                        }}
                    }}
                    return metadata && JSON.stringify(rows) === {expected_serialized_output:?}
                }})();
            }} finally {{
                marker = 3
            }}
            ok && marker === 3
        "#
    ));
    assert_true(&format!(
        r#"
            var marker = 0,
                ok = false;
            try {{
                ok = (function() {{
                    var pattern = "^((([\\q{{a|ab}}])|()))()$",
                        rows = [],
                        metadata = true;
                    for (var multi of [false, true]) {{
                        var r = new RegExp(pattern, 'dvg' + (multi ? 'm' : ''));
                        metadata = metadata && r.source === pattern;
                        for (var input of ['ab!', '', '\n', 'x\nab']) {{
                            r.lastIndex = 0;
                            var m = r.exec(input),
                                result = null;
                            if (m !== null) result = {{
                                values: Array.from(m, v => v === undefined ? '<undefined>' :
                                    v),
                                indices: Array.from(m.indices, v => v === undefined ?
                                    '<undefined>' : v),
                                index: m.index
                            }};
                            rows.push([multi, input, result, r.lastIndex]);
                        }}
                    }}
                    return metadata && JSON.stringify(rows) === {expected_serialized_output_2:?}
                }})();
            }} finally {{
                marker = 3
            }}
            ok && marker === 3
        "#
    ));
    assert_true(&format!(
        r#"
            var marker = 0,
                ok = false;
            try {{
                ok = (function() {{
                    var pattern = "^((([\\q{{a|ab}}])|()))?$",
                        rows = [],
                        metadata = true;
                    for (var multi of [false, true]) {{
                        var r = new RegExp(pattern, 'dvg' + (multi ? 'm' : ''));
                        metadata = metadata && r.source === pattern;
                        for (var input of ['aaaaaa', 'ababa', '\nab\n', '']) {{
                            r.lastIndex = 0;
                            var m = r.exec(input),
                                result = null;
                            if (m !== null) result = {{
                                values: Array.from(m, v => v === undefined ? '<undefined>' :
                                    v),
                                indices: Array.from(m.indices, v => v === undefined ?
                                    '<undefined>' : v),
                                index: m.index
                            }};
                            rows.push([multi, input, result, r.lastIndex]);
                        }}
                    }}
                    return metadata && JSON.stringify(rows) === {expected_serialized_output_3:?}
                }})();
            }} finally {{
                marker = 3
            }}
            ok && marker === 3
        "#
    ));
    assert_true(
        r#"
            var pattern = "^((([\\q{a|ab}])|(\\b)?))$",
                input = "aba",
                r = new RegExp(pattern, "dv"),
                m = r.exec(input);
            r.source === pattern && r.flags === "dv" && r.hasIndices && r.unicodeSets && (m === null || (m
                .input === input && m.groups === undefined && m.indices.groups === undefined &&
                Object.hasOwn(m, "groups") && Object.hasOwn(m.indices, "groups"))) && JSON.stringify(
                m === null ? null : [Array.from(m, v => v === undefined ? "<undefined>" : v), Array
                    .from(m.indices, v => v === undefined ? "<undefined>" : v), m.index, r.lastIndex
                ]) === "null"
        "#,
    );
    for pattern in [
        r"^\b((([\q{ab}&&\p{Any}&&\p{RGI_Emoji}])|()))$",
        r"^((([\q{ab}&&\p{Any}&&\p{RGI_Emoji}])|()))\b$",
        r"^^((([\q{ab}&&\p{Any}&&\p{RGI_Emoji}])|()))$$",
        r"^((([\q{ab}&&\p{Any}&&\p{RGI_Emoji}])|()))()$",
        r"^((([[\q{a|ab}]&&\p{RGI_Emoji}])|()))?$",
        r"^((([\q{a|ab}])|()|()))$",
        r"^((([\q{a|ab}])|([\q{}])))$",
        r"^((([\q{a|ab}])|\1))$",
        r"^((\b\B([\q{ab}&&\p{Any}&&\p{RGI_Emoji}])|(^)))$",
        r"^((([\q{a|ab}])+|(^)))$",
        r"^((([\q{a|ab}])|()))\$",
    ] {
        let mut realm = Realm::default();
        crate::common::regexp_oracle::assert_matches_reference(
            &mut realm,
            &format!(
                "var marker=0;try{{new RegExp({:?},'v').test('ab')}}catch{{marker=1}}finally{{marker=2}};marker",
                JsString::from(pattern)
            ),
        );
    }
}
