//! `Scale2D`: resizes objects evenly across the plane being drawn on, but not out of it. Options
//! `Copy` and `Rigid`, as in Rhino. With `Copy`, each factor, or each second reference point after
//! a first, makes a copy of the objects as they were; after a pair, Enter ends the copies, and
//! Escape keeps the copies made (measured in Rhino 8, 14 December).

use super::stretch::{
    Options, moved_rigidly, opo_stretched, put, request, stretch_point, stretch_report,
};
use crate::commands::{
    ask_objects, bodies_of, curves_of, guide, instances_of, objects_or_selection, opened,
    result_bodies, unexpected,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, KernelError, Point, dot, sub};

/// Smallest size change treated as real.
const SMALLEST_FACTOR: f64 = 1e-9;
/// Where this command's remembered options are kept in the document.
const PREFIX: &str = "scale2d";

/// The running command.
#[derive(Default)]
pub struct Scale2D {
    ids: Option<Vec<u64>>,
    origin: Option<Point>,
    first: Option<Point>,
    /// The copies placed so far with `Copy`, each from the objects as they were.
    placed: usize,
    /// The message that ends the command, from the last scaling made.
    report: Option<Message>,
}

fn reach(origin: Point, p: Point) -> f64 {
    let offset = sub(p, origin);
    dot(offset, offset).sqrt()
}

fn scaled(
    doc: &Document,
    ids: &[u64],
    origin: Point,
    factor: f64,
) -> Result<Vec<(u64, Shape)>, KernelError> {
    let [x, y] = doc.work_plane();
    let mut made = Vec::new();
    for (id, curve) in curves_of(doc, ids) {
        let curve = curve
            .stretched(origin, x, factor)?
            .stretched(origin, y, factor)?;
        made.push((id, Shape::Curve(curve)));
    }
    // Solids and surfaces scale too, as in Rhino (#507).
    for (id, body) in bodies_of(doc, ids) {
        let body = body
            .stretched(origin, x, factor)?
            .stretched(origin, y, factor)?;
        made.push((id, Shape::Body(body)));
    }
    // Blocks scale too, their placement taking the stretch both ways.
    let stretch = curva_document::blocks::followed_by(
        &curva_document::blocks::stretched_by(origin, x, factor),
        &curva_document::blocks::stretched_by(origin, y, factor),
    );
    for (id, instance) in instances_of(doc, ids) {
        let placement = curva_document::blocks::followed_by(&instance.placement, &stretch);
        made.push((
            id,
            Shape::Instance(curva_document::blocks::Instance {
                placement,
                ..instance
            }),
        ));
    }
    // Walls stretch with their paths, and their heights only where the plane covers the vertical.
    made.extend(opo_stretched(doc, ids, origin, &[(x, factor), (y, factor)]));
    Ok(made)
}

/// The new shapes of the objects `ids`: moved with `Rigid`, else scaled across the plane.
fn changed(
    doc: &Document,
    ids: &[u64],
    origin: Point,
    factor: f64,
    options: Options,
) -> Result<Vec<(u64, Shape)>, KernelError> {
    if options.rigid {
        let [x, y] = doc.work_plane();
        return Ok(moved_rigidly(doc, ids, |p| {
            stretch_point(p, origin, &[(x, factor), (y, factor)])
        }));
    }
    scaled(doc, ids, origin, factor)
}

impl Scale2D {
    /// The question now due: the origin, the factor, or the second reference point. With `Copy`
    /// after a pair, the second point comes again and Enter ends the copies; after a factor it
    /// comes again without Enter, as Rhino asks it.
    fn ask(&self, doc: &Document) -> Step {
        let options = Options::read(doc, PREFIX);
        let (key, kind, preview) = match (self.origin, self.first) {
            (None, _) => ("prompt.stretch.origin", Kind::Point, Vec::new()),
            (Some(origin), None) => ("prompt.stretch.factor", Kind::PointOrNumber, vec![origin]),
            (Some(origin), Some(_)) if self.placed > 0 => {
                ("prompt.stretch.second.again", Kind::Point, vec![origin])
            }
            (Some(origin), Some(_)) => ("prompt.stretch.second", Kind::Point, vec![origin]),
        };
        let allow_empty = self.placed > 0 && self.first.is_some();
        Step::Ask(Request {
            allow_empty,
            ..request(key, kind, preview, options, false)
        })
    }

    /// Scales the objects by `factor` about `origin`: with `Copy` the copy is placed and the
    /// question comes again; otherwise the command is done.
    fn finish(&mut self, doc: &mut Document, ids: &[u64], origin: Point, factor: f64) -> Step {
        if !factor.is_finite() || factor < SMALLEST_FACTOR {
            return Step::Failed(Message::new("error.bad_factor"));
        }
        let options = Options::read(doc, PREFIX);
        match changed(doc, ids, origin, factor, options) {
            Ok(made) => {
                let report = stretch_report(ids, &made);
                self.report = Some(report.clone());
                put(doc, made, options.copy);
                if !options.copy {
                    return Step::Done(Some(report));
                }
                self.placed += 1;
                self.ask(doc)
            }
            Err(error) => crate::commands::geometry_failed(&error),
        }
    }

    /// The factor the cursor, or a typed number, gives so far, once the origin is known.
    fn factor_now(&self, live: &Live) -> Option<f64> {
        let origin = self.origin?;
        match (self.first, live.number, live.cursor) {
            (None, Some(typed), _) => Some(typed),
            (Some(first), _, Some(cursor)) => Some(reach(origin, cursor) / reach(origin, first)),
            _ => None,
        }
    }
}

impl Command for Scale2D {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.scale.objects");
            };
            self.ids = Some(chosen);
            return self.ask(doc);
        };
        if let Some(Answer::Option(word)) = answer {
            Options::toggle(doc, PREFIX, word);
            return self.ask(doc);
        }
        match (self.origin, self.first, answer) {
            (None, None, Some(Answer::Point(origin))) => {
                self.origin = Some(origin);
                self.ask(doc)
            }
            (Some(_), Some(_), Some(Answer::Empty)) if self.placed > 0 => {
                Step::Done(self.report.clone())
            }
            (Some(origin), None, Some(Answer::Number(factor))) => {
                self.finish(doc, &ids, origin, factor)
            }
            (Some(_), None, Some(Answer::Point(first))) => {
                self.first = Some(first);
                self.ask(doc)
            }
            (Some(origin), Some(first), Some(Answer::Point(second))) => self.finish(
                doc,
                &ids,
                origin,
                reach(origin, second) / reach(origin, first),
            ),
            _ => unexpected(),
        }
    }

    fn keeps_on_cancel(&self) -> bool {
        self.placed > 0
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(ids), Some(origin)) = (&self.ids, self.origin) else {
            return Vec::new();
        };
        let options = Options::read(doc, PREFIX);
        let mut shown = live.cursor.map_or_else(Vec::new, |c| guide(origin, c));
        if let Some(made) = self
            .factor_now(live)
            .filter(|f| f.is_finite() && *f >= SMALLEST_FACTOR)
            .and_then(|f| changed(doc, ids, origin, f, options).ok())
        {
            let shapes: Vec<Shape> = made.into_iter().map(|(_, shape)| shape).collect();
            shown.extend(opened(doc, &shapes).iter().flat_map(Shape::outlines));
        }
        shown
    }

    fn preview_bodies(&self, doc: &Document, live: &Live) -> Vec<curva_kernel::Body> {
        let (Some(ids), Some(origin)) = (&self.ids, self.origin) else {
            return Vec::new();
        };
        let options = Options::read(doc, PREFIX);
        self.factor_now(live)
            .filter(|f| f.is_finite() && *f >= SMALLEST_FACTOR)
            .and_then(|f| changed(doc, ids, origin, f, options).ok())
            .map(|made| {
                let shapes: Vec<Shape> = made.into_iter().map(|(_, shape)| shape).collect();
                result_bodies(&opened(doc, &shapes))
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn a_solid_scales_across_the_plane_too_as_in_rhino() {
        let mut doc = Document::default();
        let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale2d", "0,0", "2"]);
        let (low, high) = doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!((high[0] - low[0] - 2.0).abs() < 1e-6, "{low:?} {high:?}");
        assert!((high[2] - low[2] - 1.0).abs() < 1e-6, "height stays");
    }

    #[test]
    fn it_scales_across_the_plane_and_leaves_height_alone() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 5.0], [2.0, 1.0, 5.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale2d", "0,0", "2"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points, [[2.0, 2.0, 5.0], [4.0, 2.0, 5.0]]);
    }

    #[test]
    fn it_follows_the_plane_being_drawn_on() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 7.0, 1.0], [2.0, 7.0, 1.0]).unwrap());
        doc.select(&[id]);
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        run(&mut doc, &["scale2d", "0,0", "2"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points, [[2.0, 7.0, 2.0], [4.0, 7.0, 2.0]]);
    }

    #[test]
    fn a_bad_factor_changes_nothing() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale2d", "0,0", "0"]);
        assert_eq!(
            doc.state().objects[0].curve().unwrap().sample().unwrap()[0],
            [1.0, 1.0, 0.0]
        );
    }

    #[test]
    fn rigid_moves_the_line_by_how_far_its_middle_goes() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale2d", "0,0", "rigid", "2"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points, [[2.5, 2.5, 0.0], [3.5, 3.5, 0.0]]);
    }

    /// The line from (1, 1) to (2, 2), selected.
    fn selected_diagonal() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    /// The first and last point of each object.
    fn spans(doc: &Document) -> Vec<([f64; 3], [f64; 3])> {
        doc.state()
            .objects
            .iter()
            .map(|object| {
                let points = object.curve().unwrap().sample().unwrap();
                (points[0], *points.last().unwrap())
            })
            .collect()
    }

    /// As Rhino 8 does (measured): with Copy, each typed factor makes a copy of the objects as they
    /// were; Escape keeps the copies made, and one undo takes them all back.
    #[test]
    fn copy_repeats_each_factor_from_the_original_and_escape_keeps_them() {
        let mut doc = selected_diagonal();
        let mut processor = run(&mut doc, &["scale2d", "0,0", "copy", "2", "3"]);
        processor.cancel(&mut doc);
        let spans = spans(&doc);
        assert_eq!(spans.len(), 3, "{spans:?}");
        for wanted in [
            ([1.0, 1.0, 0.0], [2.0, 2.0, 0.0]),
            ([2.0, 2.0, 0.0], [4.0, 4.0, 0.0]),
            ([3.0, 3.0, 0.0], [6.0, 6.0, 0.0]),
        ] {
            assert!(spans.contains(&wanted), "{wanted:?} not in {spans:?}");
        }
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// As Rhino 8 does (measured): after a pair, later second points turn from the same first
    /// reference point, and Enter ends the copies.
    #[test]
    fn second_points_repeat_from_the_first_until_enter() {
        let mut doc = selected_diagonal();
        run(
            &mut doc,
            &["scale2d", "0,0", "copy", "2,0", "4,0", "6,0", ""],
        );
        let spans = spans(&doc);
        assert_eq!(spans.len(), 3, "{spans:?}");
        for wanted in [
            ([2.0, 2.0, 0.0], [4.0, 4.0, 0.0]),
            ([3.0, 3.0, 0.0], [6.0, 6.0, 0.0]),
        ] {
            assert!(spans.contains(&wanted), "{wanted:?} not in {spans:?}");
        }
    }

    #[test]
    fn copy_leaves_the_original_and_scales_the_copy() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale2d", "0,0", "copy", "2"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(
            doc.state().objects[0].curve().unwrap().sample().unwrap(),
            [[1.0, 1.0, 0.0], [2.0, 2.0, 0.0]]
        );
        assert_eq!(
            doc.state().objects[1].curve().unwrap().sample().unwrap(),
            [[2.0, 2.0, 0.0], [4.0, 4.0, 0.0]]
        );
    }
}
