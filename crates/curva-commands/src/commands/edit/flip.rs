//! `Flip`: reverses the direction of curves and turns surfaces over, as Rhino 8 does (#768).

use crate::commands::{bodies_of, curves_of, flip_option, objects_or_selection, option_on, yes_no};
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_architecture::walls::WALL_TYPE;
use curva_document::{Document, OpeningSide};

/// The running command.
#[derive(Default)]
pub struct Flip;

/// The option that turns the hinge side of a hosted opening instead of its swing side. Remembered from
/// one run to the next, as Rhino does.
const HINGE: &str = "Hinge";
const HINGE_KEY: &str = "flip.hinge";

/// The question for the objects, with the Hinge option and whether it is on.
fn ask_flip(doc: &Document) -> Step {
    Step::Ask(Request {
        options: vec![HINGE],
        option_labels: vec![format!("{HINGE}={}", yes_no(option_on(doc, HINGE_KEY)))],
        ..Request::new("prompt.flip.objects", Kind::Objects)
    })
}

impl Command for Flip {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if matches!(answer, Some(Answer::Option(HINGE))) {
            flip_option(doc, HINGE_KEY);
            return ask_flip(doc);
        }
        let Some(chosen) = objects_or_selection(doc, answer) else {
            return ask_flip(doc);
        };
        let mut flipped = 0;
        // A wall runs the other way: its doors and windows keep their places in the building.
        for id in chosen.iter().copied() {
            if doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE) {
                curva_architecture::wall_flip::flip_wall(doc, id);
                flipped += 1;
            }
        }
        for (id, curve) in curves_of(doc, &chosen) {
            doc.replace(id, curve.reversed());
            flipped += 1;
        }
        // A surface turns over; a closed solid can't, and is left as it is, and the reply says so.
        let mut unchanged = 0;
        for (id, body) in bodies_of(doc, &chosen) {
            match body.turned_over() {
                Ok(turned) => {
                    doc.replace_shape(id, curva_document::Shape::Body(turned));
                    flipped += 1;
                }
                Err(_) => unchanged += 1,
            }
        }
        // A hosted door or window turns its swing side over, as its arrow does; walls are not here yet.
        let side = if option_on(doc, HINGE_KEY) {
            OpeningSide::Hinge
        } else {
            OpeningSide::Swing
        };
        for id in chosen.iter().copied() {
            if doc.flip_opening(id, side) {
                flipped += 1;
            }
        }
        if unchanged > 0 {
            return Step::Done(Some(Message::with(
                "done.flip_skipped",
                vec![flipped.to_string(), unchanged.to_string()],
            )));
        }
        Step::Done(Some(Message::with("done.flip", vec![flipped.to_string()])))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_kernel::Curve;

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

    #[test]
    fn a_door_swing_turns_over_when_flipped() {
        use curva_document::opo::{Host, OpoObject, PATH};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new("door-single-swing").hosted(Host::new(wall, 500.0)));
        doc.select(&[door]);
        run(&mut doc, &["flip"]);
        assert!(doc.opo_object(door).unwrap().host.unwrap().swing_flipped);
    }

    #[test]
    fn a_door_swing_turns_over_and_it_is_one_undo_step() {
        use curva_document::opo::{Host, OpoObject, PATH};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new("door-single-swing").hosted(Host::new(wall, 500.0)));
        doc.select(&[door]);
        // Flip turns the swing over, and undo puts it back: one step.
        run(&mut doc, &["flip", "undo"]);
        assert!(!doc.opo_object(door).unwrap().host.unwrap().swing_flipped);
    }

    #[test]
    fn the_hinge_option_turns_the_hinge_and_the_arrow_gives_the_same_door() {
        use curva_document::OpeningSide;
        use curva_document::opo::{Host, OpoObject, PATH};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new("door-single-swing").hosted(Host::new(wall, 500.0)));
        let arrow = doc.add_opo(OpoObject::new("door-single-swing").hosted(Host::new(wall, 500.0)));
        // Typing Hinge at the question turns the option on, and the question is asked again.
        let processor = run(&mut doc, &["flip", "Hinge"]);
        assert!(processor.is_running());
        doc.select(&[door]);
        run(&mut doc, &["flip"]);
        doc.flip_opening(arrow, OpeningSide::Hinge);
        let a = doc.opo_object(door).unwrap().host.unwrap();
        let b = doc.opo_object(arrow).unwrap().host.unwrap();
        assert!(a.hinge_flipped && !a.swing_flipped);
        assert_eq!(
            (a.hinge_flipped, a.swing_flipped),
            (b.hinge_flipped, b.swing_flipped)
        );
    }

    #[test]
    fn a_wall_runs_the_other_way_and_its_door_keeps_its_place() {
        use curva_document::opo::{Host, OpoObject, PATH};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]),
        );
        let door = doc.add_opo(OpoObject::new("door-single-swing").hosted(Host::new(wall, 1000.0)));
        doc.select(&[wall]);
        run(&mut doc, &["flip"]);
        let path = doc
            .opo_object(wall)
            .unwrap()
            .inputs
            .get(PATH)
            .unwrap()
            .clone();
        assert_eq!(path[0], [4000.0, 0.0, 0.0]);
        assert_eq!(doc.opo_object(door).unwrap().host.unwrap().distance, 3000.0);
    }
}
