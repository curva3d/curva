//! `FolderSeries`: gives a folder of layouts its own sheet number series, from a prefix, a first
//! number and a digit count (spec `layouts-and-views-panels.md` §3: numbering can follow the
//! folder). New sheets in the folder take the next free number of the series; sheets already
//! numbered keep their numbers until the folder is renumbered by `RenumberFolder`.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::layout_folders::FolderSeries;

/// The command's answers so far: the folder, the prefix, the first number and the digit count.
#[derive(Default)]
pub struct SetFolderSeries {
    folder: Option<String>,
    prefix: Option<String>,
    first: Option<u64>,
}

impl Command for SetFolderSeries {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if doc.layout_folders().is_empty() {
            return Step::Failed(Message::new("error.folderseries_none"));
        }
        match answer {
            None => Step::Ask(Request::new("prompt.folderseries.folder", Kind::Path)),
            Some(Answer::Path(name)) if self.folder.is_none() => {
                if !doc.layout_folders().contains(&name) {
                    return Step::Failed(Message::new("error.folderseries_unknown"));
                }
                self.folder = Some(name);
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.folderseries.prefix", Kind::Path)
                })
            }
            Some(Answer::Empty) if self.folder.is_some() && self.prefix.is_none() => {
                self.prefix = Some(String::new());
                Step::Ask(Request::new("prompt.folderseries.first", Kind::Number))
            }
            Some(Answer::Path(prefix)) if self.folder.is_some() && self.prefix.is_none() => {
                self.prefix = Some(prefix);
                Step::Ask(Request::new("prompt.folderseries.first", Kind::Number))
            }
            Some(Answer::Number(first)) if self.prefix.is_some() && self.first.is_none() => {
                self.first = Some(whole(first));
                Step::Ask(Request::new("prompt.folderseries.digits", Kind::Number))
            }
            Some(Answer::Number(digits)) if self.first.is_some() => {
                let folder = self.folder.clone().unwrap_or_default();
                let series = FolderSeries {
                    prefix: self.prefix.clone().unwrap_or_default(),
                    first: self.first.unwrap_or_default(),
                    digits: u32::try_from(whole(digits).min(9)).unwrap_or(0),
                };
                let example = series.number(series.first);
                if !doc.set_folder_series(&folder, Some(series)) {
                    return Step::Failed(Message::new("error.folderseries_unknown"));
                }
                Step::Done(Some(Message::with(
                    "done.folderseries",
                    vec![folder, example],
                )))
            }
            Some(_) => unexpected(),
        }
    }
}

/// A whole number typed, never below zero.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole(value: f64) -> u64 {
    value.round().max(0.0) as u64
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::layout_folders::NUMBER;
    use curva_document::layouts::paper_size;

    #[test]
    fn a_folder_numbers_its_new_sheets_from_its_own_series_and_keeps_a_typed_number() {
        let mut doc = Document::default();
        doc.add_layout_folder("Construction");
        let first = doc.add_layout("One".to_owned(), paper_size("A3").expect("a size"), true);
        doc.place_layout(first, Some("Construction"), None);
        let processor = run(
            &mut doc,
            &["FolderSeries", "Construction", "A-", "101", "3"],
        );
        assert!(processor.log().last().unwrap().contains("A-101"));
        assert!(doc.set_layout_text(first, NUMBER, "A-150"));

        // New sheets made while the folder's sheet is open join the folder and take the series.
        doc.set_space(Some(first));
        let second = doc.add_layout("Two".to_owned(), paper_size("A3").expect("a size"), true);
        let third = doc.add_layout("Three".to_owned(), paper_size("A3").expect("a size"), true);
        let number = |id: u64| doc.layout(id).and_then(|l| l.number()).map(str::to_owned);
        assert_eq!(number(second).as_deref(), Some("A-101"));
        assert_eq!(number(third).as_deref(), Some("A-102"));
        assert_eq!(
            number(first).as_deref(),
            Some("A-150"),
            "a typed number stays"
        );
    }
}
