//! `Level`: adds a floor by typing its name and then its elevation, Enter taking the height a new
//! level is offered (a storey above the top level, or zero for the first). Typed instead of a name,
//! `Delete`, `Rename` and `Set current` act on a level. Each makes the change the Levels panel makes,
//! through the same document call. A level with walls or slabs on it cannot be deleted, and the
//! message says how many.

use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Add,
    Delete,
    Rename,
    Current,
}

/// `Level`: what to do, then its names and numbers as they are asked for.
#[derive(Default)]
pub struct Level {
    mode: Option<Mode>,
    /// The name typed first: the new level's name, or the level being renamed.
    first: Option<String>,
}

/// The id of the level called `name`, or the message that there is none.
fn level_id(doc: &Document, name: &str) -> Result<u64, Message> {
    doc.state()
        .levels
        .named(name)
        .map(|l| l.id)
        .ok_or_else(|| Message::with("error.level.nolevel", vec![name.to_owned()]))
}

/// Every object on a level: walls and slabs on it, and the doors and windows in those walls.
fn objects_on_level(doc: &Document, id: u64) -> usize {
    let walls = doc.walls_on_level(id);
    doc.state()
        .objects
        .iter()
        .map(|o| o.id)
        .filter(|&o| {
            walls.contains(&o)
                || doc
                    .opo_object(o)
                    .and_then(|x| x.host)
                    .is_some_and(|h| walls.contains(&h.wall))
        })
        .count()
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
                let id = match level_id(doc, typed.trim()) {
                    Ok(id) => id,
                    Err(message) => return Step::Failed(message),
                };
                let on = objects_on_level(doc, id);
                if on > 0 {
                    return Step::Failed(Message::with(
                        "error.level.occupied",
                        vec![on.to_string()],
                    ));
                }
                doc.remove_level(id);
                Step::Done(Some(Message::with("done.level.deleted", vec![typed])))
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
            _ => Step::Failed(Message::new("error.level.name")),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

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
}
