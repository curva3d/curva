//! The file's levels into the document: a level the document has (same name and height) is
//! reused, another is added under a free name, and objects are put on the level they map to.

use super::*;
use crate::archive::Uuid;

/// The levels from the document's own record, when the file has one (#1155-style record, see
/// `own_record`). A record that cannot be read leaves the model's levels as they are, and the
/// record's pieces are not shown as document text.
/// Whether a document level is the file's level: the same name, and the same height within the join
/// tolerance (`tolerance`, in the model's units).
fn same_level(
    own: &curva_document::levels::Level,
    name: &str,
    elevation: f64,
    tolerance: f64,
) -> bool {
    own.name == name && (own.elevation - elevation).abs() <= tolerance
}

/// A name for a level the document does not have: the file's own when it is free, else the next
/// free `name 2`, `name 3`…
fn free_name(levels: &curva_document::levels::Levels, name: &str) -> String {
    let name = if name.trim().is_empty() {
        "Level"
    } else {
        name.trim()
    };
    if levels.named(name).is_none() {
        return name.to_owned();
    }
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|candidate| levels.named(candidate).is_none())
        .unwrap_or_else(|| name.to_owned())
}

/// Into a document that already has levels, the file's levels are not taken over: a file level the
/// document has (same name, same height) maps to it, and any other is added as a new level, under a
/// free name. Each file level maps to a document level, so nothing is left off its level. Returns the
/// map and how many levels were added. Opening a file takes its levels as they are.
pub(super) fn levels_in(
    model: &Model,
    state: &mut State,
    into_existing: bool,
    scale: f64,
) -> (BTreeMap<u64, u64>, usize) {
    let mut map = BTreeMap::new();
    let mut added = 0;
    let Some(decoded) = crate::own_record::from_document_text(&model.document_text) else {
        return (map, added);
    };
    if let crate::own_record::Decoded::Current { body, .. } = decoded
        && let Some(levels) = crate::own_record::levels_from_body(&body)
    {
        if into_existing {
            let tolerance = 1.0 / state.unit.millimetres();
            for level in levels.list() {
                let elevation = level.elevation * scale;
                let own = state
                    .levels
                    .highest_first()
                    .into_iter()
                    .find(|own| same_level(own, &level.name, elevation, tolerance))
                    .map(|own| own.id);
                let id = match own {
                    Some(id) => Some(id),
                    None => {
                        let name = free_name(&state.levels, &level.name);
                        let id = state.levels.add(&name, elevation);
                        if let Some(id) = id {
                            // The file's cut height comes with the level, in the same unit as its elevation.
                            state.levels.set_cut_height(id, level.cut_height * scale);
                            added += 1;
                        }
                        id
                    }
                };
                if let Some(id) = id {
                    map.insert(level.id, id);
                }
            }
        } else {
            state.levels = levels;
        }
    }
    state
        .document_text
        .retain(|key, _| !key.starts_with(crate::own_record::PIECE_KEY));
    (map, added)
}

/// The imported objects keep their level as the document's own level of the same name. One whose
/// level the document does not have is left off its level, so it never stands on another's. Returns
/// how many were left off.
pub(super) fn remap_levels(
    state: &mut State,
    came: &BTreeMap<Uuid, u64>,
    map: &BTreeMap<u64, u64>,
) -> usize {
    let imported: std::collections::BTreeSet<u64> = came.values().copied().collect();
    let mut left_off = 0;
    for object in state
        .objects
        .iter_mut()
        .filter(|o| imported.contains(&o.id))
    {
        let object = std::sync::Arc::make_mut(object);
        if let Shape::Opo(opo) = &mut object.shape
            && let Some(on) = opo.level
        {
            opo.level = map.get(&on.id).map(|&id| curva_document::levels::OnLevel {
                id,
                reaches_above: on.reaches_above,
            });
            if opo.level.is_none() {
                left_off += 1;
            }
        }
    }
    left_off
}

#[cfg(test)]
mod level_match_tests {
    use super::*;
    use curva_document::levels::Level;

    fn own(name: &str, elevation: f64) -> Level {
        Level {
            id: 1,
            name: name.to_owned(),
            elevation,
            cut_height: 0.0,
        }
    }

    /// A file level is the document's own only with the same name and the same height; the same
    /// name at another height, or another name at the same height, is a level to add.
    #[test]
    fn a_level_matches_only_with_its_name_and_height() {
        assert!(same_level(&own("Ground", 0.0), "Ground", 0.0005, 0.001));
        assert!(!same_level(&own("Ground", 0.0), "Ground", 3.0, 0.001));
        assert!(!same_level(&own("Ground", 0.0), "Level 0", 0.0, 0.001));
    }

    /// A name the document has is given a free one: `Ground 2`, then `Ground 3`.
    #[test]
    fn a_taken_name_gets_the_next_free_number() {
        let mut levels = curva_document::levels::Levels::default();
        levels.add("Ground", 0.0);
        assert_eq!(free_name(&levels, "Ground"), "Ground 2");
        levels.add("Ground 2", 3.0);
        assert_eq!(free_name(&levels, "Ground"), "Ground 3");
        assert_eq!(free_name(&levels, "Roof"), "Roof");
    }
}
