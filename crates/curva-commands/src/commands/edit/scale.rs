//! `Scale`, as in Rhino: resizes objects evenly about a base point, by a factor typed or by two
//! reference points. Enter for the base point takes the middle of the box around the objects,
//! Rhino's "automatic". `Copy` resizes copies instead; `Rigid` moves each object as its own
//! middle is resized, keeping its shape and size, and is remembered, as in Rhino 8.

use crate::Message;
use crate::commands::edit::parts::{changed_or_parts, of_parts};
use crate::commands::edit::support::{bounds_of, box_centre, middle};
use crate::commands::{Change, changed_each};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Point, Similarity, gap, sub};

/// Smallest size change treated as real.
const SMALLEST_FACTOR: f64 = 1e-9;
const COPY: &str = "Copy";
const RIGID: &str = "Rigid";

/// The recipe.
#[derive(Default)]
pub struct Scale;

/// The point resized about: the one given, or with Enter the middle of the box around the
/// objects (measured in Rhino 8).
fn base(cx: &Context<'_>) -> Option<Point> {
    match (cx.values.first()?, cx.values.get(1)?) {
        (_, Value::Point(p)) => Some(*p),
        (Value::Objects(ids), Value::Empty) => box_centre(cx, ids),
        _ => None,
    }
}

/// The factor the answers give: typed, or how much further the second reference point is.
fn factor(cx: &Context<'_>) -> Option<f64> {
    let origin = base(cx)?;
    match cx.values.get(2)? {
        Value::Number(factor) => Some(*factor),
        Value::Point(first) => {
            let second = cx.values.get(3).and_then(Value::point)?;
            Some(gap(second, origin) / gap(*first, origin))
        }
        _ => None,
    }
}

/// Each object moved as the middle of its box is resized, keeping its own shape and size, as
/// Rhino's `Rigid` moves them (measured in Rhino 8).
fn rigidly(cx: &Context<'_>, ids: &[u64], scaling: &Similarity, copy: bool) -> Made {
    let each: Vec<(u64, Change)> = cx
        .doc
        .state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .filter_map(|o| {
            let centre = middle(bounds_of(cx.doc, o)?);
            Some((o.id, Change::Move(sub(scaling.point(centre), centre))))
        })
        .collect();
    changed_each(cx, &each, copy, |_, _| None)
}

impl Recipe for Scale {
    const NAME: &'static str = "scale";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(COPY, false),
        OptionDef::toggle(RIGID, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.scale.objects")
                .offering(&[])
                .taking_parts(),
        ];
        if !cx.values.is_empty() {
            steps.push(StepDef::point("prompt.scale.base").optional());
        }
        if let Some(origin) = base(cx) {
            steps.push(StepDef::point_or_number("prompt.scale.factor").from(origin));
            if cx.values.get(2).and_then(Value::point).is_some() {
                steps.push(StepDef::point("prompt.scale.second").from(origin));
            }
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if let Some(factor) = factor(cx)
            && !(factor.is_finite() && factor >= SMALLEST_FACTOR)
        {
            return Err(Message::new("error.bad_factor"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(origin)) = (cx.values.first(), base(cx)) else {
            return Ok(Made::default());
        };
        let mut guides: Vec<Curve> = cx.values[2..]
            .iter()
            .filter_map(Value::point)
            .filter_map(|p| Curve::line(origin, p).ok())
            .collect();
        let Some(factor) = factor(cx).filter(|f| f.is_finite() && *f >= SMALLEST_FACTOR) else {
            return Ok(Made {
                guides,
                ..Made::default()
            });
        };
        let scaling = Similarity::scaling(origin, factor);
        let copy = cx.toggle(COPY);
        // Picked control points and parts resize as usual: each is a point, its own middle.
        let mut made = if cx.toggle(RIGID) && (copy || !of_parts(cx, ids)) {
            rigidly(cx, ids, &scaling, copy)
        } else {
            changed_or_parts(cx, ids, Change::Map(scaling), copy, |_, _| None)?
        };
        made.guides.append(&mut guides);
        made.message = Some(Message::with("done.scale", vec![ids.len().to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, Point};

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 0.0, 0.0], [3.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn ends(doc: &Document) -> Vec<Point> {
        doc.state().objects[0].curve().unwrap().sample().unwrap()
    }

    /// The middle of the box around object `index`.
    fn middle_of(doc: &Document, index: usize) -> Point {
        let (low, high) = doc.state().objects[index].shape.bounds().unwrap();
        std::array::from_fn(|i| f64::midpoint(low[i], high[i]))
    }

    fn close(a: Point, b: Point, within: f64) -> bool {
        (0..3).all(|axis| (a[axis] - b[axis]).abs() < within)
    }

    #[test]
    fn a_typed_factor_scales_about_the_origin() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "1,0", "2"]);
        assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
    }

    #[test]
    fn two_reference_points_give_the_ratio_of_their_distances() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "0,0", "2,0", "0,6"]);
        assert_eq!(ends(&doc), [[3.0, 0.0, 0.0], [9.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_circle_stays_a_circle() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale", "0,0", "3"]);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - std::f64::consts::TAU * 6.0).abs() < 1e-9);
    }

    #[test]
    fn a_zero_or_negative_factor_changes_nothing() {
        for factor in ["0", "-2"] {
            let mut doc = selected_line();
            run(&mut doc, &["scale", "0,0", factor]);
            assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
        }
    }

    #[test]
    fn a_reference_point_on_the_origin_changes_nothing() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "0,0", "0,0", "2,0"]);
        assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
    }

    #[test]
    fn copy_resizes_a_copy_and_keeps_the_original() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "copy", "0,0", "2"]);
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn enter_resizes_about_the_middle_of_the_box_around_the_objects() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["scale"]);
        assert!(
            processor
                .prompt()
                .unwrap()
                .contains("Press Enter for automatic")
        );
        run(&mut doc, &["scale", "", "2"]);
        assert_eq!(ends(&doc), [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]);
    }

    #[test]
    fn enter_takes_the_tight_box_of_a_curve_as_rhino_does() {
        // Measured in Rhino 8: the box's middle is (1.5, 0.888889), not the control points'
        // (1.5, 2), so the curve's start goes to minus that when doubled about it.
        let mut doc = Document::default();
        let points = vec![[0.0; 3], [1.0, 4.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
        let id = doc.add(Curve::control_point(points, 3, false).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale", "", "2"]);
        assert!(
            close(ends(&doc)[0], [-1.5, -0.888_889, 0.0], 1e-3),
            "{:?}",
            ends(&doc)[0]
        );
    }

    #[test]
    fn rigid_moves_each_object_as_its_middle_is_resized() {
        // Measured in Rhino 8: about 0,0,0 by 2, a circle at (2,0) of radius 1 goes to (4,0)
        // and keeps its radius.
        let mut doc = Document::default();
        let circle = doc.add(Curve::circle([2.0, 0.0, 0.0], 1.0).unwrap());
        let line = doc.add(Curve::line([0.0, 5.0, 0.0], [2.0, 5.0, 0.0]).unwrap());
        doc.select(&[circle, line]);
        run(&mut doc, &["scale", "rigid", "0,0", "2"]);
        assert!(close(middle_of(&doc, 0), [4.0, 0.0, 0.0], 1e-9));
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - std::f64::consts::TAU).abs() < 1e-9);
        let line_ends = doc.state().objects[1].curve().unwrap().sample().unwrap();
        assert_eq!(line_ends, [[1.0, 10.0, 0.0], [3.0, 10.0, 0.0]]);
    }

    #[test]
    fn rigid_is_remembered_and_copies_too() {
        let mut doc = selected_line();
        run(&mut doc, &["scale", "rigid", "copy", "0,0", "2"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(ends(&doc), [[1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]);
        let copy = doc.state().objects[1].curve().unwrap().sample().unwrap();
        assert_eq!(copy, [[3.0, 0.0, 0.0], [5.0, 0.0, 0.0]]);
        doc.select(&[doc.state().objects[0].id]);
        let processor = run(&mut doc, &["scale"]);
        assert!(processor.prompt().unwrap().contains("Rigid=Yes"));
    }
}
