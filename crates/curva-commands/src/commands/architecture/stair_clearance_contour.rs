//! `StairClearanceContour` (VisualARQ `vaStairClearanceContour`): pick a stair and the contour of
//! the head room it needs under the floor above comes out as closed polylines, at the height of
//! that floor. Options: `ClearanceHeight`, the head room over the treads, and `SlabThickness`, how
//! thick the floor above is, which sets where its underside is.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::stair_clearance::{footprint, rise};
use curva_architecture::stairs::{PATH, is_stair};
use curva_document::Shape;
use curva_kernel::Curve;

pub(super) const CLEARANCE: &str = "ClearanceHeight";
const THICKNESS: &str = "SlabThickness";
/// The head room over the treads a stair starts with, in millimetres.
pub(super) const HEAD_ROOM: f64 = 2100.0;

/// The recipe.
#[derive(Default)]
pub struct StairClearanceContour;

impl Recipe for StairClearanceContour {
    const NAME: &'static str = "stairclearancecontour";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(CLEARANCE, HEAD_ROOM, false),
        OptionDef::distance(THICKNESS, 200.0, true),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.stairclearancecontour.stair")
                .one()
                .offering(&[CLEARANCE, THICKNESS]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&id) = objects(cx, 0).first() else {
            return if cx.previewing {
                Ok(Made::default())
            } else {
                Err(Message::new("error.stairclearancecontour.none"))
            };
        };
        let stair = cx
            .doc
            .opo_object(id)
            .filter(|o| is_stair(&o.opo_type))
            .ok_or_else(|| Message::new("error.stair.pick"))?;
        let unit = cx.doc.state().unit.millimetres();
        let geometry = |e: curva_architecture::walls::WallError| {
            Message::with("error.geometry", vec![e.to_string()])
        };
        let base = stair
            .inputs
            .get(PATH)
            .and_then(|p| p.first())
            .map_or(0.0, |p| p[2]);
        let top = base + rise(stair, unit).map_err(geometry)?;
        let ceiling = top - cx.number(THICKNESS);
        let rings = footprint(stair, unit, ceiling, cx.number(CLEARANCE)).map_err(geometry)?;
        if rings.is_empty() {
            return Err(Message::new("error.stair.no_clearance"));
        }
        let add = rings
            .into_iter()
            .filter_map(|mut ring| {
                ring.iter_mut().for_each(|p| p[2] = top);
                Curve::polyline(ring, true).ok()
            })
            .map(Shape::Curve)
            .collect();
        Ok(Made {
            add,
            message: Some(Message::new("done.stairclearancecontour")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
#[path = "stair_clearance_contour_tests.rs"]
mod tests;
