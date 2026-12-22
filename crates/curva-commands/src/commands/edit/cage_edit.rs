//! The `CageEdit` command.

use super::support::*;
use crate::Message;
use crate::commands::arguments::*;
use crate::recipe::{Context, Made, Recipe, StepDef, Value, run_points};
use curva_document::Shape;
use curva_kernel::{Curve, Point, gap};

/// `CageEdit`: moves the corners of a box around objects, the objects following inside it:
/// pick a corner (the nearest is taken) and where it goes, as often as wanted; Enter applies it.
#[derive(Default)]
pub struct CageEdit;

impl Recipe for CageEdit {
    const NAME: &'static str = "cageedit";

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.cageedit.objects")];
        if cx.values.is_empty() {
            return steps;
        }
        let clicks = &cx.values[1..];
        let prompt = |i: usize| {
            if i.is_multiple_of(2) {
                "prompt.cageedit.corner"
            } else {
                "prompt.cageedit.to"
            }
        };
        for (i, _) in clicks.iter().enumerate() {
            let step = StepDef::point(prompt(i));
            steps.push(if i.is_multiple_of(2) && i >= 2 {
                step.optional()
            } else {
                step
            });
        }
        if clicks.last() != Some(&Value::Empty) {
            let i = clicks.len();
            let mut step = StepDef::point(prompt(i));
            if let Some(Value::Point(last)) = clicks.last() {
                step = step.from(*last);
            }
            steps.push(if i.is_multiple_of(2) && i >= 2 {
                step.optional()
            } else {
                step
            });
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let ids = objects(cx, 0);
        let (low, high, unmeasured) = box_of(cx, ids);
        if low[0] > high[0] {
            if unmeasured > 0 {
                return Err(Message::new("error.cage_unmeasured"));
            }
            return Ok(Made::default());
        }
        let size: Point = std::array::from_fn(|k| (high[k] - low[k]).max(1e-9));
        let corner_at = |c: usize| -> Point {
            std::array::from_fn(|k| if c >> k & 1 == 1 { high[k] } else { low[k] })
        };
        let mut corners: Vec<Point> = (0..8).map(corner_at).collect();
        let clicks = run_points(cx);
        for pair in clicks.chunks(2).filter(|p| p.len() == 2) {
            let nearest = (0..8)
                .min_by(|a, b| gap(corner_at(*a), pair[0]).total_cmp(&gap(corner_at(*b), pair[0])))
                .unwrap_or(0);
            corners[nearest] = pair[1];
        }
        let map = move |p: Point| {
            let t: Point = std::array::from_fn(|k| (p[k] - low[k]) / size[k]);
            let mut out = [0.0; 3];
            for (c, corner) in corners.iter().enumerate() {
                let w: f64 = (0..3)
                    .map(|k| if c >> k & 1 == 1 { t[k] } else { 1.0 - t[k] })
                    .product();
                for k in 0..3 {
                    out[k] += w * corner[k];
                }
            }
            out
        };
        if cx.values.last() != Some(&Value::Empty) && cx.previewing {
            let guides = (0..8)
                .flat_map(|c| {
                    (0..3)
                        .filter(move |k| c >> k & 1 == 0)
                        .map(move |k| (c, c | 1 << k))
                })
                .filter_map(|(a, b)| Curve::line(map(corner_at(a)), map(corner_at(b))).ok())
                .collect();
            return Ok(Made {
                guides,
                ..Made::default()
            });
        }
        // Both counts go in the one reply: the objects that cannot be measured, and the ones the
        // cage cannot edit (a block, text or an OPO object).
        let mut made = deform_all(cx, ids, &map, "done.cageedit")?;
        let edited = made.replace.len().to_string();
        let not_editable = cx
            .doc
            .state()
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .filter(|o| {
                matches!(
                    o.shape,
                    Shape::Instance(_) | Shape::Annotation(_) | Shape::Opo(_)
                )
            })
            .count();
        let note = match (unmeasured > 0, not_editable > 0) {
            (true, true) => Some(Message::with(
                "done.cageedit_both",
                vec![edited, unmeasured.to_string(), not_editable.to_string()],
            )),
            (true, false) => Some(Message::with(
                "done.cageedit_left_out",
                vec![edited, unmeasured.to_string()],
            )),
            // Only the deformation's own note, already set by deform_all.
            (false, _) => None,
        };
        if let Some(note) = note {
            made.message = Some(note);
        }
        Ok(made)
    }
}

/// The box around the chosen objects: its low and high corners, and how many objects had no
/// points to measure (a failed sample, or an object with no points), left out of the box.
fn box_of(cx: &Context<'_>, ids: &[u64]) -> (Point, Point, usize) {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    let mut unmeasured = 0;
    for object in cx
        .doc
        .state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
    {
        let points: Vec<Point> = match &object.shape {
            Shape::Curve(c) => c.sample().unwrap_or_default(),
            Shape::Body(b) => b.bounds().map(|(l, h)| vec![l, h]).unwrap_or_default(),
            Shape::Mesh(m) => m.vertices().to_vec(),
            Shape::SubD(s) => s.cage().vertices().to_vec(),
            Shape::Instance(_) | Shape::Opo(_) => Vec::new(),
            Shape::Annotation(_) => object
                .shape
                .bounds()
                .map(|(l, h)| vec![l, h])
                .unwrap_or_default(),
        };
        if points.is_empty() {
            unmeasured += 1;
            continue;
        }
        for p in points {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
    }
    (low, high, unmeasured)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn line(a: [f64; 3], b: [f64; 3]) -> Curve {
        Curve::line(a, b).unwrap()
    }

    #[test]
    fn an_object_that_cannot_be_measured_is_counted_in_the_reply() {
        let mut doc = Document::default();
        let measured = doc.add(line([0.0; 3], [2.0, 2.0, 2.0]));
        let block_line = doc.add(line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]));
        let (_, instance) = doc.define_block("Chair".to_owned(), [0.0; 3], &[block_line]);
        let before = doc.state().objects.clone();
        doc.select(&[measured, instance]);
        let processor = run(&mut doc, &["cageedit", "2,2,2", "4,4,4", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|line| line.contains("could not be measured")),
            "{:?}",
            processor.log()
        );
        // The block is not changed by the cage, and the line is.
        let block = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == instance)
            .unwrap();
        assert_eq!(
            block.shape,
            before.iter().find(|o| o.id == instance).unwrap().shape
        );
        let moved = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == measured)
            .unwrap();
        assert_ne!(
            moved.shape,
            before.iter().find(|o| o.id == measured).unwrap().shape
        );
    }

    #[test]
    fn only_objects_that_cannot_be_measured_is_an_error_not_an_empty_cage() {
        let mut doc = Document::default();
        let block_line = doc.add(line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]));
        let (_, instance) = doc.define_block("Chair".to_owned(), [0.0; 3], &[block_line]);
        let before = doc.state().objects.clone();
        doc.select(&[instance]);
        let processor = run(&mut doc, &["cageedit", "2,2,2", "4,4,4", ""]);
        assert!(
            processor
                .log()
                .iter()
                .any(|line| line.contains("None of the objects could be measured")),
            "{:?}",
            processor.log()
        );
        assert_eq!(doc.state().objects, before);
    }
}
