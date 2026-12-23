//! Id lookups for bulk edits: a list of ids becomes a set, so that each object is checked in one
//! lookup rather than against the whole list (#913).

use std::collections::BTreeSet;

/// The ids given, as a set, so that a long list is matched in one lookup per object.
#[must_use]
pub fn id_set(ids: &[u64]) -> BTreeSet<u64> {
    ids.iter().copied().collect()
}
