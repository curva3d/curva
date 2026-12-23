//! `FlipCurtainWall`: turns the selected curtain walls round. Each one's path is reversed and its
//! alignment is mirrored (`Left` and `Right` swap, `Centre` stays), so it stands on the same line
//! and faces the other way. One undo step takes them all back.

use crate::{Answer, Command, Message, Step};
use curva_architecture::curtain_walls::{CURTAIN_TYPE, flip_settings};
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};

/// The running command.
#[derive(Default)]
pub struct FlipCurtainWall;

/// Reverses a curtain wall's path and turns its settings round.
fn flipped(object: &mut OpoObject) {
    if let Some(path) = object.inputs.get_mut(PATH) {
        path.reverse();
    }
    flip_settings(&mut object.values);
}

impl Command for FlipCurtainWall {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let picked: Vec<u64> = doc
            .selection()
            .into_iter()
            .filter(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
            })
            .collect();
        if picked.is_empty() {
            return Step::Done(Some(Message::with("done.flip", vec!["0".to_owned()])));
        }
        let before = doc.state().clone();
        for &id in &picked {
            doc.edit_opo(id, flipped);
        }
        doc.record_change(before);
        Step::Done(Some(Message::with(
            "done.flip",
            vec![picked.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::curtain_walls::CURTAIN_TYPE;
    use curva_document::Document;
    use curva_document::opo::PATH;

    #[test]
    fn flip_curtain_wall_reverses_the_path_and_takes_one_undo_step() {
        let mut doc = Document::default();
        run(&mut doc, &["curtainwall", "0,3000", "6000,3000", ""]);
        doc.edit_opo(
            doc.state()
                .objects
                .last()
                .map(|o| o.id)
                .expect("one object"),
            |o| {
                o.values.insert("lean".to_owned(), 200.0.into());
            },
        );
        let curtain = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| {
                doc.opo_object(id)
                    .is_some_and(|o| o.opo_type == CURTAIN_TYPE)
            })
            .expect("a curtain wall");
        let first = doc.opo_object(curtain).expect("opo").inputs[PATH][0];
        doc.select(&[curtain]);
        run(&mut doc, &["FlipCurtainWall"]);
        let after = doc.opo_object(curtain).expect("opo").inputs[PATH].clone();
        assert_eq!(after.last().copied(), Some(first), "the path is reversed");
        assert_eq!(
            doc.opo_object(curtain).expect("opo").values["lean"],
            (-200.0).into(),
            "the lean changes sign"
        );
        assert!(doc.undo(), "one undo step");
        assert_eq!(doc.opo_object(curtain).expect("opo").inputs[PATH][0], first);
    }
}
