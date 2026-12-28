//! `NumberSheets`: numbers every sheet in one go, in the Layouts panel's order, from a prefix and
//! a first number (spec `layouts-and-views-panels.md` §3: numbers as Revit's sheets). The command is
//! one undo step, as every command is.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::layout_folders::NUMBER;

/// The running command: the prefix typed first, until the first number comes.
#[derive(Default)]
pub struct NumberSheets {
    prefix: Option<String>,
}

impl Command for NumberSheets {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if doc.layouts().is_empty() {
            return Step::Failed(Message::new("error.numbersheets_none"));
        }
        match answer {
            None => Step::Ask(Request {
                allow_empty: true,
                ..Request::new("prompt.numbersheets.prefix", Kind::Path)
            }),
            Some(Answer::Empty) if self.prefix.is_none() => {
                self.prefix = Some(String::new());
                Step::Ask(Request::new("prompt.numbersheets.start", Kind::Number))
            }
            Some(Answer::Path(prefix)) if self.prefix.is_none() => {
                self.prefix = Some(prefix);
                Step::Ask(Request::new("prompt.numbersheets.start", Kind::Number))
            }
            // Enter alone is an empty prefix: the sheets get the plain numbers.
            Some(Answer::Empty) if self.prefix.is_none() => {
                self.prefix = Some(String::new());
                Step::Ask(Request::new("prompt.numbersheets.start", Kind::Number))
            }
            Some(Answer::Number(start)) => {
                let prefix = self.prefix.clone().unwrap_or_default();
                let count = number_all(doc, &prefix, first_number(start));
                let last = first_number(start) + count as u64 - 1;
                Step::Done(Some(Message::with(
                    "done.numbersheets",
                    vec![
                        count.to_string(),
                        format!("{prefix}{}", first_number(start)),
                        format!("{prefix}{last}"),
                    ],
                )))
            }
            Some(_) => unexpected(),
        }
    }
}

/// The number the first sheet gets: a whole number, never below zero.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn first_number(start: f64) -> u64 {
    start.round().max(0.0) as u64
}

/// The sheets in the order the Layouts panel lists them: those in no folder first, then each folder's, in the model's
/// order within each. Any sheet a folder list leaves out goes last.
fn panel_order(doc: &Document) -> Vec<u64> {
    let folders = doc.layout_folders();
    let mut ids: Vec<u64> = Vec::new();
    for folder in std::iter::once(None).chain(folders.iter().map(|f| Some(f.as_str()))) {
        ids.extend(
            doc.layouts()
                .iter()
                .filter(|layout| layout.folder() == folder)
                .map(|layout| layout.id),
        );
    }
    for layout in doc.layouts() {
        if !ids.contains(&layout.id) {
            ids.push(layout.id);
        }
    }
    ids
}

/// Gives every sheet `prefix` and its place in the panel's order from `first`. Returns how many were numbered.
fn number_all(doc: &mut Document, prefix: &str, first: u64) -> usize {
    let ids = panel_order(doc);
    for (index, id) in ids.iter().enumerate() {
        let number = format!("{prefix}{}", first + index as u64);
        doc.set_layout_text(*id, NUMBER, &number);
    }
    ids.len()
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    fn numbers(doc: &Document) -> Vec<String> {
        doc.layouts()
            .iter()
            .map(|layout| layout.number().unwrap_or("").to_owned())
            .collect()
    }

    #[test]
    fn every_sheet_is_numbered_in_order_with_the_prefix() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["Layout", "", "0", "Layout", "", "0", "Layout", "", "0"],
        );
        run(&mut doc, &["NumberSheets", "A-", "101"]);
        assert_eq!(numbers(&doc), vec!["A-101", "A-102", "A-103"]);
    }

    #[test]
    fn an_empty_prefix_numbers_from_the_first_number() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "Layout", "", "0"]);
        run(&mut doc, &["NumberSheets", "", "1"]);
        assert_eq!(numbers(&doc), vec!["1", "2"]);
    }

    #[test]
    fn sheets_are_numbered_in_the_panels_order_not_the_models() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["Layout", "", "0", "Layout", "", "0", "Layout", "", "0"],
        );
        let ids: Vec<u64> = doc.layouts().iter().map(|l| l.id).collect();
        let folder = curva_document::layout_folders::FOLDER;
        assert!(doc.set_layout_text(ids[0], folder, "Plans"));
        assert!(doc.set_layout_text(ids[2], folder, "Plans"));
        run(&mut doc, &["NumberSheets", "A-", "1"]);
        let at = |i: usize| {
            doc.layout(ids[i])
                .and_then(|l| l.number())
                .map(str::to_owned)
        };
        // Unfiled first (the middle sheet), then the folder's two in their order.
        assert_eq!(at(1).as_deref(), Some("A-1"));
        assert_eq!(at(0).as_deref(), Some("A-2"));
        assert_eq!(at(2).as_deref(), Some("A-3"));
    }

    #[test]
    fn numbering_is_one_undo_step() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "Layout", "", "0"]);
        run(&mut doc, &["NumberSheets", "S-", "10"]);
        assert_eq!(numbers(&doc), vec!["S-10", "S-11"]);
        assert!(doc.undo());
        assert_eq!(numbers(&doc), vec!["", ""], "back to before the numbering");
    }
}
