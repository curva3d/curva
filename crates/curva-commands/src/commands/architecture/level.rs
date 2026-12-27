//! `Level`: adds a floor by typing its name and then its elevation, Enter taking the height a new
//! level is offered (a storey above the top level, or zero for the first). Typed instead of a name,
//! `Delete`, `Rename`, `Set current` and `Insert above` act on a level. Each makes the change the Levels
//! panel makes, through the same document call. A level with anything on it cannot be deleted, and the
//! message says what is on it and what to do about it.

use crate::{Answer, Command, Kind, Message, Request, Step, occupied_message};
use curva_document::Document;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Add,
    Delete,
    Rename,
    Current,
    Insert,
}

/// `Level`: what to do, then its names and numbers as they are asked for.
#[derive(Default)]
pub struct Level {
    mode: Option<Mode>,
    /// The name typed first: the new level's name, the level being renamed, or the level inserted above.
    first: Option<String>,
    /// The name of the level being inserted, typed after the level it goes above.
    second: Option<String>,
}

/// The id of the level called `name`, or the message that there is none.
pub(super) fn level_id(doc: &Document, name: &str) -> Result<u64, Message> {
    doc.state()
        .levels
        .named(name)
        .map(|l| l.id)
        .ok_or_else(|| Message::with("error.level.nolevel", vec![name.to_owned()]))
}

impl Level {
    /// The mode, from the first answer: the name of a new level, or one of the typed words.
    fn first_step(&mut self, answer: Option<Answer>) -> Step {
        let Some(Answer::Path(typed)) = answer else {
            return Step::Ask(Request::new("prompt.level.name", Kind::Path));
        };
        let typed = typed.trim().to_owned();
        let mode = match typed.to_lowercase().as_str() {
            "delete" => Mode::Delete,
            "rename" => Mode::Rename,
            "set current" => Mode::Current,
            "insert above" => Mode::Insert,
            _ => Mode::Add,
        };
        self.mode = Some(mode);
        if mode == Mode::Add {
            if typed.is_empty() {
                return Step::Failed(Message::new("error.level.name"));
            }
            self.first = Some(typed);
            // Enter alone takes the offered elevation: a storey above the top level.
            let mut elevation = Request::new("prompt.level.elevation", Kind::Number);
            elevation.allow_empty = true;
            return Step::Ask(elevation);
        }
        let prompt = match mode {
            Mode::Delete => "prompt.level.delete",
            Mode::Rename => "prompt.level.rename.from",
            Mode::Insert => "prompt.level.insert.below",
            _ => "prompt.level.current",
        };
        Step::Ask(Request::new(prompt, Kind::Path))
    }
}

impl Command for Level {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(mode) = self.mode else {
            return self.first_step(answer);
        };
        match (mode, self.first.clone(), answer) {
            (Mode::Add, Some(name), answer) => {
                let elevation = match answer {
                    Some(Answer::Number(typed)) => typed,
                    Some(Answer::Empty) | None => {
                        doc.state().levels.offered_elevation(doc.state().unit)
                    }
                    Some(_) => return Step::Failed(Message::new("error.level.elevation")),
                };
                match doc.add_level(&name, elevation) {
                    Some(_) => Step::Done(Some(Message::with("done.level", vec![name]))),
                    None => Step::Failed(Message::with("error.level.name", vec![name])),
                }
            }
            (Mode::Delete, _, Some(Answer::Path(typed))) => {
                let name = typed.trim().to_owned();
                let id = match level_id(doc, &name) {
                    Ok(id) => id,
                    Err(message) => return Step::Failed(message),
                };
                let contents = doc.level_contents(id);
                if !contents.is_empty() {
                    return Step::Failed(occupied_message(&name, &contents));
                }
                doc.remove_level(id);
                Step::Done(Some(Message::with("done.level.deleted", vec![name])))
            }
            (Mode::Rename, None, Some(Answer::Path(typed))) => {
                let name = typed.trim().to_owned();
                if let Err(message) = level_id(doc, &name) {
                    return Step::Failed(message);
                }
                self.first = Some(name);
                Step::Ask(Request::new("prompt.level.rename.to", Kind::Path))
            }
            (Mode::Rename, Some(from), Some(Answer::Path(to))) => {
                let id = match level_id(doc, &from) {
                    Ok(id) => id,
                    Err(message) => return Step::Failed(message),
                };
                if !doc.rename_level(id, &to) {
                    return Step::Failed(Message::with("error.level.name", vec![to]));
                }
                Step::Done(Some(Message::with("done.level.renamed", vec![from, to])))
            }
            (Mode::Current, _, Some(Answer::Path(typed))) => {
                let id = match level_id(doc, typed.trim()) {
                    Ok(id) => id,
                    Err(message) => return Step::Failed(message),
                };
                doc.set_current_level(id);
                Step::Done(Some(Message::with("done.level.current", vec![typed])))
            }
            (Mode::Insert, None, Some(Answer::Path(typed))) => {
                let below = typed.trim().to_owned();
                if let Err(message) = level_id(doc, &below) {
                    return Step::Failed(message);
                }
                self.first = Some(below);
                Step::Ask(Request::new("prompt.level.insert.name", Kind::Path))
            }
            (Mode::Insert, Some(_), Some(Answer::Path(typed))) if self.second.is_none() => {
                self.second = Some(typed.trim().to_owned());
                Step::Ask(Request::new("prompt.level.insert.height", Kind::Number))
            }
            (Mode::Insert, Some(below), Some(Answer::Number(height))) => {
                let name = self.second.clone().unwrap_or_default();
                let id = match level_id(doc, &below) {
                    Ok(id) => id,
                    Err(message) => return Step::Failed(message),
                };
                if name.is_empty() || doc.state().levels.named(&name).is_some() {
                    return Step::Failed(Message::with("error.level.name", vec![name]));
                }
                match doc.insert_level_above(id, &name, height) {
                    Some(_) => {
                        Step::Done(Some(Message::with("done.level.inserted", vec![name, below])))
                    }
                    None => Step::Failed(Message::new("error.level.insert.height")),
                }
            }
            _ => Step::Failed(Message::new("error.level.name")),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::opo::{OpoObject, PATH};
    use curva_document::{Document, Unit};

    /// A wall of the given length on a level; returns its id and the height of its first point.
    fn wall_on(doc: &mut Document, level: u64, length: f64) -> (u64, f64) {
        let wall = doc.add_opo(
            OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(wall, Some(level)));
        let z = doc.opo_object(wall).unwrap().inputs[PATH][0][2];
        (wall, z)
    }

    #[test]
    fn typed_name_then_enter_makes_a_storey_above_the_top_level() {
        let mut doc = Document::default();
        run(&mut doc, &["level", "Ground", ""]);
        assert_eq!(
            doc.state().levels.named("Ground").map(|l| l.elevation),
            Some(0.0)
        );
        run(&mut doc, &["level", "First", ""]);
        // The default is a storey (3000 mm) above the top level.
        assert_eq!(
            doc.state().levels.named("First").map(|l| l.elevation),
            Some(3000.0)
        );
    }

    #[test]
    fn a_typed_elevation_is_used_as_it_is_typed() {
        let mut doc = Document::default();
        run(&mut doc, &["level", "Ground", ""]);
        run(&mut doc, &["level", "Roof", "6200"]);
        assert_eq!(
            doc.state().levels.named("Roof").map(|l| l.elevation),
            Some(6200.0)
        );
    }

    #[test]
    fn rename_changes_the_name_and_keeps_the_elevation() {
        let mut doc = Document::default();
        run(&mut doc, &["level", "Ground", ""]);
        run(&mut doc, &["level", "rename", "Ground", "Ground floor"]);
        assert!(doc.state().levels.named("Ground").is_none());
        assert_eq!(
            doc.state()
                .levels
                .named("Ground floor")
                .map(|l| l.elevation),
            Some(0.0)
        );
    }

    #[test]
    fn set_current_makes_the_named_level_current() {
        let mut doc = Document::default();
        run(&mut doc, &["level", "Ground", ""]);
        run(&mut doc, &["level", "First", ""]);
        run(&mut doc, &["level", "set current", "First"]);
        assert_eq!(
            doc.state().levels.current().map(|l| l.name.as_str()),
            Some("First")
        );
    }

    #[test]
    fn delete_refuses_a_level_with_walls_on_it_and_keeps_it() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.first().expect("the wall").id;
        assert!(doc.put_on_level(wall, Some(ground)));
        run(&mut doc, &["level", "delete", "Ground"]);
        assert!(
            doc.state().levels.named("Ground").is_some(),
            "the level stays"
        );
    }

    #[test]
    fn delete_removes_an_empty_level() {
        let mut doc = Document::default();
        run(&mut doc, &["level", "Ground", ""]);
        run(&mut doc, &["level", "delete", "Ground"]);
        assert!(doc.state().levels.named("Ground").is_none());
    }

    #[test]
    fn the_refusal_names_what_is_on_the_level_by_kind_and_number() {
        let text = crate::Translations::english();
        let message = occupied_message("Level 2", &[("wall", 12), ("slab", 3), ("door", 4)]);
        assert_eq!(
            text.render(&message),
            "Level 2 has 12 walls, 3 slabs and 4 doors, so it cannot be deleted. [MoveObjectsTo another level or DeleteObjects]"
        );
        let one = occupied_message("Level 2", &[("wall", 1), ("object", 2)]);
        assert_eq!(
            text.render(&one),
            "Level 2 has 1 wall and 2 objects, so it cannot be deleted. [MoveObjectsTo another level or DeleteObjects]"
        );
    }

    #[test]
    fn delete_names_the_walls_on_a_level_and_keeps_the_level_in_millimetres() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        wall_on(&mut doc, ground, 5000.0);
        wall_on(&mut doc, ground, 6000.0);
        assert_eq!(doc.level_contents(ground), vec![("wall", 2)]);
        run(&mut doc, &["level", "delete", "Ground"]);
        assert!(doc.state().levels.named("Ground").is_some());
    }

    #[test]
    fn insert_above_puts_the_level_between_and_moves_the_ones_above_up_in_millimetres() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3000.0).expect("a level");
        let (_, z) = wall_on(&mut doc, first, 5000.0);
        run(&mut doc, &["level", "insert above", "Ground", "Upper", "3000"]);
        assert_eq!(
            doc.state().levels.named("Upper").map(|l| l.elevation),
            Some(3000.0)
        );
        assert_eq!(
            doc.state().levels.named("First").map(|l| l.elevation),
            Some(6000.0)
        );
        assert_eq!(
            doc.state().levels.named("Ground").map(|l| l.elevation),
            Some(0.0),
            "the level below stays"
        );
        let moved = doc.walls_on_level(first);
        assert_eq!(moved.len(), 1);
        let z_now = doc.opo_object(moved[0]).unwrap().inputs[PATH][0][2];
        assert!((z_now - (z + 3000.0)).abs() < 1e-9, "the wall rose by 3000");
        assert!(doc.walls_on_level(ground).is_empty());
    }

    #[test]
    fn insert_above_in_metres_moves_the_levels_above_by_the_typed_height() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3.5).expect("a level");
        let (_, z) = wall_on(&mut doc, first, 5.0);
        run(&mut doc, &["level", "insert above", "Ground", "Upper", "3.5"]);
        assert_eq!(
            doc.state().levels.named("Upper").map(|l| l.elevation),
            Some(3.5)
        );
        assert_eq!(
            doc.state().levels.named("First").map(|l| l.elevation),
            Some(7.0)
        );
        let moved = doc.walls_on_level(first);
        let z_now = doc.opo_object(moved[0]).unwrap().inputs[PATH][0][2];
        assert!((z_now - (z + 3.5)).abs() < 1e-9, "the wall rose by 3.5 m");
        assert!(doc.walls_on_level(ground).is_empty());
    }
}
