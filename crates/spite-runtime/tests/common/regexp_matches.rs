//! Match observations for RegExp consumer snapshots.
//!
//! The report keeps capture slots, UTF-16 ranges, named aliases, and group
//! prototype checks visible as separate fields. Undefined slots use a sentinel.

use super::eval_string;
use spite_core::JsString;
use spite_runtime::{Realm, Value};
use std::fmt::Write;

/// Appends an indexed exec result from a fresh Realm at its initial lastIndex.
#[track_caller]
pub fn append_exec_snapshot(
    rows: &mut String,
    source: &JsString,
    flags: &JsString,
    text: &JsString,
) {
    let program = format!(
        r#"
            let regexp = new RegExp({source:?}, {flags:?});
            let result = regexp.exec({text:?});
            JSON.stringify(result === null ? {{
                match: null,
                lastIndex: regexp.lastIndex
            }} : {{
                matches: [...result],
                index: result.index,
                input: result.input,
                groups: result.groups,
                indices: result.indices,
                indicesGroups: result.indices.groups,
                lastIndex: regexp.lastIndex,
                source: regexp.source
            }})
        "#
    );
    let result = Realm::default().eval(&program);
    let Ok(Value::String(value)) = result else {
        panic!("{program}\nexpected JSON, got {result:?}");
    };
    writeln!(rows, "{source:?} flags={flags:?} input={text:?} {value:?}").unwrap();
}

/// Records indexed exec results at each starting offset in a fresh Realm.
///
/// Every flag set must include `d`. Inputs may include unpaired UTF-16 surrogates.
#[track_caller]
pub fn indexed_exec_matrix(
    patterns: impl IntoIterator<Item = impl AsRef<str>>,
    flags: &[&str],
    inputs: impl IntoIterator<Item = impl Into<JsString>>,
) -> String {
    let inputs: Vec<JsString> = inputs.into_iter().map(Into::into).collect();
    let mut rows = String::new();
    for pattern in patterns {
        let pattern = JsString::from(pattern.as_ref());
        for flags in flags {
            for input in &inputs {
                for start in last_index_cases(input.len()) {
                    let source = format!(
                        r#"
                            let r = new RegExp({pattern:?}, '{flags}');
                            r.lastIndex = {start};
                            let m = r.exec({input:?});
                            JSON.stringify(m === null ? {{
                                match: null,
                                lastIndex: r.lastIndex
                            }} : {{
                                matches: [...m],
                                index: m.index,
                                input: m.input,
                                groups: m.groups,
                                indices: m.indices,
                                indexGroups: m.indices.groups,
                                lastIndex: r.lastIndex,
                                source: r.source
                            }})
                        "#
                    );
                    let result = eval_string(&mut Realm::default(), &source);
                    writeln!(
                        rows,
                        "{pattern:?} flags={flags:?} input={input:?} lastIndex={start} => {result}"
                    )
                    .unwrap();
                }
            }
        }
    }
    rows
}

/// Starting offsets for match-result matrices, including the UTF-16 end boundary.
///
/// Short inputs can make the end or past-end offset coincide with 0, 1, or 2.
/// Each distinct offset is evaluated once.
pub fn last_index_cases(input_length: usize) -> Vec<usize> {
    let mut indices = vec![0, 1, 2, input_length, input_length + 1];
    indices.sort_unstable();
    indices.dedup();
    indices
}

pub const DESCRIBE_MATCH: &str = r#"
function describeMatch(match) {
    if (match === null) return null;
    var groupNames = match.groups === undefined ? [] : Object.keys(match.groups);
    return {
        matches: Array.from(match, value => value === undefined ? '<undefined>' : value),
        indices: Array.from(match.indices, value => value === undefined ? '<undefined>' : value),
        index: match.index,
        input: match.input,
        groupNames: groupNames,
        namedCaptures: groupNames.map(name =>
            match.groups[name] === undefined ? '<undefined>' : match.groups[name]),
        namedIndices: groupNames.map(name =>
            match.indices.groups[name] === undefined ? '<undefined>' : match.indices.groups[name]),
        namedAliasesValid: groupNames.every((name, slot) =>
            Object.hasOwn(match.groups, name) && Object.hasOwn(match.indices.groups, name) &&
            match.groups[name] === match[slot + 1] &&
            match.indices.groups[name] === match.indices[slot + 1]),
        groupsPrototypeValid: match.groups === undefined ||
            Object.getPrototypeOf(match.groups) === null
    };
}
"#;
