//! `Roof` with `FromWalls`: the walls picked (or else every wall on the current level), their outer
//! face pushed out by the Overhang. The roof sits on the highest wall's top, unless its Elevation is
//! typed, and says so when the walls differ in height. It keeps the record of the walls it follows.
//! Where the walls do not close, the message names the wall after which they stop meeting.

use super::roof::OVERHANG;
use super::slab::Floor;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, StepDef};
use curva_architecture::roof_overhang::offset_outline;
use curva_architecture::slab_walls::{Edge, FOLLOWS, record_value, walls_outline};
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
    doc.opo_object(id)?
        .values
        .get("unconnected_height")?
        .as_f64()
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

/// The floors of the walls, outside by the Overhang, and what the roof says about them.
///
/// # Errors
/// A message when there is no wall, or the walls do not close (naming where).
pub(super) fn floors(cx: &Context<'_>) -> Result<(Vec<Floor>, FromWalls), Message> {
    let doc: &Document = cx.doc;
    let walls = walls_picked(cx);
    if walls.is_empty() {
        return Err(Message::new("error.roof.walls"));
    }
    let loops = walls_outline(doc, &walls, Edge::OuterFace).map_err(|_| gap(doc, &walls))?;
    let overhang = cx.number(OVERHANG);
    let mut floors = Vec::new();
    for outline in &loops {
        let outline =
            offset_outline(outline, overhang).map_err(|_| Message::new("error.roof.walls"))?;
        floors.push(Floor {
            outline,
            holes: Vec::new(),
        });
    }
    if floors.is_empty() {
        return Err(Message::new("error.roof.walls"));
    }
    let heights: Vec<f64> = walls.iter().filter_map(|&id| wall_top(doc, id)).collect();
    let highest = heights.iter().copied().reduce(f64::max);
    let lowest = heights.iter().copied().reduce(f64::min);
    let differ = match (highest, lowest) {
        (Some(high), Some(low)) if high - low > 1e-9 => Some(high),
        _ => None,
    };
    let record = FollowsWalls {
        walls,
        measure: Measure::Outer,
        offset: overhang,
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
