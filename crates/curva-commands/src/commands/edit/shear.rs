//! The `Shear` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Point, cross, dot, sub, unit};

/// `Shear`: slants objects: an origin, a reference point setting the slant's direction, then
/// the angle. As in Rhino 8 (measured): points move square to the reference direction, in the
/// construction plane, in proportion to how far along it they are from the origin. `Copy`
/// slants copies instead, one for each angle given, until Enter. Rhino's `Rigid` is still to
/// come (`docs/commands/rhino-reference.md`).
#[derive(Default)]
pub struct Shear;

const COPY: &str = "Copy";

impl Shear {
    fn map(
        origin: Point,
        reference: Point,
        angle_degrees: f64,
        normal: Point,
    ) -> Option<[[f64; 4]; 4]> {
        let r = unit(sub(reference, origin))?;
        let p = unit(cross(normal, r))?;
        let k = angle_degrees.to_radians().tan();
        // x' = x + k ((x - o) · r) p: each axis's image, then the move.
        let image = |axis: usize| -> [f64; 4] {
            let mut row = [0.0; 4];
            row[axis] = 1.0;
            for j in 0..3 {
                row[j] += k * r[axis] * p[j];
            }
            row
        };
        let shift = -k * dot(origin, r);
        Some([
            image(0),
            image(1),
            image(2),
            [shift * p[0], shift * p[1], shift * p[2], 1.0],
        ])
    }
}

impl Recipe for Shear {
    const NAME: &'static str = "shear";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(COPY, false)];
    // Each copy goes in as its angle is given, as Rhino's do.
    const PLACES_AS_IT_GOES: bool = true;

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.shear.objects").offering(&[])];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.shear.origin"));
        }
        if let Some(o) = point(cx, 1) {
            steps.push(StepDef::point("prompt.shear.reference").from(o));
        }
        if cx.values.len() >= 3 {
            steps.push(StepDef::number("prompt.shear.angle").remembered("Angle", 15.0));
        }
        // With Copy, Rhino 8 asks for angle after angle, a copy for each, until Enter
        // (measured); the later prompts say so and show no angle, as Rhino 8's do.
        if cx.toggle(COPY) && cx.values.len() >= 4 {
            for _ in 4..cx.values.len() {
                steps.push(StepDef::number("prompt.shear.next"));
            }
            if cx.values.last() != Some(&Value::Empty) {
                steps.push(StepDef::number("prompt.shear.next").optional());
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(o), Some(r)) = (point(cx, 1), point(cx, 2)) else {
            return Ok(Made::default());
        };
        let copy = cx.toggle(COPY);
        let angles: Vec<f64> = cx.values.iter().skip(3).filter_map(Value::number).collect();
        let mut made = Made::default();
        for angle in angles.iter().take(if copy { usize::MAX } else { 1 }) {
            if angle.abs() >= 89.0 {
                return Err(Message::new("error.shear_angle"));
            }
            let map = Self::map(o, r, *angle, up(cx))
                .ok_or_else(|| Message::new("error.reference_point"))?;
            for object in cx
                .doc
                .state()
                .objects
                .iter()
                .filter(|o| objects(cx, 0).contains(&o.id))
            {
                let shape = curva_document::blocks::shape_placed(&object.shape, &map)
                    .ok_or_else(|| Message::new("error.shear_failed"))?;
                if copy {
                    made.derived.push(Derived {
                        shape,
                        from: object.id,
                        history: None,
                    });
                } else {
                    made.replace.push((object.id, shape));
                }
            }
        }
        if !angles.is_empty() {
            let count = made.replace.len() + made.derived.len();
            made.message = Some(if count == 1 {
                Message::new("done.shear_one")
            } else {
                Message::with("done.shear", vec![count.to_string()])
            });
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn ends(doc: &Document) -> Vec<[Point; 2]> {
        doc.state()
            .objects
            .iter()
            .map(|o| {
                let points = o.curve().unwrap().sample().unwrap();
                [points[0], *points.last().unwrap()]
            })
            .collect()
    }

    fn near(a: &[[Point; 2]], b: &[[Point; 2]]) -> bool {
        a.len() == b.len()
            && a.iter().zip(b).all(|(p, q)| {
                p.iter()
                    .zip(q)
                    .all(|(u, v)| u.iter().zip(v).all(|(x, y)| (x - y).abs() < 1e-4))
            })
    }

    /// As Rhino 8 does (measured): with Copy, a copy for each angle until Enter, the original
    /// kept; without it, the line itself slanted.
    #[test]
    fn copy_slants_a_copy_for_each_angle_and_keeps_the_original() {
        let line = || {
            let mut doc = Document::default();
            let id = doc.add(Curve::line([0.0; 3], [10.0, 5.0, 0.0]).unwrap());
            doc.select(&[id]);
            doc
        };
        let mut doc = line();
        run(&mut doc, &["shear", "copy", "0,0", "10,0", "30", "15", ""]);
        let original = [[0.0; 3], [10.0, 5.0, 0.0]];
        let mut made = ends(&doc);
        made.sort_by(|a, b| a[1][1].total_cmp(&b[1][1]));
        assert!(near(
            &made,
            &[
                original,
                [[0.0; 3], [10.0, 7.6795, 0.0]],
                [[0.0; 3], [10.0, 10.7735, 0.0]],
            ]
        ));
        let mut doc = line();
        run(&mut doc, &["shear", "0,0", "10,0", "30"]);
        assert!(near(&ends(&doc), &[[[0.0; 3], [10.0, 10.7735, 0.0]]]));
    }

    /// As Rhino 8 asks (measured): the first angle shows the one Enter takes, and with Copy the
    /// later ones say that Enter ends, with no angle (#1024). One object is said in the singular.
    #[test]
    fn it_asks_as_rhino_8_does_and_says_one_object_in_the_singular() {
        let line = || {
            let mut doc = Document::default();
            let id = doc.add(Curve::line([0.0; 3], [10.0, 5.0, 0.0]).unwrap());
            doc.select(&[id]);
            doc
        };
        let processor = run(&mut line(), &["shear", "copy", "0,0", "10,0"]);
        let first = processor.prompt().unwrap();
        assert_eq!(first, "Shear angle <15> ( Copy=Yes )");
        let processor = run(&mut line(), &["shear", "copy", "0,0", "10,0", "30"]);
        let next = processor.prompt().unwrap();
        assert_eq!(next, "Shear angle. Press Enter when done ( Copy=Yes )");
        let processor = run(&mut line(), &["shear", "0,0", "10,0", "30"]);
        assert!(
            processor.log().iter().any(|l| l == "Sheared 1 object."),
            "{:?}",
            processor.log()
        );
    }
}
