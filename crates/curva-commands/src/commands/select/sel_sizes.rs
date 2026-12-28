//! `SelShortCrv` and `SelSmall`: add the curves no longer than a length, or the objects whose
//! box's diagonal is no longer than one, to the selection, as Rhino 8 does (#851, measured 5
//! December 2026). Both start at 0.001 in the model's unit and remember the last one typed; Enter
//! takes it. `SelSmall`'s `OmitPoints=Yes` leaves points out (a dot, with no size, is still taken).

use super::support::{adding, clipping_frames, selectable_where};
use crate::Message;
use crate::commands::arguments::number;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::{Document, Object};
use curva_kernel::{Curve, Point};

const OMIT_POINTS: &str = "OmitPoints";

/// Where Rhino starts both lengths.
const STARTING: f64 = 0.001;

/// `SelShortCrv`.
#[derive(Default)]
pub struct SelShortCrv;

impl Recipe for SelShortCrv {
    const NAME: &'static str = "SelShortCrv";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::number("prompt.selshortcrv.length")
                .remembered_length("MaximumLength", STARTING),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(most) = number(cx, 0) else {
            return Ok(Made::default());
        };
        let frames = clipping_frames(cx.doc);
        let found = selectable_where(cx.doc, |object| {
            !frames.contains(&object.id)
                && object.curve().is_some_and(|curve| {
                    !matches!(curve, Curve::Point { .. })
                        && curve.length().is_ok_and(|length| length <= most)
                })
        });
        Ok(adding(cx.doc, found))
    }
}

/// `SelSmall`.
#[derive(Default)]
pub struct SelSmall;

/// The lowest and highest corners around an object; a block instance's are its shapes', placed.
fn bounds(doc: &Document, object: &Object) -> Option<(Point, Point)> {
    match object.shape.as_instance() {
        Some(instance) => doc
            .instance_shapes(&instance)
            .iter()
            .filter_map(|(shape, _)| shape.bounds())
            .reduce(|(lo, hi), (a, b)| {
                (
                    std::array::from_fn(|k| lo[k].min(a[k])),
                    std::array::from_fn(|k| hi[k].max(b[k])),
                )
            }),
        None => object.shape.bounds(),
    }
}

impl Recipe for SelSmall {
    const NAME: &'static str = "SelSmall";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(OMIT_POINTS, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::number("prompt.selsmall.size").remembered_length("MaximumSize", STARTING)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(most) = number(cx, 0) else {
            return Ok(Made::default());
        };
        let omit_points = cx.toggle(OMIT_POINTS);
        let found = selectable_where(cx.doc, |object| {
            if omit_points && matches!(object.curve(), Some(Curve::Point { .. })) {
                return false;
            }
            bounds(cx.doc, object).is_some_and(|(lo, hi)| curva_kernel::gap(lo, hi) <= most)
        });
        Ok(adding(cx.doc, found))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    /// Rhino's small objects of 5 December 2026: curves 0.0005, 0.001 and 0.05 long, boxes
    /// 0.0004 and 0.05 on a side, a point and a dot.
    fn scene(doc: &mut Document) -> [u64; 7] {
        let line = |doc: &mut Document, x: f64, length: f64| {
            doc.add(Curve::line([x, 30.0, 0.0], [x + length, 30.0, 0.0]).unwrap())
        };
        let micro = line(doc, 0.0, 0.0005);
        let exact = line(doc, 1.0, 0.001);
        let tiny = line(doc, 2.0, 0.05);
        let small_box = doc.add_body(Body::cuboid([3.0, 30.0, 0.0], [0.0004; 3]).unwrap());
        let big_box = doc.add_body(Body::cuboid([4.0, 30.0, 0.0], [0.05; 3]).unwrap());
        let point = doc.add(Curve::Point {
            at: [5.0, 30.0, 0.0],
        });
        run(doc, &["Dot", "D", "6,30"]);
        let dot = doc.state().objects.last().unwrap().id;
        doc.select(&[]);
        [micro, exact, tiny, small_box, big_box, point, dot]
    }

    #[test]
    fn short_curves_are_those_no_longer_than_the_length_as_in_rhino() {
        let mut doc = Document::default();
        let [micro, exact, tiny, ..] = scene(&mut doc);
        run(&mut doc, &["SelShortCrv", ""]);
        assert_eq!(doc.selection(), [micro, exact]);
        doc.select(&[]);
        run(&mut doc, &["SelShortCrv", "0.1"]);
        assert_eq!(doc.selection(), [micro, exact, tiny]);
        // The length typed is remembered for Enter.
        doc.select(&[]);
        run(&mut doc, &["SelShortCrv", ""]);
        assert_eq!(doc.selection(), [micro, exact, tiny]);
    }

    #[test]
    fn small_objects_leave_points_out_unless_asked_as_in_rhino() {
        let mut doc = Document::default();
        let [micro, exact, _, small_box, _, point, dot] = scene(&mut doc);
        run(&mut doc, &["SelSmall", ""]);
        assert_eq!(doc.selection(), [micro, exact, small_box, dot]);
        doc.select(&[]);
        run(&mut doc, &["SelSmall", "OmitPoints", ""]);
        assert_eq!(doc.selection(), [micro, exact, small_box, point, dot]);
    }
}
