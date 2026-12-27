//! `ScaleNU`: resizes objects by a different factor along each axis of the construction plane, or
//! of the world with `WorldCoordinates`, about a base point, as in Rhino. Enter keeps a factor at
//! 1. Options: `Copy`, `WorldCoordinates` and `Rigid`.
//!
//! With `Copy`, each set of three factors makes a copy of the objects as they were; Enter at the X
//! factor ends the copies (measured in Rhino 8, 14 December).

use super::stretch::{
    Options, moved_rigidly, opo_stretched, put, request, stretch_placement, stretch_point,
    stretch_report, stretched_curve, stretched_shape,
};
use crate::commands::{ask_objects, geometry_failed, objects_or_selection, unexpected};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::opo::PATH;
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point, cross};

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
    /// The copies placed so far with `Copy`, each from the objects as they were.
    placed: usize,
    /// The message that ends the command, from the last scaling made.
    report: Option<Message>,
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
        let key = match self.factors.len() {
            0 if self.placed > 0 => "prompt.scalenu.x.again",
            count => PROMPTS[count],
        };
        Step::Ask(Request {
            allow_empty: true,
            ..request(key, Kind::Number, Vec::new(), options, true)
        })
    }

    /// Scales the objects by the three factors: with `Copy` the copy is placed and the factors
    /// are asked again; otherwise the command is done.
    fn finish(&mut self, doc: &mut Document) -> Step {
        let (Some(ids), Some(origin)) = (self.ids.clone(), self.origin) else {
            return unexpected();
        };
        let options = Options::read(doc, PREFIX);
        let axes = axes(doc, options.world);
        let made = if options.rigid {
            let pairs = along(&axes, &self.factors);
            moved_rigidly(doc, &ids, |p| stretch_point(p, origin, &pairs))
        } else {
            let mut made = Vec::new();
            for object in doc
                .state()
                .objects
                .iter()
                .filter(|o| ids.contains(&o.id) && !matches!(o.shape, Shape::Opo(_)))
            {
                match stretched_shape(&object.shape, origin, &axes, &self.factors) {
                    Ok(shape) => made.push((object.id, shape)),
                    Err(error) => return geometry_failed(&error),
                }
            }
            // Walls stretch with their paths, and their doors and windows with them, as in
            // Scale 1D and 2D.
            made.extend(opo_stretched(
                doc,
                &ids,
                origin,
                &along(&axes, &self.factors),
            ));
            made
        };
        let report = stretch_report(&ids, &made);
        self.report = Some(report.clone());
        put(doc, made, options.copy);
        if !options.copy {
            return Step::Done(Some(report));
        }
        self.placed += 1;
        self.factors.clear();
        self.ask(doc)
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
        if matches!(answer, Some(Answer::Empty)) && self.factors.is_empty() && self.placed > 0 {
            // Enter at the X factor after copies were placed ends the command, as Rhino does.
            return Step::Done(self.report.clone());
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

    fn keeps_on_cancel(&self) -> bool {
        self.placed > 0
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
        let placement = stretch_placement(origin, &along(&axes, &factors));
        doc.state()
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .take(crate::commands::MOST_PREVIEW_OBJECTS)
            .flat_map(|o| -> Vec<Curve> {
                match &o.shape {
                    // A wall has no outline of its own in the document, so its stretched path
                    // stands for it in the preview.
                    Shape::Opo(opo) if opo.host.is_none() => opo
                        .stretched(&placement)
                        .inputs
                        .get(PATH)
                        .and_then(|path| Curve::polyline(path.clone(), false).ok())
                        .into_iter()
                        .collect(),
                    shape => shape
                        .outlines()
                        .iter()
                        .filter_map(|curve| stretched_curve(curve, origin, &axes, &factors).ok())
                        .collect(),
                }
            })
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

    /// As Rhino 8 does (measured): with Copy, each set of three factors makes a copy of the objects
    /// as they were, and Enter at the X factor ends the copies.
    #[test]
    fn copy_repeats_each_set_of_factors_from_the_original_until_enter() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(
            &mut doc,
            &["scalenu", "0,0", "copy", "2", "", "", "3", "", "", ""],
        );
        let ends: Vec<Vec<[f64; 3]>> = doc
            .state()
            .objects
            .iter()
            .map(|object| object.curve().unwrap().sample().unwrap())
            .collect();
        assert_eq!(ends.len(), 3, "{ends:?}");
        assert!(
            ends.contains(&vec![[1.0, 1.0, 0.0], [2.0, 1.0, 0.0]]),
            "{ends:?}"
        );
        assert!(
            ends.contains(&vec![[2.0, 1.0, 0.0], [4.0, 1.0, 0.0]]),
            "{ends:?}"
        );
        assert!(
            ends.contains(&vec![[3.0, 1.0, 0.0], [6.0, 1.0, 0.0]]),
            "{ends:?}"
        );
    }

    #[test]
    fn escape_keeps_the_copies_and_one_undo_takes_them_back() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 0.0]).unwrap());
        doc.select(&[id]);
        let mut processor = run(
            &mut doc,
            &["scalenu", "0,0", "copy", "2", "", "", "3", "", ""],
        );
        processor.cancel(&mut doc);
        assert_eq!(doc.state().objects.len(), 3);
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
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
    fn a_wall_stretches_with_its_path_as_scale_1d_does() {
        use curva_document::Shape;
        use curva_document::opo::PATH;
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "6000,0", ""]);
        let wall = doc.state().objects[0].id;
        doc.select(&[wall]);
        run(&mut doc, &["scalenu", "0,0,0", "2", "1", "1"]);
        let Shape::Opo(opo) = &doc.state().objects[0].shape else {
            panic!("the wall stays a wall");
        };
        let path = opo.inputs.get(PATH).expect("a wall has a path");
        assert_eq!(path.last().map(|p| p[0]), Some(12000.0), "{path:?}");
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
