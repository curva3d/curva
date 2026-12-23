//! The ids given, as a set, so that a long list is matched in one lookup per object (#913).
use std::collections::BTreeSet;

pub(crate) fn id_set(ids: &[u64]) -> BTreeSet<u64> {
    ids.iter().copied().collect()
}
