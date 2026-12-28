//! `Roof` with `FromWalls`: the walls picked (or else every wall on the current level), their outer
//! face. The Overhang is the roof's own setting, which moves its eaves out once when it is built, so
//! the record measures the outer face itself. The roof sits on the highest wall's top, unless its
//! Elevation is typed, and says so when the walls differ in height. It keeps the record of the walls
//! it follows, and the change path follows the same record. Where the walls do not close, the message
//! names the wall after which they stop meeting.

use super::slab::Floor;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, StepDef};
use curva_architecture::levels;
use curva_architecture::slab_walls::{FOLLOWS, outline_for_record, record_value};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::floor_area::Measure;
use curva_document::follows_walls::{FollowsWalls, Gap, chain};
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// The prompt for the walls: Enter takes every wall on the current level.
const PROMPT: &str = "prompt.roof.walls";

/// What a roof made from walls is built from, and what it says about them.
pub(super) struct FromWalls {
    /// The walls it follows, and how its outline is measured from them.
    pub(super) record: FollowsWalls,
    /// The highest wall's top, in metres above the roof's level.
    pub(super) top: Option<f64>,
    /// That top, when the walls differ in height; otherwise none.
    pub(super) differ: Option<f64>,
}

/// The step that asks for the walls.
pub(super) fn steps(_cx: &Context<'_>) -> Vec<StepDef> {
    vec![StepDef::objects(PROMPT).optional()]
}

fn is_wall(doc: &Document, id: u64) -> bool {
    doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE)
}

/// The walls a roof follows: those picked, else every wall on the current level.
fn walls_picked(cx: &Context<'_>) -> Vec<u64> {
    let picked: Vec<u64> = objects(cx, 0)
        .iter()
        .copied()
        .filter(|&id| is_wall(cx.doc, id))
        .collect();
    if !picked.is_empty() {
        return picked;
    }
    cx.doc
        .state()
        .levels
        .current()
        .map_or_else(Vec::new, |level| {
            cx.doc.state().levels.walls_on_level(level.id)
        })
}

/// A wall's top, in metres above its base: the height its object keeps.
fn wall_top(doc: &Document, id: u64) -> Option<f64> {
    let object = doc.opo_object(id)?;
    let unit = doc.state().unit.millimetres();
    let base = object.inputs.get(PATH)?.first()?[2] * unit;
    let values = levels::values_on_level(
        &doc.state().levels,
        unit,
        object.level.clone(),
        &object.values,
        base,
    );
    values.get("unconnected_height")?.as_f64()
}

/// Where the walls stop meeting, from their centre lines: the wall after which the next one does not
/// start. When they do meet, the walls simply lack an outline.
fn gap(doc: &Document, walls: &[u64]) -> Message {
    let paths: Vec<Vec<Point>> = walls
        .iter()
        .filter_map(|&id| doc.opo_object(id))
        .filter_map(|object: &OpoObject| object.inputs.get(PATH).cloned())
        .collect();
    match chain(&paths, 1.0) {
        Err(Gap(index)) => Message::with("error.roof.gap", vec![(index + 1).to_string()]),
        Ok(_) => Message::new("error.roof.walls"),
    }
}

/// The floor of the walls, outside by the Overhang, and what the roof says about them.
///
/// # Errors
/// A message when there is no wall, or the walls do not close (naming where).
pub(super) fn floors(cx: &Context<'_>) -> Result<(Vec<Floor>, FromWalls), Message> {
    let doc: &Document = cx.doc;
    let walls = walls_picked(cx);
    if walls.is_empty() {
        return Err(Message::new("error.roof.walls"));
    }
    // No offset here: the roof's overhang (its own setting, applied when the solids are built) is the
    // only push outward, so the eaves do not reach out twice.
    let record = FollowsWalls {
        walls: walls.clone(),
        measure: Measure::Outer,
        offset: 0.0,
    };
    // The same outline the change path gives the roof later, so the two never disagree.
    let outline = outline_for_record(doc, &record)
        .map_err(|_| gap(doc, &walls))?
        .into_iter()
        .next()
        .ok_or_else(|| Message::new("error.roof.walls"))?;
    let floors = vec![Floor {
        outline,
        holes: Vec::new(),
    }];
    let heights: Vec<f64> = walls.iter().filter_map(|&id| wall_top(doc, id)).collect();
    let highest = heights.iter().copied().reduce(f64::max);
    let lowest = heights.iter().copied().reduce(f64::min);
    let differ = match (highest, lowest) {
        (Some(high), Some(low)) if high - low > 1e-9 => Some(high),
        _ => None,
    };
    Ok((
        floors,
        FromWalls {
            record,
            top: highest,
            differ,
        },
    ))
}

/// The message for a roof made from walls whose heights differ: it says the highest was used.
pub(super) fn heights_message(walls: &FromWalls) -> Option<Message> {
    walls
        .differ
        .map(|top| Message::with("done.roof.heights", vec![format!("{top:.2}")]))
}

/// Keeps the record on the roof object, so it can follow its walls.
pub(super) fn attach(roof: &mut OpoObject, walls: &FromWalls) {
    roof.values
        .insert(FOLLOWS.to_owned(), record_value(&walls.record));
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::levels::OnLevel;
    use serde_json::json;

    #[test]
    fn a_wall_reaching_the_level_above_tops_out_at_that_level_whatever_its_own_height() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        doc.add_level("Upper", 3000.0).unwrap();
        let mut wall =
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [8000.0, 0.0, 0.0]]);
        wall.values.insert("unconnected_height".into(), json!(5.0));
        wall.level = Some(OnLevel {
            id: ground,
            reaches_above: true,
        });
        let id = doc.add_opo(wall);
        let top = wall_top(&doc, id).expect("a top");
        assert!((top - 3.0).abs() < 1e-9, "{top}");
    }
}
