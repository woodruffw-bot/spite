//! Full default case mappings from the versioned Unicode Character Database.

use crate::case_data::{CASE_IGNORABLE, CASED, LOWERCASE, UPPERCASE};
use crate::unicode;

/// Returns the full, context-independent Unicode default case mapping as UTF-16.
///
/// Returns `None` for unchanged scalars. Lowercase callers must additionally apply
/// Unicode's Final_Sigma context rule to U+03A3 using the original input text.
#[must_use]
pub fn unicode_case_mapping(point: char, uppercase: bool) -> Option<&'static [u16]> {
    let table = if uppercase { UPPERCASE } else { LOWERCASE };
    table
        .binary_search_by_key(&(point as u32), |&(cp, _)| cp)
        .ok()
        .map(|i| table[i].1)
}

/// Returns the pinned Unicode Cased property used in default contextual casing.
#[must_use]
pub fn is_unicode_cased(point: char) -> bool {
    if point.is_ascii() {
        point.is_ascii_alphabetic()
    } else {
        unicode::contains(CASED, point as u32)
    }
}

/// Returns the pinned Unicode Case_Ignorable property used in contextual casing.
///
/// A scalar may be both Cased and Case_Ignorable. Context scans ignore it first.
#[must_use]
pub fn is_unicode_case_ignorable(point: char) -> bool {
    if point.is_ascii() {
        // The five ASCII Case_Ignorable points in the pinned Unicode data.
        matches!(point, '\u{27}' | '.' | ':' | '^' | '`')
    } else {
        unicode::contains(CASE_IGNORABLE, point as u32)
    }
}
