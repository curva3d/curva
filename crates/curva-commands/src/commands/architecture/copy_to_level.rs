//! `CopyToLevel`: copies the picked objects onto one or more levels as one undo step. Each copy keeps
//! the height it had above its own level, as `Put on level` does; a door or window stays in the copy
//! of its wall when the wall is copied too. The levels are typed by name, separated by commas.

use crate::commands::{ask_objects, objects_or_selection, unexpected};
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// `CopyToLevel`: the objects picked, then the levels they go to.
#[derive(Default)]
pub struct CopyToLevel {
    ids: Option<Vec<u64>>,
}

/// The ids of the levels typed, in the order typed. `Err` names the first name that is no level.
fn levels_named(doc: &Document, typed: &str) -> Result<Vec<u64>, String> {
    let mut found = Vec::new();
    for name in typed
        .split([',', ';'])
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        match doc.state().levels.named(name) {
            Some(level) => found.push(level.id),
            None => return Err(name.to_owned()),
        }
    }
    Ok(found)
}

impl Command for CopyToLevel {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.copytolevel.objects");
            };
            self.ids = Some(chosen);
            return Step::Ask(Request::new("prompt.copytolevel.levels", Kind::Path));
        };
        let Some(Answer::Path(typed)) = answer else {
            return Step::Failed(unexpected());
        };
        let levels = match levels_named(doc, &typed) {
            Ok(levels) if !levels.is_empty() => levels,
            Ok(_) => return Step::Failed(Message::new("error.copytolevel.none")),
            Err(name) => {
                return Step::Failed(Message::with("error.copytolevel.nolevel", vec![name]));
            }
        };
        let copies = doc.copy_to_levels(&ids, &levels);
        Step::Done(Some(Message::with(
            "done.copytolevel",
            vec![copies.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::members::COLUMN_TYPE;
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};

    fn columns(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.opo_type == COLUMN_TYPE)
            .cloned()
            .collect()
    }

    #[test]
    fn a_column_is_copied_onto_a_level_and_one_undo_takes_the_copy_back() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        run(&mut doc, &["column", "1000,1000"]);
        let column = doc.state().objects.last().expect("a column").id;
        doc.select(&[column]);
        run(&mut doc, &["copytolevel", "First floor"]);
        let all = columns(&doc);
        assert_eq!(all.len(), 2, "the column and its copy");
        let copy = all
            .iter()
            .find(|c| c.inputs[PATH][0][2] == 3000.0)
            .expect("a copy standing on the first floor");
        assert_eq!(copy.level.map(|l| l.id), Some(first));
        assert!(doc.undo(), "one undo step");
        assert_eq!(columns(&doc).len(), 1, "the copy is gone, the column stays");
    }
}
