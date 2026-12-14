//! `ScaleNU`: resizes objects by a different factor along each axis of the construction plane, or
//! of the world with `WorldCoordinates`, about a base point, as in Rhino. Enter keeps a factor at
//! 1. Options `Copy`, `WorldCoordinates` and `Rigid`.

use super::stretch::{Options, moved_rigidly, put, request, stretch_point};
use crate::commands::{ask_objects, geometry_failed, objects_or_selection, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, KernelError, Point, cross};

/// Smallest size change treated as real.
const SMALLEST_FACTOR: f64 = 1e-9;
/// Where this command's remembered options are kept in the document.
const PREFIX: &str = "scalenu";
const PROMPTS: [&str; 3] = ["prompt.scalenu.x", "prompt.scalenu.y", "prompt.scalenu.z"];

/// The running command.
#[derive(Default)]
pub struct ScaleNu {
    ids: Option<Vec<u64>>,
    origin: Option<Point>,
    /// The factors given so far, X first.
    factors: Vec<f64>,
}

/// The three directions the factors act along: the construction plane's X, its Y and straight out
/// of it, or with `WorldCoordinates` the world's three.
fn axes(doc: &Document, world: bool) -> [Point; 3] {
    if world {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let [x, y] = doc.work_plane();
    [x, y, cross(x, y)]
}

/// Each direction paired with the factor given for it so far.
fn along(axes: &[Point; 3], factors: &[f64]) -> Vec<(Point, f64)> {
    axes.iter().copied().zip(factors.iter().copied()).collect()
}

fn stretched_curve(
    curve: &Curve,
    origin: Point,
    axes: &[Point; 3],
    factors: &[f64],
) -> Result<Curve, KernelError> {
    let mut made = curve.clone();
    for (axis, factor) in axes.iter().zip(factors) {
        if (factor - 1.0).abs() > f64::EPSILON {
            made = made.stretched(origin, *axis, *factor)?;
        }
    }
    Ok(made)
}

fn stretched_shape(
    shape: &Shape,
    origin: Point,
    axes: &[Point; 3],
    factors: &[f64],
) -> Result<Shape, KernelError> {
    match shape {
        Shape::Curve(curve) => Ok(Shape::Curve(stretched_curve(curve, origin, axes, factors)?)),
        Shape::Body(body) => {
            let mut made = body.clone();
            for (axis, factor) in axes.iter().zip(factors) {
                if (factor - 1.0).abs() > f64::EPSILON {
                    made = made.stretched(origin, *axis, *factor)?;
                }
            }
            Ok(Shape::Body(made))
        }
        Shape::Instance(_)
        | Shape::Opo(_)
        | Shape::Annotation(_)
        | Shape::Mesh(_)
        | Shape::SubD(_) => {
            // The stretch as one affine map, placed on the instance, the text, the mesh or the
            // SubD's cage.
            let stretch = |v: Point| -> Point {
                let mut p = v;
                for (axis, factor) in axes.iter().zip(factors) {
                    let along = curva_kernel::dot(p, *axis) * (factor - 1.0);
                    p = std::array::from_fn(|k| p[k] + axis[k] * along);
                }
                p
            };
            let image = |v: Point| -> [f64; 4] {
                let p = stretch(v);
                [p[0], p[1], p[2], 0.0]
            };
            let moved = stretch(origin);
            let map = [
                image([1.0, 0.0, 0.0]),
                image([0.0, 1.0, 0.0]),
                image([0.0, 0.0, 1.0]),
                [
                    origin[0] - moved[0],
                    origin[1] - moved[1],
                    origin[2] - moved[2],
                    1.0,
                ],
            ];
            curva_document::blocks::shape_placed(shape, &map)
                .ok_or_else(|| KernelError("could not stretch the block".to_owned()))
        }
    }
}

impl ScaleNu {
    /// The question now due: the origin, or the factor along the next direction, with the options
    /// as they stand.
    fn ask(&self, doc: &Document) -> Step {
        let options = Options::read(doc, PREFIX);
        if self.origin.is_none() {
            return Step::Ask(request(
                "prompt.scalenu.origin",
                Kind::Point,
                Vec::new(),
                options,
                true,
            ));
        }
        let key = PROMPTS[self.factors.len()];
        Step::Ask(Request {
            allow_empty: true,
            ..request(key, Kind::Number, Vec::new(), options, true)
        })
    }

    fn finish(&self, doc: &mut Document) -> Step {
        let (Some(ids), Some(origin)) = (&self.ids, self.origin) else {
            return unexpected();
        };
        let options = Options::read(doc, PREFIX);
        let axes = axes(doc, options.world);
        let made = if options.rigid {
            let pairs = along(&axes, &self.factors);
            moved_rigidly(doc, ids, |p| stretch_point(p, origin, &pairs))
        } else {
            let mut made = Vec::new();
            for object in doc.state().objects.iter().filter(|o| ids.contains(&o.id)) {
                match stretched_shape(&object.shape, origin, &axes, &self.factors) {
                    Ok(shape) => made.push((object.id, shape)),
                    Err(error) => return geometry_failed(&error),
                }
            }
            made
        };
        put(doc, made, options.copy);
        Step::Done(Some(Message::with(
            "done.scale",
            vec![ids.len().to_string()],
        )))
    }
}

impl Command for ScaleNu {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.ids.is_none() {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.scale.objects");
            };
            self.ids = Some(chosen);
            return self.ask(doc);
        }
        if let Some(Answer::Option(word)) = answer {
            Options::toggle(doc, PREFIX, word);
            return self.ask(doc);
        }
        if self.origin.is_none() {
            let Some(Answer::Point(origin)) = answer else {
                return unexpected();
            };
            self.origin = Some(origin);
            return self.ask(doc);
        }
        match answer {
            Some(Answer::Empty) => self.factors.push(1.0),
            Some(Answer::Number(factor)) if factor.is_finite() && factor >= SMALLEST_FACTOR => {
                self.factors.push(factor);
            }
            Some(Answer::Number(_)) => return Step::Failed(Message::new("error.bad_factor")),
            _ => return unexpected(),
        }
        if self.factors.len() < 3 {
            self.ask(doc)
        } else {
            self.finish(doc)
        }
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(ids), Some(origin)) = (&self.ids, self.origin) else {
            return Vec::new();
        };
        let mut factors = self.factors.clone();
        if let Some(typed) = live
            .number
            .filter(|f| f.is_finite() && *f >= SMALLEST_FACTOR)
        {
            factors.push(typed);
        }
        let options = Options::read(doc, PREFIX);
        let axes = axes(doc, options.world);
        if options.rigid {
            let pairs = along(&axes, &factors);
            let shapes: Vec<Shape> = moved_rigidly(doc, ids, |p| stretch_point(p, origin, &pairs))
                .into_iter()
                .take(crate::commands::MOST_PREVIEW_OBJECTS)
                .map(|(_, shape)| shape)
                .collect();
            return shapes.iter().flat_map(Shape::outlines).collect();
        }
        doc.state()
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .take(crate::commands::MOST_PREVIEW_OBJECTS)
            .flat_map(|o| o.shape.outlines())
            .filter_map(|curve| stretched_curve(&curve, origin, &axes, &factors).ok())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    #[test]
    fn a_cube_becomes_a_box_of_the_three_factors() {
        let mut doc = Document::default();
        let id = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap());
        doc.select(&[id]);
        let before = doc.undo_mark();
        run(&mut doc, &["scalenu", "0,0,0", "2", "1", "3"]);
        let body = doc.state().objects[0].shape.body().unwrap().clone();
        assert_eq!(doc.state().objects[0].id, id);
        assert!((body.volume().unwrap() - 6.0).abs() < 1e-6);
        let corners: Vec<[f64; 3]> = doc.state().objects[0]
            .shape
            .outlines()
            .iter()
            .flat_map(|edge| edge.sample().unwrap())
            .collect();
        let size: Vec<f64> = (0..3)
            .map(|i| {
                let values = corners.iter().map(|p| p[i]);
                values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
            })
            .collect();
        assert!(
            (size[0] - 2.0).abs() < 1e-6
                && (size[1] - 1.0).abs() < 1e-6
                && (size[2] - 3.0).abs() < 1e-6,
            "{size:?}"
        );
        assert_eq!(doc.undo_mark(), before + 1);
    }

    #[test]
    fn enter_keeps_a_factor_at_one_and_copy_keeps_the_original() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scalenu", "0,0", "copy", "3", "", ""]);
        assert_eq!(doc.state().objects.len(), 2);
        let points = doc.state().objects[1].curve().unwrap().sample().unwrap();
        assert_eq!(points, [[3.0, 1.0, 0.0], [6.0, 1.0, 0.0]]);
    }

    #[test]
    fn a_mesh_and_a_subd_stretch_as_the_factors_say() {
        use curva_document::Shape;
        use curva_mesh::{Frame, Mesh, SubD};
        let mut doc = Document::default();
        let mesh = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [1.0; 3],
            [1, 1, 1],
        )));
        let subd = doc.add_shape(Shape::SubD(SubD::subd_box(
            &Frame::world(),
            [1.0; 3],
            [1, 1, 1],
        )));
        doc.select(&[mesh, subd]);
        run(&mut doc, &["scalenu", "0,0,0", "2", "1", "3"]);
        let state = doc.state();
        let (low, high) = state.objects[0].shape.mesh().unwrap().bounds().unwrap();
        assert_eq!((low, high), ([0.0; 3], [2.0, 1.0, 3.0]));
        let (low, high) = state.objects[1]
            .shape
            .subd()
            .unwrap()
            .cage_bounds()
            .unwrap();
        assert_eq!((low, high), ([0.0; 3], [2.0, 1.0, 3.0]));
    }

    #[test]
    fn rigid_moves_the_line_by_how_far_its_middle_goes_in_each_direction() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["scalenu", "0,0", "rigid", "2", "3", "1"]);
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points, [[2.5, 3.0, 0.0], [3.5, 3.0, 0.0]]);
    }

    #[test]
    fn world_coordinates_stretch_along_the_world_axes_not_the_plane() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([2.0, 3.0, 0.0], [4.0, 3.0, 0.0]).unwrap());
        doc.select(&[id]);
        doc.set_work_plane([[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
        run(
            &mut doc,
            &["scalenu", "0,0,0", "WorldCoordinates", "1", "2", "1"],
        );
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points, [[2.0, 6.0, 0.0], [4.0, 6.0, 0.0]]);
    }
}
