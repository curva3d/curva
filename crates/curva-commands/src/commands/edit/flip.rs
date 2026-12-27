//! `Flip`: reverses the direction of curves and turns surfaces over, as Rhino 8 does (#768).

use crate::commands::{ask_objects, bodies_of, curves_of, objects_or_selection};
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct Flip;

impl Command for Flip {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return ask_objects("prompt.flip.objects");
        };
        let mut flipped = 0;
        // A wall is flipped by drawing its path the other way: its build-up swaps sides, and each
        // door in it keeps its place from the wall's new start.
        for wall in chosen.clone() {
            let Some(opo) = doc.opo_object(wall).cloned() else {
                continue;
            };
            if !opo.opo_type.starts_with("IfcWall") {
                continue;
            }
            let mut turned = opo.clone();
            let Some(path) = turned.inputs.get_mut(curva_document::opo::PATH) else {
                continue;
            };
            path.reverse();
            let length: f64 = path
                .windows(2)
                .map(|w| {
                    (0..3)
                        .map(|k| (w[1][k] - w[0][k]).powi(2))
                        .sum::<f64>()
                        .sqrt()
                })
                .sum();
            let openings: Vec<u64> = doc.hosted_by(wall);
            doc.replace_shape(wall, curva_document::Shape::Opo(turned));
            for door in openings {
                if let Some(mut moved) = doc.opo_object(door).cloned()
                    && let Some(host) = moved.host
                {
                    moved.host = Some(curva_document::opo::Host {
                        distance: length - host.distance,
                        ..host
                    });
                    doc.replace_shape(door, curva_document::Shape::Opo(moved));
                }
            }
            flipped += 1;
        }
        for (id, curve) in curves_of(doc, &chosen) {
            doc.replace(id, curve.reversed());
            flipped += 1;
        }
        // A surface turns over; a closed solid can't, and is left as it is.
        for (id, body) in bodies_of(doc, &chosen) {
            if let Ok(turned) = body.turned_over() {
                doc.replace_shape(id, curva_document::Shape::Body(turned));
                flipped += 1;
            }
        }
        Step::Done(Some(Message::with("done.flip", vec![flipped.to_string()])))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// A wall flipped is drawn the other way: its path starts where it ended, and a door 1000 from
    /// the old start is 4000 from the new one, so it stays in the same place on the wall.
    #[test]
    fn a_flipped_wall_turns_its_path_and_its_door_keeps_its_place() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        run(&mut doc, &["door", "1000,0"]);
        let door = doc.state().objects.last().unwrap().id;
        doc.select(&[wall]);
        run(&mut doc, &["flip"]);
        let opo = doc.opo_object(wall).unwrap();
        let path = &opo.inputs[curva_document::opo::PATH];
        assert!((path[0][0] - 5000.0).abs() < 1e-6, "{path:?}");
        let distance = doc.opo_object(door).unwrap().host.unwrap().distance;
        assert!((distance - 4000.0).abs() < 1e-6, "{distance}");
    }

    #[test]
    fn a_curve_runs_the_other_way_and_is_the_same_object() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["flip"]);
        assert_eq!(doc.state().objects[0].id, id);
        assert_eq!(
            doc.state().objects[0].curve().unwrap().sample().unwrap()[0],
            [1.0, 0.0, 0.0]
        );
    }

    #[test]
    fn a_surface_is_turned_over_as_in_rhino() {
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
        run(&mut doc, &["flip"]);
        // Rhino 8: the face's normal turns the other way.
        let body = doc.state().objects[0].shape.body().unwrap();
        let now = body.face_normal_near(0, [5.0, 5.0, 0.0]).unwrap()[2];
        assert!(up * now < 0.0, "{up} {now}");
    }

    #[test]
    fn it_can_be_undone() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["flip", "undo"]);
        assert_eq!(
            doc.state().objects[0].curve().unwrap().sample().unwrap()[0],
            [0.0; 3]
        );
    }
}
