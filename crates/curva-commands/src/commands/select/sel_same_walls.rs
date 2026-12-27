//! The `SelectSameWalls` command.

use super::support::adding;
use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::OpoObject;

/// What makes two walls alike: each of their layers' material and thickness in micrometres, in
/// order. A wall with no layers of its own has none. None when the object is not a wall.
fn wall_layers(doc: &Document, id: u64) -> Option<Vec<(String, i64)>> {
    let wall = doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE)?;
    Some(layers_of(wall))
}

/// The layers of a wall, as its material and thickness in micrometres, in order.
fn layers_of(wall: &OpoObject) -> Vec<(String, i64)> {
    wall.values
        .get("layers")
        .and_then(|layers| layers.as_array())
        .into_iter()
        .flatten()
        .map(|layer| {
            let material = layer
                .get("material")
                .and_then(|m| m.as_str())
                .unwrap_or_default()
                .to_owned();
            let micrometres = layer
                .get("thickness")
                .and_then(|t| t.as_f64())
                .map_or(0, |metres| (metres * 1e6).round() as i64);
            (material, micrometres)
        })
        .collect()
}

/// `SelectSameWalls`: selects every wall with the same layers as the one picked, by material,
/// thickness and order. Until walls have styles, that is what makes them the same type.
#[derive(Default)]
pub struct SelectSameWalls;

impl Recipe for SelectSameWalls {
    const NAME: &'static str = "SelectSameWalls";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.selectsamewalls.wall").one()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let layers = objects(cx, 0)
            .first()
            .and_then(|id| wall_layers(cx.doc, *id));
        let found: Vec<u64> = match layers {
            Some(layers) => cx
                .doc
                .selectable()
                .into_iter()
                .filter(|id| wall_layers(cx.doc, *id).as_ref() == Some(&layers))
                .collect(),
            None => Vec::new(),
        };
        Ok(adding(cx.doc, found))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;

    use curva_architecture::wall_types::wall_type_values;
    use curva_document::Document;

    #[test]
    fn walls_with_the_same_layers_are_selected_and_others_are_not() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "2000,0", ""]);
        run(&mut doc, &["wall", "0,1000", "2000,1000", ""]);
        run(&mut doc, &["wall", "0,2000", "2000,2000", ""]);
        let walls: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let (first, second, third) = (walls[0], walls[1], walls[2]);
        let concrete = wall_type_values("Concrete 200").expect("a type");
        doc.edit_opo(third, |wall| wall.values.extend(concrete));
        doc.select(&[first]);
        run(&mut doc, &["selectsamewalls"]);
        let mut picked = doc.selection();
        picked.sort_unstable();
        assert_eq!(picked, vec![first, second]);
        doc.select(&[third]);
        run(&mut doc, &["selectsamewalls"]);
        assert_eq!(doc.selection(), vec![third]);
    }
}
