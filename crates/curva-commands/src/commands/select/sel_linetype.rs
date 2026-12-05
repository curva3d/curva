//! `SelLinetype`: adds the objects drawn with the linetype of those picked, or of the linetype
//! named with `Linetype`, to the selection, as Rhino 8 does (#851, measured 5 December 2026). An
//! object following its layer is drawn with the layer's linetype and compared by it. Rhino takes
//! curves, surfaces, polysurfaces, dimensions and leaders; not points, meshes, text, hatches,
//! dots, clipping planes or block instances. A typed name is found whatever its case, and `*` is
//! not a wildcard here.

use super::support::{adding, clipping_frames, selectable_where};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::annotation::Annotation;
use curva_document::{Linetype, Object, Shape, State};
use curva_kernel::Curve;
use std::collections::HashSet;

/// The option that names a linetype instead of picking an object drawn with it.
const LINETYPE: &str = "Linetype";

/// The linetype `object` is drawn with: its own, or its layer's.
fn drawn(state: &State, object: &Object) -> Linetype {
    object.linetype.resolved(state.layer(object.layer))
}

/// Whether SelLinetype takes `object`, as Rhino's took curves (not points, nor clipping planes'
/// rectangles, told apart by `frames`), surfaces, polysurfaces, dimensions and leaders.
fn lined(object: &Object, frames: &HashSet<u64>) -> bool {
    match &object.shape {
        Shape::Curve(curve) => {
            !matches!(curve, Curve::Point { .. }) && !frames.contains(&object.id)
        }
        Shape::Body(_) => true,
        Shape::Annotation(annotation) => matches!(
            annotation,
            Annotation::Dimension(_)
                | Annotation::Radial(_)
                | Annotation::Angle(_)
                | Annotation::Ordinate(_)
                | Annotation::ArcLength(_)
                | Annotation::Leader(_)
        ),
        _ => false,
    }
}

/// `SelLinetype`.
#[derive(Default)]
pub struct SelLinetype;

impl Recipe for SelLinetype {
    const NAME: &'static str = "SelLinetype";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::mode(LINETYPE)];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(LINETYPE) {
            vec![StepDef::text("prompt.sellinetype.name").optional()]
        } else {
            vec![StepDef::objects("prompt.sellinetype.objects")]
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let state = cx.doc.state();
        let wanted: Vec<Linetype> = match cx.values.first() {
            Some(Value::Text(name)) => state.linetype_named(name.trim()).into_iter().collect(),
            Some(Value::Objects(ids)) => state
                .objects
                .iter()
                .filter(|o| ids.contains(&o.id))
                .map(|o| drawn(state, o))
                .collect(),
            _ => Vec::new(),
        };
        let frames = clipping_frames(cx.doc);
        let found = selectable_where(cx.doc, |o| {
            lined(o, &frames) && wanted.contains(&drawn(state, o))
        });
        Ok(adding(cx.doc, found))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Linetype, Shape};
    use curva_kernel::{Body, Curve};

    fn line(doc: &mut Document, y: f64) -> u64 {
        doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap())
    }

    /// Rhino 8's case (5 December 2026): S1 follows a continuous layer, S2 is continuous of its
    /// own, S3 dashed of its own, S4 follows a dashed layer, S5 is dashed of its own on it.
    fn scene(doc: &mut Document) -> [u64; 5] {
        let dashed_layer = doc.add_layer("Dashed".to_owned());
        doc.set_layer_linetype(dashed_layer, Linetype::Dashed);
        let ids = [80.0, 81.0, 82.0, 83.0, 84.0].map(|y| line(doc, y));
        doc.set_linetype(&[ids[1]], Linetype::Continuous);
        doc.set_linetype(&[ids[2], ids[4]], Linetype::Dashed);
        doc.move_to_layer(&[ids[3], ids[4]], dashed_layer);
        ids
    }

    fn sorted(mut ids: Vec<u64>) -> Vec<u64> {
        ids.sort_unstable();
        ids
    }

    #[test]
    fn objects_are_compared_by_the_linetype_they_are_drawn_with() {
        let mut doc = Document::default();
        let [s1, s2, s3, s4, s5] = scene(&mut doc);
        doc.select(&[s3]);
        run(&mut doc, &["SelLinetype"]);
        assert_eq!(sorted(doc.selection()), sorted(vec![s3, s4, s5]));
        doc.select(&[s4]);
        run(&mut doc, &["SelLinetype"]);
        assert_eq!(sorted(doc.selection()), sorted(vec![s3, s4, s5]));
        doc.select(&[s1]);
        run(&mut doc, &["SelLinetype"]);
        assert_eq!(sorted(doc.selection()), sorted(vec![s1, s2]));
    }

    #[test]
    fn a_linetype_can_be_named_whatever_its_case() {
        let mut doc = Document::default();
        let [_, _, s3, s4, s5] = scene(&mut doc);
        // Nothing is selected: a selection made beforehand would be the objects to match.
        doc.select(&[]);
        run(&mut doc, &["SelLinetype", "Linetype", "dashed"]);
        assert_eq!(sorted(doc.selection()), sorted(vec![s3, s4, s5]));
        doc.select(&[]);
        run(&mut doc, &["SelLinetype", "Linetype", "Dash*"]);
        assert!(doc.selection().is_empty(), "{:?}", doc.selection());
    }

    #[test]
    fn surfaces_are_taken_but_points_are_not() {
        let mut doc = Document::default();
        let target = line(&mut doc, 0.0);
        let point = doc.add(Curve::Point {
            at: [5.0, 5.0, 0.0],
        });
        let cube = doc.add_shape(Shape::Body(
            Body::cuboid([0.0, 10.0, 0.0], [1.0, 1.0, 1.0]).unwrap(),
        ));
        doc.select(&[target]);
        run(&mut doc, &["SelLinetype"]);
        let picked = doc.selection();
        assert!(picked.contains(&cube), "{picked:?}");
        assert!(!picked.contains(&point), "{picked:?}");
    }
}
