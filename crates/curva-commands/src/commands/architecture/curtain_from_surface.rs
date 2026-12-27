//! `CurtainWallFromSurface` (VisualARQ's "Curtain wall from surfaces"): pick flat surfaces, and each
//! straight edge of them becomes a curtain wall along that edge, with the curtain settings. A curved
//! edge is left out, and the command line says how many. Each wall stands where its edge lies.

use super::curtain_wall::settings;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_architecture::curtain_walls::CURTAIN_TYPE;
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Curve;

/// The recipe.
#[derive(Default)]
pub struct CurtainWallFromSurface;

impl Recipe for CurtainWallFromSurface {
    const NAME: &'static str = "CurtainWallFromSurface";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.curtainsurface.surfaces")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = objects(cx, 0);
        if picked.is_empty() || cx.previewing {
            return Ok(Made::default());
        }
        // Lengths are real in any unit: a side under a millimetre is no wall.
        let unit = cx.doc.state().unit.millimetres();
        let values = settings(cx, unit);
        let level = cx.doc.state().levels.current().map(|level| OnLevel {
            id: level.id,
            reaches_above: cx.toggle(super::wall::TO_ABOVE),
        });
        let mut add = Vec::new();
        let mut curved = 0;
        for &id in picked {
            let Some(body) = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.body())
            else {
                continue;
            };
            let edges = body
                .edge_curves()
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            for edge in edges {
                let Curve::Line { start, end } = edge else {
                    curved += 1;
                    continue;
                };
                if (end[0] - start[0]).hypot(end[1] - start[1]) * unit < 1.0 {
                    continue;
                }
                let mut wall = OpoObject::new(CURTAIN_TYPE).with_input(PATH, vec![start, end]);
                wall.values.clone_from(&values);
                wall.level = level;
                add.push(Shape::Opo(wall));
            }
        }
        if add.is_empty() {
            return Err(Message::new("error.curtainsurface.none"));
        }
        let message = (curved > 0).then(|| Message::with("done.curtainsurface.skipped", vec![curved.to_string()]));
        Ok(Made {
            add,
            message,
            ..Made::default()
        })
    }
}
