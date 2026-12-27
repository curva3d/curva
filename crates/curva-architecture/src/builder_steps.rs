//! The steps of `builder::rebuild` that sort the stale objects, find the walls' old places and keep
//! one copy of each door. Split out of `builder.rs` to keep that file under the size limit.

use crate::curtain_walls::CURTAIN_TYPE;
use crate::joins::Bounds;
use crate::members;
use crate::slabs::SLAB_TYPE;
use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::Rebuilt;
use std::collections::{BTreeSet, HashSet};

/// Sorts the stale objects by what rebuilds them: walls (a door's wall counts), slabs, columns and
/// beams. The beams whose corner cuts changed come in with the columns and beams.
pub(super) fn sort_stale(
    doc: &Document,
    stale: &[u64],
    corner_beams: Vec<u64>,
) -> (BTreeSet<u64>, Vec<u64>, Vec<u64>, Vec<u64>) {
    let mut walls = BTreeSet::new();
    let mut floors = Vec::new();
    let mut column_beams = Vec::new();
    let mut curtains = Vec::new();
    for &id in stale {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        match object.host {
            // A door changes its wall's opening, and the wall its door's lining.
            Some(host) => {
                walls.insert(host.wall);
            }
            None if object.opo_type == WALL_TYPE => {
                walls.insert(id);
            }
            None if object.opo_type == SLAB_TYPE => floors.push(id),
            None if object.opo_type == CURTAIN_TYPE => curtains.push(id),
            None if object.opo_type == members::COLUMN_TYPE
                || object.opo_type == members::BEAM_TYPE =>
            {
                column_beams.push(id);
            }
            None => {}
        }
    }
    for id in corner_beams {
        if !column_beams.contains(&id) {
            column_beams.push(id);
        }
    }
    (walls, floors, column_beams, curtains)
}

/// The roofs among the stale objects, each on its own (a roof's copy is made by its own builder).
pub(super) fn roofs_of(doc: &Document, stale: &[u64]) -> Vec<u64> {
    stale
        .iter()
        .copied()
        .filter(|&id| {
            doc.opo_object(id)
                .is_some_and(|o| o.host.is_none() && o.opo_type == crate::roofs::ROOF_TYPE)
        })
        .collect()
}

/// Where the walls stood before, so the walls they met there let go of their corners: their built
/// copies as built, where they stood (a moved wall's placement has moved already).
pub(super) fn walls_before(doc: &Document, walls: &BTreeSet<u64>) -> Vec<Bounds> {
    walls
        .iter()
        .filter_map(|&wall| {
            let built = doc.opo_object(wall)?.built?;
            let copy = doc.definitions().iter().find(|d| d.id == built)?;
            copy.objects
                .iter()
                .filter_map(|o| o.shape.bounds())
                .reduce(|(lo, hi), (a, b)| {
                    (
                        std::array::from_fn(|k| lo[k].min(a[k])),
                        std::array::from_fn(|k| hi[k].max(b[k])),
                    )
                })
        })
        .collect()
}

/// A door's copy is made once: later doors of the same key, and doors whose copy the document
/// already keeps, take that one. A copy kept without its plan data (from before #987) is made again,
/// not taken as it is.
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
