//! `Dir`: shows which way curves run and which way surfaces face with arrows, and flips the
//! curves clicked, as in Rhino; `Flip` flips them all and turns the surfaces over (#768).

use crate::commands::{
    ask_objects, bodies_of, curves_of, objects_or_selection, plane_normal, unexpected,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Curve, Point, cross, gap, sub, unit};

/// How far from a curve a picked point may be, in millimetres, to mean that curve.
const ON_CURVE: f64 = 1e-3;
/// Where along each curve an arrow sits, as fractions of its length.
const ARROW_PLACES: [f64; 3] = [0.25, 0.5, 0.75];
/// An arrow's length as a fraction of its curve's length, so arrows suit any size of curve.
const ARROW_SHARE: f64 = 0.08;
const FLIP: &str = "Flip";

/// The running command.
#[derive(Default)]
pub struct Dir {
    ids: Option<Vec<u64>>,
    flipped: usize,
    unturned: usize,
}

fn plus(p: Point, direction: Point, amount: f64) -> Point {
    [0, 1, 2].map(|k| p[k] + direction[k] * amount)
}

/// Arrows along a curve pointing the way it runs: a shaft along the curve and two barbs.
fn arrows(curve: &Curve, normal: Point) -> Vec<Curve> {
    let Ok(path) = curve.sample() else {
        return Vec::new();
    };
    let lengths: Vec<f64> = path.windows(2).map(|pair| gap(pair[0], pair[1])).collect();
    let total: f64 = lengths.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let size = total * ARROW_SHARE;
    let mut made = Vec::new();
    for share in ARROW_PLACES {
        let mut left = total * share;
        for (index, length) in lengths.iter().enumerate() {
            if left > *length {
                left -= length;
                continue;
            }
            let Some(along) = unit(sub(path[index + 1], path[index])) else {
                break;
            };
            let tip = plus(path[index], along, left);
            // The barbs lie in the drawing plane, or across the curve if it runs straight out of it.
            let side = unit(cross(normal, along))
                .or_else(|| unit(cross([1.0, 0.0, 0.0], along)))
                .or_else(|| unit(cross([0.0, 1.0, 0.0], along)))
                .unwrap_or([0.0, 0.0, 1.0]);
            let back = plus(tip, along, -size);
            made.extend(Curve::line(back, tip));
            for sign in [1.0, -1.0] {
                let barb = plus(plus(tip, along, -size * 0.4), side, sign * size * 0.25);
                made.extend(Curve::line(barb, tip));
            }
            break;
        }
    }
    made
}

/// An arrow out of each face of a surface or solid along its normal, from a point on the face:
/// which way it faces, as Rhino's Dir shows it.
fn normal_arrows(body: &Body) -> Vec<Curve> {
    let (Ok(mesh), Ok((low, high))) = (body.mesh(), body.bounds()) else {
        return Vec::new();
    };
    let size = gap(low, high) * ARROW_SHARE;
    let faces = mesh
        .triangle_faces
        .iter()
        .copied()
        .max()
        .map_or(0, |n| n + 1);
    let mut made = Vec::new();
    for face in 0..faces {
        let on_face: Vec<&[u32; 3]> = mesh
            .triangles
            .iter()
            .zip(&mesh.triangle_faces)
            .filter(|(_, f)| **f == face)
            .map(|(t, _)| t)
            .collect();
        let Some(triangle) = on_face.get(on_face.len() / 2) else {
            continue;
        };
        let corner = |i: usize| mesh.positions[triangle[i] as usize];
        let at: Point = std::array::from_fn(|k| (corner(0)[k] + corner(1)[k] + corner(2)[k]) / 3.0);
        let Ok(normal) = body.face_normal_near(face, at) else {
            continue;
        };
        let Some(normal) = unit(normal) else {
            continue;
        };
        let tip = plus(at, normal, size);
        let side = unit(cross(normal, [1.0, 0.0, 0.0]))
            .or_else(|| unit(cross(normal, [0.0, 1.0, 0.0])))
            .unwrap_or([0.0, 0.0, 1.0]);
        made.extend(Curve::line(at, tip));
        for sign in [1.0, -1.0] {
            let barb = plus(plus(tip, normal, -size * 0.4), side, sign * size * 0.25);
            made.extend(Curve::line(barb, tip));
        }
    }
    made
}

/// Reverses every chosen curve and turns every chosen surface over (a closed solid can't be);
/// returns how many changed, and how many could not be turned over and were left unchanged.
fn flip_all(doc: &mut Document, ids: &[u64]) -> (usize, usize) {
    let mut flipped = 0;
    let mut unturned = 0;
    for (id, curve) in curves_of(doc, ids) {
        doc.replace(id, curve.reversed());
        flipped += 1;
    }
    for (id, body) in bodies_of(doc, ids) {
        match body.turned_over() {
            Ok(turned) => {
                doc.replace_shape(id, Shape::Body(turned));
                flipped += 1;
            }
            Err(_) => unturned += 1,
        }
    }
    (flipped, unturned)
}

fn ask_click(flipped: bool) -> Step {
    Step::Ask(Request {
        prompt: Message::new(if flipped {
            "prompt.dir.flipped"
        } else {
            "prompt.dir.click"
        }),
        allow_empty: true,
        options: vec![FLIP],
        ..Request::new("prompt.dir.click", Kind::PickPart)
    })
}

impl Command for Dir {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.dir.objects");
            };
            self.ids = Some(chosen);
            return ask_click(false);
        };
        match answer {
            Some(Answer::Empty) if self.unturned > 0 => Step::Done(Some(Message::with(
                "done.dir_unturned",
                vec![self.flipped.to_string(), self.unturned.to_string()],
            ))),
            Some(Answer::Empty) => Step::Done(Some(Message::with(
                "done.dir",
                vec![self.flipped.to_string()],
            ))),
            Some(Answer::Option(_)) => {
                let (flipped, unturned) = flip_all(doc, &ids);
                self.flipped += flipped;
                self.unturned += unturned;
                ask_click(true)
            }
            Some(Answer::Number(_)) => ask_click(false),
            Some(Answer::Point(at)) => {
                let hit = curves_of(doc, &ids).into_iter().find(|(_, curve)| {
                    curve
                        .closest_point(at)
                        .is_ok_and(|p| gap(p, at) <= ON_CURVE)
                });
                match hit {
                    Some((id, curve)) => {
                        doc.replace(id, curve.reversed());
                        self.flipped += 1;
                        ask_click(true)
                    }
                    None => ask_click(false),
                }
            }
            _ => unexpected(),
        }
    }

    fn preview(&self, doc: &Document, _live: &Live) -> Vec<Curve> {
        let Some(ids) = &self.ids else {
            return Vec::new();
        };
        let normal = plane_normal(doc);
        let mut shown: Vec<Curve> = curves_of(doc, ids)
            .iter()
            .flat_map(|(_, curve)| arrows(curve, normal))
            .collect();
        for (_, body) in bodies_of(doc, ids) {
            shown.extend(normal_arrows(&body));
        }
        shown
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Curve, gap};

    fn two_lines() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let a = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([0.0, 5.0, 0.0], [10.0, 5.0, 0.0]).unwrap());
        doc.select(&[a, b]);
        (doc, a, b)
    }

    fn start_of(doc: &Document, id: u64) -> [f64; 3] {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.curve().unwrap().sample().unwrap()[0]
    }

    #[test]
    fn arrows_point_the_way_each_curve_runs() {
        let (mut doc, ..) = two_lines();
        let processor = run(&mut doc, &["dir"]);
        let shown = processor.preview(&doc, None, "");
        assert_eq!(shown.len(), 18);
        // Each arrow's shaft ends at its tip, further along +X than where it starts.
        let shaft = shown[0].sample().unwrap();
        assert!(shaft[1][0] > shaft[0][0]);
        assert!(gap(shaft[1], [2.5, 0.0, 0.0]) < 1e-9);
    }

    #[test]
    fn clicking_a_curve_flips_only_that_one() {
        let (mut doc, a, b) = two_lines();
        let mut processor = run(&mut doc, &["dir"]);
        processor.click(&mut doc, [4.0, 5.0, 0.0]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        assert_eq!(start_of(&doc, a), [0.0; 3]);
        assert_eq!(start_of(&doc, b), [10.0, 5.0, 0.0]);
        processor.submit(&mut doc, "undo");
        assert_eq!(start_of(&doc, b), [0.0, 5.0, 0.0]);
    }

    #[test]
    fn flip_reverses_them_all() {
        let (mut doc, a, b) = two_lines();
        run(&mut doc, &["dir", "f", ""]);
        assert_eq!(start_of(&doc, a), [10.0, 0.0, 0.0]);
        assert_eq!(start_of(&doc, b), [10.0, 5.0, 0.0]);
    }

    #[test]
    fn a_surface_shows_its_normal_and_flip_turns_it_over_as_in_rhino() {
        let mut doc = Document::default();
        let plane = curva_kernel::Body::ruled(
            &Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap(),
            &Curve::line([0.0, 10.0, 0.0], [10.0, 10.0, 0.0]).unwrap(),
            false,
        )
        .unwrap();
        let up = plane.face_normal_near(0, [5.0, 5.0, 0.0]).unwrap()[2];
        let id = doc.add_body(plane);
        doc.select(&[id]);
        let mut processor = run(&mut doc, &["dir"]);
        // One arrow along the plane's normal: a shaft and two barbs.
        let shown = processor.preview(&doc, None, "");
        assert_eq!(shown.len(), 3);
        let shaft = shown[0].sample().unwrap();
        assert!((shaft[1][2] - shaft[0][2]) * up > 0.0, "{shaft:?}");
        processor.submit(&mut doc, "Flip");
        processor.submit(&mut doc, "");
        let body = doc.state().objects[0].shape.body().unwrap();
        let now = body.face_normal_near(0, [5.0, 5.0, 0.0]).unwrap()[2];
        assert!(up * now < 0.0, "{up} {now}");
    }
}
