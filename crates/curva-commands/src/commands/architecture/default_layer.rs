//! `SetDefaultLayer`: the layer that new walls, slabs, doors or windows go on when no layer is typed
//! for them. An empty layer name clears the kind's default, so new ones go on the current layer.

use crate::Message;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef, Value};
use curva_architecture::{doors, slabs, walls, windows};

/// `SetDefaultLayer`.
#[derive(Default)]
pub struct SetDefaultLayer;

/// The OPO type of a kind that has a default layer, or `None` for any other word.
fn type_of(kind: &str) -> Option<&'static str> {
    match kind.trim().to_lowercase().as_str() {
        "wall" | "walls" => Some(walls::WALL_TYPE),
        "slab" | "slabs" => Some(slabs::SLAB_TYPE),
        "door" | "doors" => Some(doors::DOOR_TYPE),
        "window" | "windows" => Some(windows::WINDOW_TYPE),
        _ => None,
    }
}

impl Recipe for SetDefaultLayer {
    const NAME: &'static str = "SetDefaultLayer";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::text("prompt.defaultlayer.kind"),
            StepDef::text("prompt.defaultlayer.layer").optional(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let kind = cx
            .values
            .first()
            .and_then(Value::text)
            .map_or("", str::trim);
        let Some(opo_type) = type_of(kind) else {
            return Err(Message::new("error.defaultlayer.kind"));
        };
        let name = cx.values.get(1).and_then(Value::text).map_or("", str::trim);
        if name.is_empty() {
            return Ok(Made {
                message: Some(Message::with(
                    "done.defaultlayer.cleared",
                    vec![kind.to_owned()],
                )),
                edits: vec![Edit::DefaultLayer(opo_type.to_owned(), None)],
                ..Made::default()
            });
        }
        let Some(layer) = cx.doc.state().layer_named(name) else {
            return Err(Message::new("error.defaultlayer.no_layer"));
        };
        Ok(Made {
            message: Some(Message::with(
                "done.defaultlayer.set",
                vec![kind.to_owned(), name.to_owned()],
            )),
            edits: vec![Edit::DefaultLayer(opo_type.to_owned(), Some(layer))],
            ..Made::default()
        })
    }
}
