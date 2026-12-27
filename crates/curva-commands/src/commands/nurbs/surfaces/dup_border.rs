//! The `DupBorder` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::bodies_of;
use crate::recipe::{Context, Derived, Made, Recipe, StepDef};
use curva_document::Shape;

/// `DupBorder`: copies the open border of surfaces and polysurfaces as curves, joined where they
/// meet.
#[derive(Default)]
pub struct DupBorder;

impl Recipe for DupBorder {
    const NAME: &'static str = "dupborder";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.dupborder.objects").bodies()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut made = Made {
            output_layer: Some(cx.doc.current_layer()),
            ..Made::default()
        };
        let mut closed = 0;
        for (id, body) in bodies_of(cx.doc, objects(cx, 0)) {
            let edges = body.naked_edges().map_err(|e| failed(&e))?;
            // A closed solid has no border: it is counted, and nothing is added for it.
            if edges.is_empty() {
                closed += 1;
                continue;
            }
            let curves = edges
                .into_iter()
                .map(|edge| body.edge_curve(edge))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| failed(&e))?;
            let joined = curva_kernel::join_all(&curves).map_err(|e| failed(&e))?;
            for curve in joined {
                made.derived.push(Derived {
                    shape: Shape::Curve(curve),
                    from: id,
                    history: None,
                });
            }
        }
        if made.derived.is_empty() {
            let key = if closed > 0 {
                "error.dupborder_closed"
            } else {
                "error.nothing_made"
            };
            return Err(Message::new(key));
        }
        made.message = Some(Message::with(
            "done.dupborder",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn only_curve(doc: &Document) -> Curve {
        doc.state().objects.last().unwrap().curve().unwrap().clone()
    }

    #[test]
    fn dup_border_copies_a_surface_outline() {
        let mut doc = Document::default();
        run(&mut doc, &["plane", "0,0", "4,3"]);
        doc.select(&[doc.state().objects[0].id]);
        run(&mut doc, &["dupborder"]);
        let border = only_curve(&doc);
        assert!(border.is_closed().unwrap());
        assert!((border.length().unwrap() - 14.0).abs() < 1e-6);
    }

    /// The copied outline goes on the current layer, not the surface's, and the message counts it.
    #[test]
    fn dup_border_puts_the_copy_on_the_current_layer() {
        let mut doc = Document::default();
        run(&mut doc, &["plane", "0,0", "4,3"]);
        doc.select(&[doc.state().objects[0].id]);
        let here = doc.add_layer("Outlines".to_owned());
        doc.set_current_layer(here);
        let processor = run(&mut doc, &["dupborder"]);
        assert_eq!(doc.state().objects.last().unwrap().layer, here);
        assert!(processor.log().last().unwrap().contains("Copied 1 curves"));
    }

    #[test]
    fn a_closed_solid_has_no_border_and_nothing_is_added() {
        let mut doc = Document::default();
        let cube = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap());
        doc.select(&[cube]);
        let processor = run(&mut doc, &["dupborder"]);
        assert_eq!(doc.state().objects.len(), 1, "a curve was added");
        assert!(
            processor
                .log()
                .iter()
                .any(|l| l.contains("A closed solid has no border")),
            "{:?}",
            processor.log()
        );
    }
}
