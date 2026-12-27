//! The `Intersect` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::support::*;
use crate::commands::{bodies_of, curves_of};
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::Curve;

/// `Intersect`: curves where surfaces and solids meet each other, and points where curves cross.
#[derive(Default)]
pub struct Intersect;

impl Recipe for Intersect {
    const NAME: &'static str = "intersect";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.intersect.objects").at_least(2)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0);
        let bodies = bodies_of(cx.doc, ids);
        let curves = curves_of(cx.doc, ids);
        let mut made = Made::default();
        let boxes = boxes_of(&bodies).map_err(|e| failed(&e))?;
        for (i, (id, a)) in bodies.iter().enumerate() {
            for (j, (_, b)) in bodies.iter().enumerate().skip(i + 1) {
                if !boxes_meet(boxes[i], boxes[j]) {
                    continue;
                }
                made.derived.extend(added_curves(
                    a.intersections(b).map_err(|e| failed(&e))?,
                    *id,
                ));
            }
        }
        for (i, (_, a)) in curves.iter().enumerate() {
            for (_, b) in &curves[i + 1..] {
                let found = curva_kernel::crossings(a, b).map_err(|e| failed(&e))?;
                for at in found {
                    made.add.push(Shape::Curve(Curve::Point { at }));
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
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Body;
    use std::time::Instant;

    #[test]
    fn bodies_with_apart_boxes_are_skipped_and_overlapping_ones_still_intersect() {
        let mut doc = Document::default();
        let near = Body::cuboid([0.0; 3], [800.0, 4000.0, 3000.0]).unwrap();
        let cutter = Body::cuboid([500.0, 0.0, 0.0], [800.0, 4000.0, 3000.0]).unwrap();
        let far = Body::cuboid([50_000.0, 0.0, 0.0], [800.0, 4000.0, 3000.0]).unwrap();
        let ids = [doc.add_body(near), doc.add_body(cutter), doc.add_body(far)];
        doc.select(&ids);
        let t = Instant::now();
        run(&mut doc, &["intersect"]);
        let made = doc.state().objects.len() - 3;
        assert!(made > 0, "the two overlapping boxes must still meet");
        assert!(
            t.elapsed().as_secs() < 30,
            "apart boxes must not cost a body test"
        );
    }
}
