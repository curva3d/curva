//! The `NetworkSrf` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_document::network_families;
use curva_kernel::{Body, Curve};

/// `NetworkSrf`: a surface through a network of curves running two ways.
#[derive(Default)]
pub struct NetworkSrf;

impl Recipe for NetworkSrf {
    const NAME: &'static str = "networksrf";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.networksrf.curves")
                .curves()
                .at_least(4),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let members = curves_of(cx.doc, objects(cx, 0));
        if members.len() < 4 {
            return Ok(Made::default());
        }
        let ids: Vec<u64> = members.iter().map(|(id, _)| *id).collect();
        let curves: Vec<Curve> = members.into_iter().map(|(_, c)| c).collect();
        let (us, vs) =
            network_families(&curves).ok_or_else(|| Message::new("error.network_families"))?;
        let (body, off) = Body::from_network(&us, &vs).map_err(|e| failed(&e))?;
        // The network goes on the current layer, as before; the record names the curves in the
        // order they were given, so a remake splits them the same way.
        Ok(Made {
            derived: vec![Derived {
                shape: Shape::Body(body),
                from: ids[0],
                history: Some(curva_document::Recipe::network(&ids)),
            }],
            output_layer: Some(cx.doc.current_layer()),
            message: Some(Message::with("done.networksrf", vec![format!("{off:.4}")])),
            ..Made::default()
        })
    }
}
