//! The steps of `builder::rebuild` that sort the stale objects, find the walls' old places and keep
//! one copy of each door. Split out of `builder.rs` to keep that file under the size limit.

use curva_document::Document;
use curva_document::opo::Rebuilt;
use std::collections::HashSet;

pub(super) fn keep_first_copies(doc: &Document, out: &mut [Rebuilt]) {
    let mut given = HashSet::new();
    for made in out {
        let kept_with_plan = doc
            .definitions()
            .iter()
            .any(|d| d.opo.as_deref() == Some(made.key.as_str()) && d.plan.is_some());
        if made.placement.is_none() && (!given.insert(made.key.clone()) || kept_with_plan) {
            made.shapes = None;
            made.plan = None;
        }
    }
}
