//! `SlabSubtractStairClearance` (VisualARQ `vaSlabSubtractStairClearance`): pick a slab and a
//! stair, and the slab gets a hole where the stair needs head room under it. Option:
//! `ClearanceHeight`, the head room over the treads.

use super::stair_clearance_contour::{CLEARANCE, HEAD_ROOM};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE, STAIR_CLEARANCE, STAIR_CUT};
use curva_architecture::stair_clearance::{footprint, within};
use curva_architecture::stairs::is_stair;
use curva_document::Shape;
use curva_kernel::Point;

/// The recipe.
#[derive(Default)]
pub struct SlabSubtractStairClearance;

impl Recipe for SlabSubtractStairClearance {
    const NAME: &'static str = "slabsubtractstairclearance";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::distance(CLEARANCE, HEAD_ROOM, false)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.slabsubtractstairclearance.slab").one(),
            StepDef::objects("prompt.slabsubtractstairclearance.stair")
                .one()
                .offering(&[CLEARANCE]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(&slab_id), Some(&stair_id)) = (objects(cx, 0).first(), objects(cx, 1).first())
        else {
            return Ok(Made::default());
        };
        let slab = cx
            .doc
            .opo_object(slab_id)
            .filter(|o| o.opo_type == SLAB_TYPE)
            .ok_or_else(|| Message::new("error.slab.pick"))?;
        let stair = cx
            .doc
            .opo_object(stair_id)
            .filter(|o| is_stair(&o.opo_type))
            .ok_or_else(|| Message::new("error.stair.pick"))?;
        let outline = slab
            .inputs
            .get(BOUNDARY)
            .ok_or_else(|| Message::new("error.slab.pick"))?;
        let unit = cx.doc.state().unit.millimetres();
        let geometry = |e: curva_architecture::walls::WallError| {
            Message::with("error.geometry", vec![e.to_string()])
        };
        // The slab's underside is what the stair must clear.
        let holes: Vec<Vec<Point>> = (0..)
            .map_while(|n| slab.inputs.get(&slabs::hole(n)).cloned())
            .collect();
        let underside = slabs::solids(outline, &holes, &slab.values, unit)
            .map_err(geometry)?
            .into_iter()
            .filter_map(|body| Shape::Body(body).bounds())
            .map(|bounds| bounds.0[2])
            .reduce(f64::min)
            .ok_or_else(|| Message::new("error.slab.pick"))?;
        let rings = footprint(stair, unit, underside, cx.number(CLEARANCE)).map_err(geometry)?;
        let openings = within(outline, &rings);
        if openings.is_empty() {
            return Err(Message::new("error.stair.no_clearance"));
        }
        // The slab keeps its stair and the head room; its hole is worked out from the stair as it
        // stands, so the hole follows the stair when it moves or changes.
        let mut cut = slab.clone();
        cut.values.insert(STAIR_CUT.to_owned(), stair_id.into());
        cut.values
            .insert(STAIR_CLEARANCE.to_owned(), cx.number(CLEARANCE).into());
        Ok(Made {
            replace: vec![(slab_id, Shape::Opo(cut))],
            message: Some(Message::new("done.slabsubtractstairclearance")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
#[path = "slab_subtract_stair_clearance_tests.rs"]
mod tests;
