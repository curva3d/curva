//! `Scale1D`: stretches objects in one direction. Options `Copy` and `Rigid`, as in Rhino: `Copy`
//! stretches copies and leaves the objects, and `Rigid` moves each object without stretching it.
//! After a typed factor, `XAxis`, `YAxis` or `ZAxis` gives the direction along the construction
//! plane's own axes (measured in Rhino 8, 14 December).
//! With `Copy`, each direction or second reference point makes a copy of the objects as they were;
//! Enter ends the copies once one is made, and Escape keeps the copies made (measured in Rhino 8,
//! 14 December).

use super::stretch::{
    Options, moved_rigidly, opo_stretched, put, request, stretch_point, stretch_report,
};
use crate::commands::{
    ask_objects, bodies_of, curves_of, guide, instances_of, objects_or_selection, opened,
    result_bodies, unexpected,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, KernelError, Point, cross, dot, sub, unit};

/// Smallest size change treated as real.
const SMALLEST_FACTOR: f64 = 1e-9;
/// Where this command's remembered options are kept in the document.
const PREFIX: &str = "scale1d";
/// The words that give the direction after a typed factor: the construction plane's X and Y,
/// and straight out of it.
const AXES: [&str; 3] = ["XAxis", "YAxis", "ZAxis"];

/// The running command.
#[derive(Default)]
pub struct Scale1D {
    ids: Option<Vec<u64>>,
    origin: Option<Point>,
    first: Option<Point>,
    typed: Option<f64>,
    /// Whether parts picked with Ctrl+Shift, or control points, are stretched rather than objects.
    parts: bool,
    /// The copies placed so far with `Copy`, each from the objects as they were.
    placed: usize,
    /// The message that ends the command, from the last stretch made.
    report: Option<Message>,
}

fn reach(origin: Point, p: Point) -> f64 {
    let offset = sub(p, origin);
    dot(offset, offset).sqrt()
}

/// A point one unit from `origin` along the axis `word` names, if it names one.
fn along_axis(doc: &Document, origin: Point, word: &str) -> Option<Point> {
    let [x, y] = doc.work_plane();
    let axis = [x, y, cross(x, y)][AXES.iter().position(|a| *a == word)?];
    Some(std::array::from_fn(|i| origin[i] + axis[i]))
}

/// Whether object `id` is a door, window, slab or beam, which a stretch leaves as it is.
fn fixed_architecture(doc: &Document, id: u64) -> bool {
    doc.state().objects.iter().any(|object| {
        object.id == id
            && matches!(&object.shape, Shape::Opo(opo) if !opo.opo_type.starts_with("IfcWall"))
    })
}

/// The end of the command, with the message of what was scaled.
fn done(doc: &Document, ids: &[u64]) -> Step {
    let left = ids
        .iter()
        .filter(|id| fixed_architecture(doc, **id))
        .count();
    if left > 0 {
        return Step::Done(Some(Message::with(
            "done.scale_skipped",
            vec![(ids.len() - left).to_string(), left.to_string()],
        )));
    }
    Step::Done(Some(Message::with(
        "done.scale",
        vec![ids.len().to_string()],
    )))
}

/// Each object with picked parts, those parts stretched along `axis` from `origin` by `factor`.
fn parts_stretched(
    doc: &Document,
    origin: Point,
    axis: Point,
    factor: f64,
) -> Result<Vec<(u64, Shape)>, KernelError> {
    doc.picked_parts_reshaped(|p| stretch_point(p, origin, &[(axis, factor)]))
}

fn stretched(
    doc: &Document,
    ids: &[u64],
    origin: Point,
    axis: Point,
    factor: f64,
) -> Result<Vec<(u64, Shape)>, KernelError> {
    let mut made = Vec::new();
    for (id, curve) in curves_of(doc, ids) {
        made.push((id, Shape::Curve(curve.stretched(origin, axis, factor)?)));
    }
    // Solids and surfaces stretch too, as in Rhino (#507).
    for (id, body) in bodies_of(doc, ids) {
        made.push((id, Shape::Body(body.stretched(origin, axis, factor)?)));
    }
    // A wall's path stretches with the points; its height stretches only for a vertical stretch,
    // and its thickness, which belongs to its type, stays. A door, window, slab or beam is left as
    // it is, as Scale leaves it.
    let vertical = axis[2].abs() > 0.999;
    for object in doc.state().objects.iter().filter(|o| ids.contains(&o.id)) {
        let Shape::Opo(opo) = &object.shape else {
            continue;
        };
        if !opo.opo_type.starts_with("IfcWall") {
            continue;
        }
        let mut wall = opo.clone();
        if let Some(path) = wall.inputs.get_mut(curva_document::opo::PATH) {
            for p in path.iter_mut() {
                *p = stretch_point(*p, origin, &[(axis, factor)]);
            }
        }
        if vertical
            && let Some(height) = wall
                .values
                .get("unconnected_height")
                .and_then(|value| value.as_f64())
        {
            wall.values
                .insert("unconnected_height".to_owned(), (height * factor).into());
        }
        let wall = curva_document::keep_storey_height(&object.shape, Shape::Opo(wall));
        made.push((object.id, wall));
    }
    // Blocks stretch too, their placement taking the stretch.
    let stretch = curva_document::blocks::stretched_by(origin, axis, factor);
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
    // Walls stretch with their paths, and their heights only where the direction is vertical.
    made.extend(opo_stretched(doc, ids, origin, &[(axis, factor)]));
    Ok(made)
}

impl Scale1D {
    /// The direction and factor for a second point, as far as they are known.
    fn plan(&self, origin: Point, second: Point) -> Option<(Point, f64)> {
        let factor_ok = |factor: f64| factor.is_finite() && factor >= SMALLEST_FACTOR;
        if let Some(factor) = self.typed {
            return Some((unit(sub(second, origin))?, factor)).filter(|(_, f)| factor_ok(*f));
        }
        let first = self.first?;
        let factor = reach(origin, second) / reach(origin, first);
        Some((unit(sub(first, origin))?, factor)).filter(|(_, f)| factor_ok(*f))
    }

    /// The question now due: the origin, the factor, the direction or the second point, with the
    /// options as they stand.
    fn ask(&self, doc: &Document) -> Step {
        let options = Options::read(doc, PREFIX);
        // With Copy, after a copy the direction or second point comes again, and Enter ends it.
        let again = self.placed > 0;
        let (key, kind, preview) = match (self.origin, self.first, self.typed) {
            (None, _, _) => ("prompt.stretch.origin", Kind::Point, Vec::new()),
            (Some(origin), None, None) => {
                ("prompt.stretch.factor", Kind::PointOrNumber, vec![origin])
            }
            (Some(origin), None, Some(_)) if again => {
                ("prompt.stretch.direction.again", Kind::Point, vec![origin])
            }
            (Some(origin), None, Some(_)) => {
                ("prompt.stretch.direction", Kind::Point, vec![origin])
            }
            (Some(origin), Some(_), _) if again => {
                ("prompt.stretch.second.again", Kind::Point, vec![origin])
            }
            (Some(origin), Some(_), _) => ("prompt.stretch.second", Kind::Point, vec![origin]),
        };
        let mut request = request(key, kind, preview, options, false);
        if self.typed.is_some() {
            request.options.extend(AXES);
        }
        Step::Ask(Request {
            allow_empty: again,
            ..request
        })
    }

    /// What the stretch makes of the objects `ids`: moved with `Rigid`, else stretched, as parts or
    /// as whole objects.
    fn made(
        &self,
        doc: &Document,
        ids: &[u64],
        origin: Point,
        axis: Point,
        factor: f64,
        options: Options,
    ) -> Result<Vec<(u64, Shape)>, KernelError> {
        // Hidden objects and those on locked layers never move.
        let (ids, _) = super::support::movable(doc, ids);
        let ids = ids.as_slice();
        if options.rigid {
            return Ok(moved_rigidly(doc, ids, |p| {
                stretch_point(p, origin, &[(axis, factor)])
            }));
        }
        if self.parts {
            parts_stretched(doc, origin, axis, factor)
        } else {
            stretched(doc, ids, origin, axis, factor)
        }
    }
}

impl Command for Scale1D {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            // Parts picked with Ctrl+Shift, and control points, stretch instead of objects, as in Rhino.
            if answer.is_none() && doc.selection().is_empty() && doc.has_picked_parts() {
                self.ids = Some(doc.picked_part_owners());
                self.parts = true;
                return self.ask(doc);
            }
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.scale.objects");
            };
            self.ids = Some(chosen);
            return self.ask(doc);
        };
        // An axis named after a typed factor is a direction, as a point on it would be.
        let answer = match (answer, self.origin, self.typed) {
            (Some(Answer::Option(word)), Some(origin), Some(_)) => along_axis(doc, origin, word)
                .map_or(Some(Answer::Option(word)), |at| Some(Answer::Point(at))),
            (answer, ..) => answer,
        };
        if let Some(Answer::Option(word)) = answer {
            Options::toggle(doc, PREFIX, word);
            return self.ask(doc);
        }
        let Some(origin) = self.origin else {
            let Some(Answer::Point(origin)) = answer else {
                return unexpected();
            };
            self.origin = Some(origin);
            return self.ask(doc);
        };
        match (self.first, self.typed, answer) {
            (None, None, Some(Answer::Number(factor))) => {
                self.typed = Some(factor);
                self.ask(doc)
            }
            (None, None, Some(Answer::Point(first))) => {
                self.first = Some(first);
                self.ask(doc)
            }
            (_, _, Some(Answer::Empty)) if self.placed > 0 => done(doc, &ids),
            (_, _, Some(Answer::Point(second))) => {
                let Some((axis, factor)) = self.plan(origin, second) else {
                    return Step::Failed(Message::new("error.bad_factor"));
                };
                let options = Options::read(doc, PREFIX);
                match self.made(doc, &ids, origin, axis, factor, options) {
                    Ok(made) => {
                        let report = stretch_report(&ids, &made);
                        self.report = Some(report.clone());
                        put(doc, made, options.copy);
                        if !options.copy {
                            return done(doc, &ids);
                        }
                        self.placed += 1;
                        self.ask(doc)
                    }
                    Err(error) => crate::commands::geometry_failed(&error),
                }
            }
            _ => unexpected(),
        }
    }

    fn keeps_on_cancel(&self) -> bool {
        self.placed > 0
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(ids), Some(origin), Some(cursor)) = (&self.ids, self.origin, live.cursor) else {
            return Vec::new();
        };
        let mut shown = guide(origin, cursor);
        let options = Options::read(doc, PREFIX);
        if let Some((axis, factor)) = self.plan(origin, cursor)
            && let Ok(made) = self.made(doc, ids, origin, axis, factor, options)
        {
            let shapes: Vec<Shape> = made.into_iter().map(|(_, shape)| shape).collect();
            shown.extend(opened(doc, &shapes).iter().flat_map(Shape::outlines));
        }
        shown
    }

    fn preview_bodies(&self, doc: &Document, live: &Live) -> Vec<curva_kernel::Body> {
        let (Some(ids), Some(origin), Some(cursor)) = (&self.ids, self.origin, live.cursor) else {
            return Vec::new();
        };
        let options = Options::read(doc, PREFIX);
        self.plan(origin, cursor)
            .and_then(|(axis, factor)| self.made(doc, ids, origin, axis, factor, options).ok())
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
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_kernel::{Curve, Point};
    use serde_json::json;

    fn selected_diagonal() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 2.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    fn ends(doc: &Document) -> Vec<Point> {
        doc.state().objects[0].curve().unwrap().sample().unwrap()
    }

    /// A wall stretched along its path by 2 from the origin: its path doubles in length, and its
    /// height and thickness stay (a horizontal stretch never changes the height).
    #[test]
    fn a_wall_stretched_along_its_path_keeps_its_height() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        doc.select(&[wall]);
        let height = doc.opo_object(wall).unwrap().values["unconnected_height"].as_f64();
        run(&mut doc, &["scale1d", "0,0", "2", "9,0"]);
        let opo = doc.opo_object(wall).unwrap();
        let path = &opo.inputs[curva_document::opo::PATH];
        assert!((path.last().unwrap()[0] - 10000.0).abs() < 1e-6, "{path:?}");
        assert_eq!(opo.values["unconnected_height"].as_f64(), height);
    }

    #[test]
    fn a_solid_stretches_too_as_in_rhino() {
        let mut doc = Document::default();
        let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale1d", "0,0", "2", "9,0"]);
        let (low, high) = doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!((high[0] - low[0] - 2.0).abs() < 1e-6, "{low:?} {high:?}");
        assert!((high[1] - low[1] - 1.0).abs() < 1e-6, "{low:?} {high:?}");
    }

    /// The first and last point of each object.
    fn spans(doc: &Document) -> Vec<(Point, Point)> {
        doc.state()
            .objects
            .iter()
            .map(|object| {
                let points = object.curve().unwrap().sample().unwrap();
                (points[0], *points.last().unwrap())
            })
            .collect()
    }

    /// As Rhino 8 does (measured): with Copy, each direction makes a copy of the objects as they
    /// were, the typed factor kept, and Enter ends the copies.
    #[test]
    fn copy_repeats_each_direction_from_the_original_until_enter() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "copy", "2", "9,0", "0,9", ""]);
        let spans = spans(&doc);
        assert_eq!(spans.len(), 3, "{spans:?}");
        for wanted in [
            ([2.0, 1.0, 0.0], [4.0, 2.0, 0.0]),
            ([1.0, 2.0, 0.0], [2.0, 4.0, 0.0]),
        ] {
            assert!(spans.contains(&wanted), "{wanted:?} not in {spans:?}");
        }
    }

    /// As Rhino 8 does (measured): after a pair, later second points stretch from the same first
    /// reference point; Escape keeps the copies made, and one undo takes them all back.
    #[test]
    fn second_points_repeat_from_the_first_and_escape_keeps_them() {
        let mut doc = selected_diagonal();
        let mut processor = run(&mut doc, &["scale1d", "0,0", "copy", "1,0", "2,0", "3,0"]);
        processor.cancel(&mut doc);
        let spans = spans(&doc);
        assert_eq!(spans.len(), 3, "{spans:?}");
        for wanted in [
            ([2.0, 1.0, 0.0], [4.0, 2.0, 0.0]),
            ([3.0, 1.0, 0.0], [6.0, 2.0, 0.0]),
        ] {
            assert!(spans.contains(&wanted), "{wanted:?} not in {spans:?}");
        }
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn a_typed_factor_then_a_direction_stretches_that_way_only() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "2", "9,0"]);
        assert_eq!(ends(&doc), [[2.0, 1.0, 0.0], [4.0, 2.0, 0.0]]);
    }

    /// As Rhino 8 does (measured): the axes are the construction plane's.
    #[test]
    fn a_typed_factor_then_an_axis_stretches_along_the_construction_plane() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "2", "XAxis"]);
        assert_eq!(ends(&doc), [[2.0, 1.0, 0.0], [4.0, 2.0, 0.0]]);
        // On a plane turned a quarter turn, its X is the world's Y.
        let mut doc = selected_diagonal();
        doc.set_work_plane([[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]]);
        run(&mut doc, &["scale1d", "0,0", "2", "XAxis"]);
        assert_eq!(ends(&doc), [[1.0, 2.0, 0.0], [2.0, 4.0, 0.0]]);
    }

    #[test]
    fn two_reference_points_give_the_direction_and_ratio() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "0,1", "0,3"]);
        assert_eq!(ends(&doc), [[1.0, 3.0, 0.0], [2.0, 6.0, 0.0]]);
    }

    #[test]
    fn a_circle_becomes_an_ellipse() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scale1d", "0,0", "3", "1,0"]);
        for point in ends(&doc) {
            let value = (point[0] / 6.0).powi(2) + (point[1] / 2.0).powi(2);
            assert!((value - 1.0).abs() < 1e-6, "{point:?}");
        }
    }

    #[test]
    fn a_bad_factor_changes_nothing() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "-2", "9,0"]);
        assert_eq!(ends(&doc)[0], [1.0, 1.0, 0.0]);
    }

    #[test]
    fn it_is_one_undo_step() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "2", "9,0", "undo"]);
        assert_eq!(ends(&doc)[0], [1.0, 1.0, 0.0]);
    }

    #[test]
    fn rigid_moves_the_line_by_how_far_its_middle_goes() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "rigid", "2", "9,0"]);
        assert_eq!(ends(&doc), [[2.5, 1.0, 0.0], [3.5, 2.0, 0.0]]);
    }

    /// A wall from (0, 0) to (5000, 0), 3 m high, stretched 2x along X: its path ends at 10000,
    /// and as the stretch is in plan its height stays, its layers too (they are not in the values).
    #[test]
    fn a_wall_stretches_along_x_and_keeps_its_height() {
        let mut doc = Document::default();
        let id = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]])
                .with_value("unconnected_height", json!(3.0)),
        );
        doc.select(&[id]);
        run(&mut doc, &["scale1d", "0,0", "2", "XAxis"]);
        let wall = doc.opo_object(id).unwrap();
        assert_eq!(wall.inputs[PATH], [[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]]);
        assert_eq!(wall.values["unconnected_height"], json!(3.0));
    }

    /// A door 2 m along a wall from (0, 0) to (5000, 0), with its 900 wide size: stretched 2x along
    /// X with the wall, the door moves to 4000 along it (the same fraction of the wall's length)
    /// and keeps its size.
    #[test]
    fn a_door_keeps_its_size_and_its_place_on_a_stretched_wall() {
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]])
                .with_value("unconnected_height", json!(3.0)),
        );
        let door = doc.add_opo(
            OpoObject::new("IfcDoor")
                .hosted(Host::new(wall, 2000.0))
                .with_value("width", json!(900.0)),
        );
        doc.select(&[wall]);
        run(&mut doc, &["scale1d", "0,0", "2", "XAxis"]);
        let hosted = doc.opo_object(door).unwrap();
        assert_eq!(hosted.host.unwrap().distance, 4000.0);
        assert_eq!(hosted.values["width"], json!(900.0));
    }

    #[test]
    fn copy_leaves_the_original_and_stretches_the_copy() {
        let mut doc = selected_diagonal();
        run(&mut doc, &["scale1d", "0,0", "copy", "2", "9,0"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(ends(&doc), [[1.0, 1.0, 0.0], [2.0, 2.0, 0.0]]);
        assert_eq!(
            doc.state().objects[1].curve().unwrap().sample().unwrap(),
            [[2.0, 1.0, 0.0], [4.0, 2.0, 0.0]]
        );
    }
}
