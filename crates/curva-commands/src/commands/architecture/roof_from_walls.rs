//! `Roof` with `FromWalls`: the roof's outline is the outer face of the walls on the current level,
//! pushed out by the `Overhang`. The roof keeps a [`FollowsWalls`] record of the walls it follows.
//! Where the walls do not close, the message names the wall after which they stop meeting.

use super::slab::Floor;
use crate::Message;
use crate::recipe::{Context, StepDef};
use curva_document::Document;
use curva_document::floor_area::{Measure, wall_outlines};
use curva_document::follows_walls::{FollowsWalls, Gap, chain, outline_again};
use curva_document::opo::OpoObject;
use curva_document::rooms::level_walls;
use curva_kernel::Point;

/// The `Type` option's way of making a roof from walls.
pub(super) const FROM_WALLS: &str = "FromWalls";
/// The key a roof keeps its record of followed walls under, in its values.
pub(super) const FOLLOWS_KEY: &str = "follows_walls";

/// The step that asks for the walls: Enter takes every wall on the current level.
pub(super) fn steps(cx: &Context<'_>) -> Vec<StepDef> {
    let _ = cx;
    vec![StepDef::objects("prompt.roof.walls").optional()]
}

/// The floor the walls on the current level enclose, outside by the overhang, and the record of
/// the walls it follows.
///
/// # Errors
/// A message when there is no wall, or the walls do not close (naming where).
pub(super) fn floors(cx: &Context<'_>) -> Result<(Vec<Floor>, FollowsWalls), Message> {
    let doc: &Document = cx.doc;
    let level = doc.state().levels.current().map(|level| level.id);
    let lines = level_walls(doc, level);
    if lines.is_empty() {
        return Err(Message::new("error.roof.walls"));
    }
    let mm_per_unit = doc.state().unit.millimetres();
    let outlines = wall_outlines(&lines).map_err(|e| Message::with("error.roof.walls", vec![e]))?;
    let (a, b) = (lines[0].start, lines[0].end);
    let pick: Point = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.0];
    let record = FollowsWalls {
        walls: level.map_or_else(Vec::new, |id| doc.walls_on_level(id)),
        measure: Measure::Outer,
        offset: cx.number(super::roof::OVERHANG),
    };
    match outline_again(&outlines, pick, mm_per_unit, &record) {
        Ok(outline) => Ok((
            vec![Floor {
                outline,
                holes: Vec::new(),
            }],
            record,
        )),
        Err(_) => {
            // Nothing closes: name where the walls stop meeting, from their centre lines.
            let paths: Vec<Vec<Point>> = lines.iter().map(|l| vec![l.start, l.end]).collect();
            let place = match chain(&paths, 1.0) {
                Err(Gap(index)) => (index + 1).to_string(),
                Ok(_) => "unknown".to_owned(),
            };
            Err(Message::with("error.roof.gap", vec![place]))
        }
    }
}

/// Keeps the record on the roof object, so it can follow its walls.
pub(super) fn attach(roof: &mut OpoObject, record: &FollowsWalls) {
    if let Ok(value) = serde_json::to_value(record) {
        roof.values.insert(FOLLOWS_KEY.to_owned(), value);
    }
}
