//! Indexed match results for repeated noncapturing branches and assertions.

use crate::common::regexp_matches::indexed_exec_matrix;
use spite_core::JsString;

#[test]
fn repeated_branches() {
    let rows = branch_matrix(&[
        r"((?:a)|(?:b))+",
        r"(((?:a)|(?:[ſK]))){0,3}?",
        r"(?:(?:.)|(?:\n)){2,4}",
        r"((?:\d)|(?:\D))*",
        r"^((?:\p{Join_C})|(?:\p{NChar}))+$",
        r"((?:😀)|(?:a)){1,3}$",
        r"((?:\uD800)|(?:\uDC00)){0,2}?",
        r"((?:\|)|(?:a))+",
        r"((?:\ba)|(?:b\b))+",
        r"((?:^a)|(?:b$)){1,2}$",
        r"((?:[a\|])|(?:b))??",
        r"((?:\B.)|(?:\b[aſK])){1,3}",
        r"((?:a$)|(?:^b))+",
        r"^((?:[a-z])|(?:\p{Join_C})){0,2}$",
        r"((?:\u{61})|(?:\u{1f600}))?",
        r"((?:^\B.$)|(?:\ba\b)){1,3}$",
    ]);
    insta::assert_snapshot!(rows);
}

#[test]
fn repeated_branches_with_word_boundaries() {
    let rows = branch_matrix(&[
        r"\b((?:a)|(?:b))+\B",
        r"\B(((?:a)|(?:[ſK]))){0,3}?\b",
        r"\b(?:(?:.)|(?:\n)){2,4}\b",
        r"\B((?:\d)|(?:\D))*",
        r"^((?:\p{Join_C})|(?:\p{NChar}))+\B$",
        r"\b((?:😀)|(?:a)){1,3}\b$",
        r"((?:\uD800)|(?:\uDC00)){0,2}?\b",
        r"\b((?:\|)|(?:a))+",
        r"\b((?:\ba)|(?:b\b))+\B",
        r"((?:^a)|(?:b$)){1,2}\b$",
        r"\B((?:[a\|])|(?:b))??\B",
        r"\B((?:\B.)|(?:\b[aſK])){1,3}\b",
        r"((?:a$)|(?:^b))+\b",
        r"^\b((?:[a-z])|(?:\p{Join_C})){0,2}\B$",
        r"((?:\u{61})|(?:\u{1f600}))?\b",
        r"\B((?:^\B.$)|(?:\ba\b)){1,3}\B$",
    ]);
    insta::assert_snapshot!(rows);
}

#[test]
fn assertions_next_to_branch_groups() {
    let rows = branch_matrix(&[
        r"(\b(?:a)|(?:b)\b)+",
        r"(^(?:a)|(?:b)$){1,2}$",
        r"(\B(?:.)|\b(?:[aſK])){1,3}",
        r"((?:a)$|^(?:b))+",
        r"(^\B(?:.)$|\b(?:a)\b){1,3}$",
    ]);
    insta::assert_snapshot!(rows);
}

#[test]
fn assertions_next_to_branch_groups_with_word_boundaries() {
    let rows = branch_matrix(&[
        r"\b(\b(?:a)|(?:b)\b)+\B",
        r"(^(?:a)|(?:b)$){1,2}\b$",
        r"\B(\B(?:.)|\b(?:[aſK])){1,3}\b",
        r"((?:a)$|^(?:b))+\b",
        r"\B(^\B(?:.)$|\b(?:a)\b){1,3}\B$",
    ]);
    insta::assert_snapshot!(rows);
}

#[test]
fn line_assertions_next_to_branch_groups() {
    let rows = branch_matrix(&[r"(^(?:\B.)$|(?:\ba\b)){1,3}$"]);
    insta::assert_snapshot!(rows);
}

#[test]
fn line_assertions_next_to_branch_groups_with_word_boundaries() {
    let rows = branch_matrix(&[r"\B(^(?:\B.)$|(?:\ba\b)){1,3}\B$"]);
    insta::assert_snapshot!(rows);
}

#[test]
fn assertion_sequences() {
    let rows = branch_matrix(&[
        r"(\b\b(?:a)|(?:b)\b\b)+",
        r"(^^(?:a)|(?:b)$$){1,2}$",
        r"(\B\B(?:.)|\b\b(?:[aſK])){1,3}",
        r"((?:a)$$|^^(?:b))+",
        r"(\B^\B(?:.)$$|\b\b(?:a)\b\b){1,3}$",
    ]);
    insta::assert_snapshot!(rows);
}

#[test]
fn assertion_sequences_with_word_boundaries() {
    let rows = branch_matrix(&[
        r"\b(\b\b(?:a)|(?:b)\b\b)+\B",
        r"(^^(?:a)|(?:b)$$){1,2}\b$",
        r"\B(\B\B(?:.)|\b\b(?:[aſK])){1,3}\b",
        r"((?:a)$$|^^(?:b))+\b",
        r"\B(\B^\B(?:.)$$|\b\b(?:a)\b\b){1,3}\B$",
    ]);
    insta::assert_snapshot!(rows);
}

#[test]
fn nested_assertions() {
    let rows = branch_matrix(&[
        r"((?:\b(?:\ba))|(?:(?:b\b)\b))+",
        r"((?:^(?:^a))|(?:(?:b$)$)){1,2}$",
        r"((?:\B(?:\B.))|(?:\b(?:\b[aſK]))){1,3}",
        r"((?:(?:a$)$)|(?:^(?:^b)))+",
        r"((?:\B^(?:\B.$)$)|(?:\b(?:\ba\b)\b)){1,3}$",
    ]);
    insta::assert_snapshot!(rows);
}

#[test]
fn nested_assertions_with_word_boundaries() {
    let rows = branch_matrix(&[
        r"\b((?:\b(?:\ba))|(?:(?:b\b)\b))+\B",
        r"((?:^(?:^a))|(?:(?:b$)$)){1,2}\b$",
        r"\B((?:\B(?:\B.))|(?:\b(?:\b[aſK]))){1,3}\b",
        r"((?:(?:a$)$)|(?:^(?:^b)))+\b",
        r"\B((?:\B^(?:\B.$)$)|(?:\b(?:\ba\b)\b)){1,3}\B$",
    ]);
    insta::assert_snapshot!(rows);
}

fn branch_matrix(atoms: &[&str]) -> String {
    let patterns = atoms.iter().map(|atom| format!("(?<outer>{atom})"));
    let flags = ["dug", "diumg", "divmg", "divy", "dsumg", "disvmy"];
    let inputs = [
        JsString::from("Aaaa\nAA"),
        JsString::from("A\r\n\u{200c}\u{200d}\u{ffff}\u{10ffff}"),
        JsString::from("😀??aaſK"),
        JsString::from_code_units(vec![0x61, 0xd800, 0x61, 0xdc00]),
        JsString::from(""),
    ];
    indexed_exec_matrix(patterns, &flags, inputs)
}
