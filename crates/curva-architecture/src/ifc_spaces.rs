//! Spaces for the IFC export: each space's floor outline, height, name and net floor area, and the
//! level it is on. A space is a label with the id of its outline and its words as user text.

use curva_document::spaces::{
    HEIGHT_KEY, LEVEL_KEY, NAME_KEY, NUMBER_KEY, OUTLINE_KEY, area, square_metres,
};
use curva_document::{Document, Object, Shape};
use curva_ifc::Space;

/// The space `label` is, with the level's id it is on, or why it cannot be written. `unit_mm` is
/// the model's unit, in millimetres.
pub(crate) fn space_of(
    doc: &Document,
    label: &Object,
    unit_mm: f64,
) -> Result<(Option<u64>, Space), String> {
    let outline_id: u64 = label
        .user_text
        .get(OUTLINE_KEY)
        .and_then(|id| id.parse().ok())
        .ok_or_else(|| "it has no outline".to_owned())?;
    let points = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == outline_id)
        .and_then(|o| o.shape.curve())
        .and_then(|curve| curve.sample().ok())
        .filter(|points| points.len() >= 3)
        .ok_or_else(|| "its outline is gone".to_owned())?;
    let height_units: f64 = label
        .user_text
        .get(HEIGHT_KEY)
        .and_then(|h| h.parse().ok())
        .ok_or_else(|| "it has no height".to_owned())?;
    let name = label
        .user_text
        .get(NAME_KEY)
        .filter(|n| !n.is_empty())
        .cloned()
        .unwrap_or_else(|| "Space".into());
    let number = label
        .user_text
        .get(NUMBER_KEY)
        .filter(|n| !n.is_empty())
        .cloned()
        .unwrap_or_else(|| name.clone());
    let level_name = label.user_text.get(LEVEL_KEY).cloned().unwrap_or_default();
    let level = doc
        .state()
        .levels
        .highest_first()
        .into_iter()
        .find(|l| l.name == level_name)
        .map(|l| l.id);
    let outline = points
        .iter()
        .map(|p| [p[0] * unit_mm, p[1] * unit_mm])
        .collect();
    let net_floor_area_m2 = square_metres(area(&points), unit_mm);
    Ok((
        level,
        Space {
            object: Some(label.id),
            number,
            name,
            outline,
            height: height_units * unit_mm,
            net_floor_area_m2,
        },
    ))
}

/// Whether a text object is a space's label.
pub(crate) fn is_label(object: &Object) -> bool {
    matches!(object.shape, Shape::Annotation(_)) && object.user_text.contains_key(OUTLINE_KEY)
}
