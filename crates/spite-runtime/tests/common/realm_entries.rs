//! Shared count of entries retained by an initialized realm.

// Intrinsic objects plus the global lexical environment and global object.
pub const REALM_ENTRIES: usize = 591 + if cfg!(feature = "annex_b") { 18 } else { 0 };
