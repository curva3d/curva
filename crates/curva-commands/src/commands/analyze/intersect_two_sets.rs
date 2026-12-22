//! The `IntersectTwoSets` command, as Rhino 8's help describes it (#846): the intersections of
//! one set of objects with another, with the intersections among objects within each set left out.
//! Curves cross curves and bodies meet bodies, as `Intersect` does. Not here yet: the
//! `OutputLayer` option and `IP` and `SubCrv`. The prompt wording is to confirm on screen.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::support::*;
use crate::commands::{bodies_of, curves_of};
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Curve;
use std::collections::HashSet;

/// `IntersectTwoSets`.
#[derive(Default)]
pub struct IntersectTwoSets;

impl Recipe for IntersectTwoSets {
    const NAME: &'static str = "intersecttwosets";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.intersecttwosets.first").at_least(1)];
        if !cx.values.is_empty() {
            steps.push(StepDef::objects("prompt.intersecttwosets.second").at_least(1));
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let first = objects(cx, 0);
        let second = objects(cx, 1);
        let mut made = Made::default();
        // Each pair of objects once, and never an object with itself.
        let mut seen: HashSet<(u64, u64)> = HashSet::new();
        let mut fresh = |a: u64, b: u64| a != b && seen.insert((a.min(b), a.max(b)));
        let (bodies_a, bodies_b) = (bodies_of(cx.doc, first), bodies_of(cx.doc, second));
        for (ida, a) in &bodies_a {
            for (idb, b) in &bodies_b {
                if fresh(*ida, *idb) {
                    made.derived.extend(added_curves(
                        a.intersections(b).map_err(|e| failed(&e))?,
                        *ida,
                    ));
                }
            }
        }
        let (curves_a, curves_b) = (curves_of(cx.doc, first), curves_of(cx.doc, second));
        for (ida, a) in &curves_a {
            for (idb, b) in &curves_b {
                if fresh(*ida, *idb) {
                    let found = curva_kernel::crossings(a, b).map_err(|e| failed(&e))?;
                    for at in found {
                        made.add.push(Shape::Curve(Curve::Point { at }));
                    }
                }
            }
        }
        made.message = Some(Message::with(
            "done.intersect",
            vec![(made.derived.len() + made.add.len()).to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use curva_document::Document;
    use curva_kernel::Curve;

    /// Two lines of one set cross: that crossing is not an intersection of the two sets.
    #[test]
    fn a_crossing_within_one_set_is_left_out() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0, 0.0, 0.0], [4.0, 4.0, 0.0]).unwrap());
        let c = doc.add(Curve::line([0.0, 4.0, 0.0], [4.0, 0.0, 0.0]).unwrap());
        let d = doc.add(Curve::line([10.0, 0.0, 0.0], [11.0, 0.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        doc.select(&[a, c]);
        processor.submit(&mut doc, "intersecttwosets");
        doc.select(&[d]);
        processor.submit(&mut doc, "");
        assert_eq!(doc.state().objects.len(), 3, "nothing new between the sets");
    }

    /// A line of the first set crossing a line of the second set makes one point, at (2, 2, 0).
    #[test]
    fn a_crossing_between_the_two_sets_is_a_point() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0, 0.0, 0.0], [4.0, 4.0, 0.0]).unwrap());
        let c = doc.add(Curve::line([0.0, 4.0, 0.0], [4.0, 0.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        doc.select(&[a]);
        processor.submit(&mut doc, "intersecttwosets");
        doc.select(&[c]);
        processor.submit(&mut doc, "");
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3, "one point added");
        match objects[2].curve() {
            Some(Curve::Point { at }) => {
                assert!(
                    (at[0] - 2.0).abs() < 1e-9 && (at[1] - 2.0).abs() < 1e-9,
                    "{at:?}"
                );
            }
            other => panic!("expected a point, got {other:?}"),
        }
    }

    /// Two lines from different sets that do not touch make nothing, as Rhino 8 finds no crossing.
    #[test]
    fn sets_that_do_not_touch_make_nothing() {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]).unwrap());
        let c = doc.add(Curve::line([0.0, 5.0, 0.0], [10.0, 5.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        doc.select(&[a]);
        processor.submit(&mut doc, "intersecttwosets");
        doc.select(&[c]);
        processor.submit(&mut doc, "");
        assert_eq!(
            doc.state().objects.len(),
            2,
            "nothing new between sets that do not touch"
        );
    }

    /// The point goes on the current layer, as Rhino 8 puts it on Default, not on the sets' layers.
    #[test]
    fn the_point_goes_on_the_current_layer_not_on_the_sets_layers() {
        let mut doc = Document::default();
        let first = doc.add_layer("First set".to_owned());
        let second = doc.add_layer("Second set".to_owned());
        let a = doc.add_on(
            Curve::line([0.0, 0.0, 0.0], [4.0, 4.0, 0.0]).unwrap(),
            Some(first),
        );
        let c = doc.add_on(
            Curve::line([0.0, 4.0, 0.0], [4.0, 0.0, 0.0]).unwrap(),
            Some(second),
        );
        let current = doc.current_layer();
        let mut processor = crate::Processor::default();
        doc.select(&[a]);
        processor.submit(&mut doc, "intersecttwosets");
        doc.select(&[c]);
        processor.submit(&mut doc, "");
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 3, "one point added");
        assert_eq!(
            objects[2].layer, current,
            "the point goes on the current layer"
        );
    }
}
