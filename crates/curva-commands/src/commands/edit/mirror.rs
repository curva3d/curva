//! `Mirror`, as in Rhino: a mirror image of objects across a plane, the one standing on a line
//! drawn on the plane being drawn on, or with `3Point` the one through three points. `Copy` (on,
//! as in Rhino) keeps the originals, and each curve's image then follows it (`History`). `XAxis`
//! and `YAxis` mirror at once across the planes standing on the construction plane's own axes,
//! and `ZAxis` across the construction plane itself (measured in Rhino 8). Rhino's `Object` is
//! still to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::{Change, changed};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_kernel::{Curve, Point, Similarity, cross, sub, unit};

const THREE_POINT: &str = "3Point";
const COPY: &str = "Copy";
const X_AXIS: &str = "XAxis";
const Y_AXIS: &str = "YAxis";
const Z_AXIS: &str = "ZAxis";

/// The recipe.
#[derive(Default)]
pub struct Mirror;

/// A plane, as a point on it and its unit normal.
type Plane = (Point, Point);

/// The plane standing on the line from `start` to `end` on a plane with normal `axis`, or `None`
/// if the line has no length.
fn standing_on(axis: Point, start: Point, end: Point) -> Option<Plane> {
    Some((start, unit(cross(sub(end, start), axis))?))
}

/// The plane through three points, or `None` if they are in a line.
fn through(a: Point, b: Point, c: Point) -> Option<Plane> {
    Some((a, unit(cross(sub(b, a), sub(c, a)))?))
}

/// The points given after the objects.
fn given(cx: &Context<'_>) -> Vec<Point> {
    cx.values.iter().skip(1).filter_map(Value::point).collect()
}

/// The plane mirrored across: the one the mode chosen names, or the one the points give; `None`
/// while they are too few, or when they make no plane.
fn mirror_plane(cx: &Context<'_>) -> Option<Plane> {
    let [x, y] = cx.plane();
    let up = cross(x, y);
    let (origin, _) = cx.doc.work_frame();
    let along = |axis: Point| std::array::from_fn(|i| origin[i] + axis[i]);
    match (cx.mode, given(cx).as_slice()) {
        (Some(X_AXIS), _) => standing_on(up, origin, along(x)),
        (Some(Y_AXIS), _) => standing_on(up, origin, along(y)),
        (Some(Z_AXIS), _) => Some((origin, unit(up)?)),
        (Some(THREE_POINT), [a, b, c, ..]) => through(*a, *b, *c),
        (None, [start, end, ..]) => standing_on(up, *start, *end),
        _ => None,
    }
}

impl Recipe for Mirror {
    const NAME: &'static str = "mirror";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::mode(THREE_POINT),
        OptionDef::toggle(COPY, true),
        OptionDef::finish(X_AXIS),
        OptionDef::finish(Y_AXIS),
        OptionDef::finish(Z_AXIS),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.mirror.objects").offering(&[])];
        if cx.values.is_empty() {
            return steps;
        }
        let points = given(cx);
        if cx.mode == Some(THREE_POINT) {
            steps.push(StepDef::point("prompt.mirror.first").offering(&[COPY]));
            for prompt in ["prompt.mirror.second", "prompt.mirror.third"]
                .into_iter()
                .take(points.len().min(2))
            {
                steps.push(StepDef::point(prompt).from(points[0]).offering(&[COPY]));
            }
            return steps;
        }
        steps.push(StepDef::point("prompt.mirror.start"));
        if let Some(start) = points.first() {
            steps.push(
                StepDef::point("prompt.mirror.end")
                    .from(*start)
                    .offering(&[COPY]),
            );
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        let needed = if cx.mode == Some(THREE_POINT) { 3 } else { 2 };
        if cx.mode.is_none_or(|mode| mode == THREE_POINT)
            && given(cx).len() >= needed
            && mirror_plane(cx).is_none()
        {
            return Err(Message::new(if needed == 3 {
                "error.mirror_points_in_line"
            } else {
                "error.reference_point"
            }));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        // Lines between the points given, round the triangle once there are three.
        let points = given(cx);
        let guides = Curve::polyline(points.clone(), points.len() == 3)
            .ok()
            .filter(|_| points.len() >= 2);
        let Some((origin, normal)) = mirror_plane(cx) else {
            return Ok(Made {
                guides: guides.into_iter().collect(),
                ..Made::default()
            });
        };
        let change = Similarity::mirror(origin, normal);
        let copy = cx.toggle(COPY);
        let mut made = changed(cx, ids, &[Change::Map(change)], copy, |source, _| {
            let is_curve = cx
                .doc
                .state()
                .objects
                .iter()
                .any(|o| o.id == source && o.curve().is_some());
            is_curve.then_some(curva_document::Recipe::mirror(source, origin, normal))
        });
        made.guides.extend(guides);
        let count = if copy { made.derived.len() } else { ids.len() };
        made.message = Some(Message::with("done.mirror", vec![count.to_string()]));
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
        let id = doc.add(Curve::line([1.0, 2.0, 0.0], [3.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    /// A line starting at (1,2,3), Rhino's measured point, selected.
    fn selected_line_off_the_plane() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 2.0, 3.0], [2.0, 2.0, 3.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn ends(doc: &Document, index: usize) -> Vec<Point> {
        doc.state().objects[index]
            .curve()
            .unwrap()
            .sample()
            .unwrap()
    }

    fn close(a: Point, b: Point) -> bool {
        (0..3).all(|axis| (a[axis] - b[axis]).abs() < 1e-9)
    }

    #[test]
    fn it_adds_a_mirror_image_and_keeps_the_original() {
        let mut doc = selected_line();
        run(&mut doc, &["mirror", "0,0", "0,10"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(ends(&doc, 0)[0], [1.0, 2.0, 0.0]);
        assert!(close(ends(&doc, 1)[0], [-1.0, 2.0, 0.0]));
        assert!(close(ends(&doc, 1)[1], [-3.0, 2.0, 0.0]));
    }

    #[test]
    fn it_mirrors_across_a_slanted_line() {
        let mut doc = selected_line();
        run(&mut doc, &["mirror", "0,0", "5,5"]);
        assert!(close(ends(&doc, 1)[0], [2.0, 1.0, 0.0]));
    }

    #[test]
    fn it_uses_the_plane_being_drawn_on() {
        let mut doc = selected_line();
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        run(&mut doc, &["mirror", "0,0,0", "1,0,0"]);
        assert!(close(ends(&doc, 1)[0], [1.0, 2.0, 0.0]));
    }

    #[test]
    fn a_line_with_no_length_makes_nothing() {
        let mut doc = selected_line();
        run(&mut doc, &["mirror", "1,1", "1,1"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn x_axis_mirrors_at_once_and_copy_off_moves_the_original() {
        let mut doc = selected_line();
        run(&mut doc, &["mirror", "xaxis"]);
        assert!(close(ends(&doc, 1)[0], [1.0, -2.0, 0.0]));
        let mut doc = selected_line();
        run(&mut doc, &["mirror", "0,0", "copy", "1,0"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(close(ends(&doc, 0)[0], [1.0, -2.0, 0.0]));
    }

    #[test]
    fn it_asks_as_rhino_8_does() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["mirror"]);
        let prompt = processor.prompt().unwrap();
        assert!(prompt.starts_with("Start of mirror plane"), "{prompt}");
        assert!(
            prompt.contains("3Point  Copy=Yes  XAxis  YAxis  ZAxis"),
            "{prompt}"
        );
        let processor = run(&mut doc, &["mirror", "3point"]);
        let prompt = processor.prompt().unwrap();
        assert!(
            prompt.starts_with("First point of mirror plane"),
            "{prompt}"
        );
        assert!(prompt.ends_with("( Copy=Yes  Undo )"), "{prompt}");
    }

    #[test]
    fn the_axes_mirror_a_point_as_in_rhino_8() {
        // Measured in Rhino 8: (1,2,3) goes to (1,-2,3), (-1,2,3) and (1,2,-3).
        for (axis, image) in [
            ("xaxis", [1.0, -2.0, 3.0]),
            ("yaxis", [-1.0, 2.0, 3.0]),
            ("zaxis", [1.0, 2.0, -3.0]),
        ] {
            let mut doc = selected_line_off_the_plane();
            run(&mut doc, &["mirror", axis]);
            assert!(
                close(ends(&doc, 1)[0], image),
                "{axis}: {:?}",
                ends(&doc, 1)[0]
            );
        }
    }

    #[test]
    fn three_points_mirror_across_the_plane_through_them() {
        // Measured in Rhino 8: across the plane through (0,0,0), (1,1,0) and (0,0,1), (1,2,3)
        // goes to (2,1,3).
        let mut doc = selected_line_off_the_plane();
        run(&mut doc, &["mirror", "3point", "0,0,0", "1,1,0", "0,0,1"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert!(
            close(ends(&doc, 1)[0], [2.0, 1.0, 3.0]),
            "{:?}",
            ends(&doc, 1)[0]
        );
    }

    #[test]
    fn three_points_in_a_line_make_nothing() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["mirror", "3point", "0,0", "1,0", "2,0"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(!processor.is_running());
    }
}
