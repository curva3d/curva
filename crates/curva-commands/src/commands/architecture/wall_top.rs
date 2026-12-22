//! `WallExtend` and `WallUnextend` (VisualARQ's `vaWallExtend`, spec `docs/specs/opo-walls-and-doors.md`
//! §3): pick a wall, then the object above it, and the wall goes up to that object's underside and
//! follows it when it changes; unextend takes the wall back to its own top.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::curtain_walls::{CURTAIN_TYPE, HEIGHT_BEFORE};
use curva_architecture::follow::{can_follow, flat_height, line_between};
use curva_architecture::walls::WALL_TYPE;
use curva_document::opo::TOP_LINE;

/// The recipe that makes a wall follow the object above it.
#[derive(Default)]
pub struct WallExtend;

impl Recipe for WallExtend {
    const NAME: &'static str = "wallextend";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.wallextend.wall").one(),
            StepDef::objects("prompt.wallextend.object").one(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&wall) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let curtain = is_curtain(cx, wall);
        if !curtain && !is_wall(cx, wall) {
            return Err(Message::new("error.wallextend.not_wall"));
        }
        let Some(&object) = objects(cx, 1).first() else {
            return Ok(Made::default());
        };
        // A wall cannot follow an object that takes its shape from the wall, or an opening in it.
        if !can_follow(cx.doc, wall, object) {
            return Err(Message::new("error.wallextend.loop"));
        }
        let unit = cx.doc.state().unit.millimetres();
        if curtain {
            // A curtain wall takes one flat height: the object must cover the whole of it, flat.
            let height = flat_height(cx.doc, wall, object, unit)
                .ok_or_else(|| Message::new("error.wallextend.not_flat"))?;
            return Ok(Made {
                edits: vec![Edit::CurtainTop(wall, Some(object), Some(height))],
                ..Made::default()
            });
        }
        let line = line_between(cx.doc, wall, object, unit)
            .ok_or_else(|| Message::new("error.wallextend.nothing"))?;
        Ok(Made {
            edits: vec![Edit::WallTop(wall, Some(object), Some(line))],
            ..Made::default()
        })
    }
}

/// The recipe that stops a wall following the object above it.
#[derive(Default)]
pub struct WallUnextend;

impl Recipe for WallUnextend {
    const NAME: &'static str = "wallunextend";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallunextend.wall").one()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(&wall) = objects(cx, 0).first() else {
            return Ok(Made::default());
        };
        let curtain = is_curtain(cx, wall);
        if !curtain && !is_wall(cx, wall) {
            return Err(Message::new("error.wallunextend.not_wall"));
        }
        let extended = cx.doc.opo_object(wall).is_some_and(|o| {
            o.follows.is_some()
                || o.inputs.contains_key(TOP_LINE)
                || o.values.contains_key(HEIGHT_BEFORE)
        });
        if !extended {
            return Err(Message::new("error.wallunextend.not_extended"));
        }
        // The wall's own top is in its values and level, which were never changed: it comes back.
        let edit = if curtain {
            Edit::CurtainTop(wall, None, None)
        } else {
            Edit::WallTop(wall, None, None)
        };
        Ok(Made {
            edits: vec![edit],
            ..Made::default()
        })
    }
}

fn is_wall(cx: &Context<'_>, id: u64) -> bool {
    cx.doc
        .opo_object(id)
        .is_some_and(|object| object.opo_type == WALL_TYPE)
}

fn is_curtain(cx: &Context<'_>, id: u64) -> bool {
    cx.doc
        .opo_object(id)
        .is_some_and(|object| object.opo_type == CURTAIN_TYPE)
}

#[cfg(test)]
mod tests {
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{BOUNDARY, OpoObject, PATH, TOP_LINE};

    /// A wall along x from 0 to 5 m, and a slab above it, built.
    fn wall_and_slab(doc: &mut Document) -> (u64, u64) {
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        let slab = doc.add_opo(OpoObject::new(SLAB_TYPE).with_input(
            BOUNDARY,
            vec![
                [0.0, -500.0, 3000.0],
                [5000.0, -500.0, 3000.0],
                [5000.0, 500.0, 3000.0],
                [0.0, 500.0, 3000.0],
            ],
        ));
        doc.refresh_history();
        (wall, slab)
    }

    fn extend(doc: &mut Document, wall: u64, object: u64) {
        let mut processor = crate::Processor::default();
        processor.submit(doc, "wallextend");
        doc.select(&[wall]);
        processor.submit(doc, "");
        doc.select(&[object]);
        processor.submit(doc, "");
    }

    #[test]
    fn extend_makes_the_wall_follow_the_object_above_it() {
        let mut doc = Document::default();
        let (wall, slab) = wall_and_slab(&mut doc);
        extend(&mut doc, wall, slab);
        let object = doc.opo_object(wall).expect("the wall");
        assert_eq!(object.follows, Some(slab));
        assert!(object.inputs.contains_key(TOP_LINE), "a top line is kept");
    }

    #[test]
    fn a_wall_does_not_follow_an_object_that_follows_it() {
        let mut doc = Document::default();
        let (wall, slab) = wall_and_slab(&mut doc);
        doc.edit_opo(slab, |o| o.follows = Some(wall));
        extend(&mut doc, wall, slab);
        assert_eq!(doc.opo_object(wall).expect("the wall").follows, None);
    }

    #[test]
    fn unextend_takes_the_top_line_away() {
        let mut doc = Document::default();
        let (wall, slab) = wall_and_slab(&mut doc);
        extend(&mut doc, wall, slab);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallunextend");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        let object = doc.opo_object(wall).expect("the wall");
        assert_eq!(object.follows, None);
        assert!(!object.inputs.contains_key(TOP_LINE));
    }

    #[test]
    fn undo_takes_the_extension_back() {
        let mut doc = Document::default();
        let (wall, slab) = wall_and_slab(&mut doc);
        extend(&mut doc, wall, slab);
        doc.undo();
        assert_eq!(doc.opo_object(wall).expect("the wall").follows, None);
    }
}
