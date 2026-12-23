//! `Flip` (spec `docs/specs/opo-walls-and-doors.md`, after VisualARQ's): pick walls, and each swaps
//! its layers over, so a wall that faces the wrong way has its inside where its outside is. The
//! wall stays where it is; its doors and windows keep their places. The first layer is the inside
//! one, as the Properties panel shows it.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef};
use curva_architecture::walls::WALL_TYPE;

/// The walls among the selection.
fn walls(cx: &Context<'_>) -> Result<Vec<u64>, Message> {
    let walls: Vec<u64> = objects(cx, 0)
        .iter()
        .copied()
        .filter(|&id| {
            cx.doc
                .opo_object(id)
                .is_some_and(|object| object.opo_type == WALL_TYPE)
        })
        .collect();
    if walls.is_empty() {
        return Err(Message::new("error.wallflip.no_wall"));
    }
    Ok(walls)
}

/// Swaps the layers of the walls chosen.
#[derive(Default)]
pub struct Flip;

impl Recipe for Flip {
    const NAME: &'static str = "wallflip";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallflip.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let edits = walls(cx)?.into_iter().map(Edit::WallFlip).collect();
        Ok(Made {
            edits,
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::settings::parameters;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    /// The layers a wall stores, or its type's when it stores none.
    fn layers(doc: &Document, wall: u64) -> Vec<String> {
        let object: &OpoObject = doc.opo_object(wall).expect("a wall");
        let stored = object.values.get("layers").cloned().unwrap_or_else(|| {
            parameters(WALL_TYPE)
                .into_iter()
                .find(|p| p.name == "layers")
                .map(|p| p.default)
                .expect("the type's layers")
        });
        stored
            .as_array()
            .expect("layers")
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn flip_reverses_the_layers_and_flipping_twice_gives_them_back() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE))
            .expect("the wall");
        let before = layers(&doc, wall);
        assert!(before.len() > 1, "the type's layers are more than one");
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallflip");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        let flipped: Vec<_> = before.iter().rev().cloned().collect();
        assert_eq!(layers(&doc, wall), flipped);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "wallflip");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        assert_eq!(layers(&doc, wall), before);
    }
}
