//! `SelBadObjects`: selects the objects whose geometry does not check. A curve is bad when its own
//! check fails; a solid or surface is bad when its area or volume cannot be worked out. The kernel
//! has no full validity test for bodies, so this is the nearest check it gives.

use super::support::add_to_selection;
use crate::{Answer, Command, Step};
use curva_document::{Document, Shape};

/// The running command.
#[derive(Default)]
pub struct SelBadObjects;

/// Whether an object's geometry fails the checks described above.
fn is_bad(shape: &Shape) -> bool {
    match shape {
        Shape::Curve(curve) => curve.check().is_err(),
        Shape::Body(body) if body.is_solid() => body.volume().is_err(),
        Shape::Body(body) => body.area().is_err(),
        _ => false,
    }
}

impl Command for SelBadObjects {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let open = doc.selectable();
        let found: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|object| open.contains(&object.id) && is_bad(&object.shape))
            .map(|object| object.id)
            .collect();
        add_to_selection(doc, found)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn good_objects_are_not_selected() {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [3.0, 0.0, 0.0]).unwrap());
        doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        run(&mut doc, &["selbadobjects"]);
        assert!(doc.selection().is_empty());
    }
}
