//! `RoofExplode` (VisualARQ `vaRoofExplode`): pick roofs and each becomes its plain solids, as its
//! built copy has them, placed where the roof stood. The roof goes and its solids take its layer,
//! so they keep its material as that layer gives it. It is one undo step. Things picked that are
//! not roofs, or roofs not yet built, are left alone.

use crate::Message;
use crate::commands::arguments::{objects, refuse_locked};
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_architecture::roofs::ROOF_TYPE;
use curva_document::blocks;

/// The recipe.
#[derive(Default)]
pub struct RoofExplode;

impl Recipe for RoofExplode {
    const NAME: &'static str = "roofexplode";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.roofexplode.roofs")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        refuse_locked(cx, objects(cx, 0))?;
        if cx.previewing {
            return Ok(Made::default());
        }
        let mut made = Made::default();
        for &id in objects(cx, 0) {
            let Some(roof) = cx.doc.opo_object(id) else {
                continue;
            };
            if roof.opo_type != ROOF_TYPE {
                continue;
            }
            let Some(built) = roof.built else {
                continue;
            };
            let Some(definition) = cx.doc.definitions().iter().find(|d| d.id == built) else {
                continue;
            };
            made.remove.push(id);
            for part in &definition.objects {
                if let Some(shape) = blocks::shape_placed(&part.shape, &roof.placement) {
                    made.derived.push(Derived {
                        shape,
                        from: id,
                        history: None,
                    });
                }
            }
        }
        if made.remove.is_empty() {
            return Err(Message::new("error.roofexplode.noroof"));
        }
        made.message = Some(Message::with(
            "done.roofexplode",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::roofs::ROOF_TYPE;
    use curva_document::{Document, Shape};

    fn a_roof(doc: &mut Document) -> u64 {
        run(
            doc,
            &[
                "roof",
                "type",
                "gable",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
            ],
        );
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == ROOF_TYPE))
            .expect("the roof was made")
    }

    fn roofs(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|r| r.opo_type == ROOF_TYPE)
            })
            .count()
    }

    fn solids(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Body(_)))
            .count()
    }

    #[test]
    fn a_roof_becomes_plain_solids_and_is_no_longer_a_roof() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        doc.select(&[id]);
        run(&mut doc, &["roofexplode"]);
        assert_eq!(roofs(&doc), 0);
        assert!(solids(&doc) >= 1);
    }

    #[test]
    fn exploding_is_one_undo_step_that_brings_the_roof_back() {
        let mut doc = Document::default();
        let id = a_roof(&mut doc);
        doc.select(&[id]);
        run(&mut doc, &["roofexplode", "undo"]);
        assert_eq!(roofs(&doc), 1);
        assert_eq!(solids(&doc), 0);
    }
}
