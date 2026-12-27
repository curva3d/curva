//! The objects on a level, as a whole: `MoveObjectsTo` takes them to another level and
//! `DeleteObjects` deletes them, each as one undo step, so that a level can be emptied and then
//! deleted. `SelectAbove` adds the same objects on every other level to the selection, so that one
//! wall on every storey can be changed at once in Properties.

use super::level::level_id;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// `MoveObjectsTo`: the objects on one level go to another, each keeping its height above its level.
#[derive(Default)]
pub struct MoveObjectsTo {
    from: Option<u64>,
}

impl Command for MoveObjectsTo {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.from, answer) {
            (None, None) => Step::Ask(Request::new("prompt.moveobjects.from", Kind::Path)),
            (None, Some(Answer::Path(typed))) => match level_id(doc, typed.trim()) {
                Ok(id) => {
                    self.from = Some(id);
                    Step::Ask(Request::new("prompt.moveobjects.to", Kind::Path))
                }
                Err(message) => Step::Failed(message),
            },
            (Some(from), Some(Answer::Path(typed))) => {
                let to_name = typed.trim().to_owned();
                let to = match level_id(doc, &to_name) {
                    Ok(id) => id,
                    Err(message) => return Step::Failed(message),
                };
                match doc.move_level_objects(from, to) {
                    Some(count) => Step::Done(Some(Message::with(
                        "done.moveobjects",
                        vec![count.to_string(), to_name],
                    ))),
                    None => Step::Failed(Message::new("error.moveobjects.same")),
                }
            }
            _ => Step::Failed(Message::new("error.level.name")),
        }
    }
}

/// `DeleteObjects`: every object on a level is deleted, with the doors and windows in its walls. The
/// level itself stays, so that it can then be deleted.
#[derive(Default)]
pub struct DeleteObjects;

impl Command for DeleteObjects {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(Answer::Path(typed)) = answer else {
            return Step::Ask(Request::new("prompt.deleteobjects", Kind::Path));
        };
        let name = typed.trim().to_owned();
        let id = match level_id(doc, &name) {
            Ok(id) => id,
            Err(message) => return Step::Failed(message),
        };
        match doc.delete_level_objects(id) {
            Some(count) => Step::Done(Some(Message::with(
                "done.deleteobjects",
                vec![count.to_string(), name],
            ))),
            None => Step::Failed(Message::new("error.level.name")),
        }
    }
}

/// `SelectAbove`: with objects selected, adds the same objects on every other level to the selection.
#[derive(Default)]
pub struct SelectAbove;

impl Command for SelectAbove {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let selected = doc.selection();
        if selected.is_empty() {
            return Step::Failed(Message::new("error.selectabove.none"));
        }
        let found = doc.same_objects_on_other_levels(&selected);
        let mut all = selected;
        all.extend(found.iter().copied());
        doc.select(&all);
        let key = if found.len() == 1 {
            "done.selectabove.one"
        } else {
            "done.selectabove"
        };
        Step::Done(Some(Message::with(key, vec![found.len().to_string()])))
    }
}

#[cfg(test)]
mod tests {
    use super::SelectAbove;
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};

    fn wall_on(doc: &mut Document, level: u64, end: [f64; 3]) -> u64 {
        let wall = doc.add_opo(
            OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 0.0], end]),
        );
        assert!(doc.put_on_level(wall, Some(level)));
        wall
    }

    #[test]
    fn move_takes_the_objects_to_the_other_level_in_millimetres() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3000.0).expect("a level");
        let wall = wall_on(&mut doc, ground, [5000.0, 0.0, 0.0]);
        run(&mut doc, &["moveobjectsto", "Ground", "First"]);
        assert_eq!(doc.walls_on_level(first), vec![wall]);
        assert!(doc.walls_on_level(ground).is_empty());
        let z = doc.opo_object(wall).unwrap().inputs[PATH][0][2];
        assert!((z - 3000.0).abs() < 1e-9, "the wall rose with its level");
    }

    #[test]
    fn move_and_delete_are_each_one_undo_step_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3.5).expect("a level");
        wall_on(&mut doc, ground, [5.0, 0.0, 0.0]);
        let before = doc.undo_mark();
        assert_eq!(doc.move_level_objects(ground, first), Some(1));
        assert_eq!(doc.undo_mark(), before + 1, "one undo step for the move");
        assert_eq!(doc.delete_level_objects(first), Some(1));
        assert_eq!(doc.undo_mark(), before + 2, "one undo step for the delete");
        assert!(doc.walls_on_level(first).is_empty());
        assert!(doc.state().levels.named("First").is_some(), "the level stays");
    }

    #[test]
    fn delete_objects_empties_a_level_so_that_it_can_go() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        wall_on(&mut doc, ground, [5000.0, 0.0, 0.0]);
        run(&mut doc, &["deleteobjects", "Ground"]);
        assert!(doc.level_contents(ground).is_empty());
        run(&mut doc, &["level", "delete", "Ground"]);
        assert!(doc.state().levels.named("Ground").is_none());
    }

    #[test]
    fn select_above_adds_the_same_wall_on_other_levels_in_millimetres() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3000.0).expect("a level");
        let low = wall_on(&mut doc, ground, [5000.0, 0.0, 0.0]);
        let same = wall_on(&mut doc, first, [5000.0, 0.0, 0.0]);
        let half_off = wall_on(&mut doc, first, [5000.0, 0.5, 0.0]);
        let two_off = wall_on(&mut doc, first, [5000.0, 2.0, 0.0]);
        doc.select(&[low]);
        let mut command = SelectAbove;
        let _ = <SelectAbove as crate::Command>::step(&mut command, &mut doc, None);
        let selected = doc.selection();
        assert!(selected.contains(&low));
        assert!(selected.contains(&same), "the wall in the same place is added");
        assert!(selected.contains(&half_off), "half a millimetre off is the same place");
        assert!(!selected.contains(&two_off), "two millimetres off is not");
    }

    #[test]
    fn select_above_within_a_millimetre_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3.5).expect("a level");
        let low = wall_on(&mut doc, ground, [5.0, 0.0, 0.0]);
        let near = wall_on(&mut doc, first, [5.0005, 0.0, 0.0]);
        let far = wall_on(&mut doc, first, [5.0015, 0.0, 0.0]);
        doc.select(&[low]);
        let found = doc.same_objects_on_other_levels(&[low]);
        assert!(found.contains(&near), "half a millimetre is the same place");
        assert!(!found.contains(&far), "one and a half millimetres is not");
    }

    #[test]
    fn select_above_with_nothing_selected_says_so() {
        let mut doc = Document::default();
        let mut command = SelectAbove;
        assert!(matches!(
            <SelectAbove as crate::Command>::step(&mut command, &mut doc, None),
            crate::Step::Failed(_)
        ));
    }
}
