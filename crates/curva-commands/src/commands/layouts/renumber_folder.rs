//! `RenumberFolder`: numbers the sheets of a folder again by the folder's number series, in the
//! order the sheets are listed. Before it does, it lists each sheet's old and new number and asks
//! Yes or No. Yes renumbers the sheets in one undo step, and undo brings the old numbers back. A
//! folder with no series, or whose sheets already have their numbers, is refused.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const YES: &str = "Yes";
const NO: &str = "No";

/// The running command.
#[derive(Default)]
pub struct RenumberFolder {
    /// The folder asked about, by name, while the command waits for Yes or No.
    folder: Option<String>,
}

impl Command for RenumberFolder {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.folder.take(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.renumberfolder.folder", Kind::Path)),
            (None, Some(Answer::Path(name))) => {
                let name = name.trim().to_owned();
                let Some(folder) = doc
                    .layout_folders()
                    .into_iter()
                    .find(|f| f.eq_ignore_ascii_case(&name))
                else {
                    return Step::Failed(Message::with("error.renumber_no_folder", vec![name]));
                };
                if doc.folder_series(&folder).is_none() {
                    return Step::Failed(Message::with("error.renumber_no_series", vec![folder]));
                }
                let plan = doc.folder_renumbering(&folder);
                if plan.iter().all(|(_, old, new)| old == new) {
                    return Step::Failed(Message::with("error.renumber_nothing", vec![folder]));
                }
                let changes = plan
                    .iter()
                    .map(|(_, old, new)| format!("{old} to {new}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                self.folder = Some(folder.clone());
                Step::Ask(Request {
                    prompt: Message::with("prompt.renumberfolder.ask", vec![folder, changes]),
                    options: vec![YES, NO],
                    ..Request::new("prompt.renumberfolder.ask", Kind::Choice)
                })
            }
            (Some(folder), Some(Answer::Option(YES))) => {
                let count = doc.renumber_folder(&folder);
                Step::Done(Some(Message::with(
                    "done.renumberfolder",
                    vec![folder, count.to_string()],
                )))
            }
            (Some(folder), Some(Answer::Option(NO))) => Step::Done(Some(Message::with(
                "done.renumberfolder_kept",
                vec![folder],
            ))),
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::layout_folders::{FOLDER, FolderSeries, NUMBER};
    use curva_document::layouts::{Layout, paper_size};

    fn sheet(doc: &mut Document, name: &str, number: &str) -> u64 {
        let id = doc.add_layout(name.to_owned(), paper_size("A3").expect("a size"), true);
        doc.set_layout_text(id, FOLDER, "Construction");
        doc.set_layout_text(id, NUMBER, number);
        id
    }

    fn number(doc: &Document, id: u64) -> Option<String> {
        doc.layout(id).and_then(Layout::number).map(str::to_owned)
    }

    #[test]
    fn renumber_gives_the_series_numbers_in_one_step_and_undo_restores_the_old_ones() {
        let mut doc = Document::default();
        doc.add_layout_folder("Construction");
        let a = sheet(&mut doc, "a", "X-9");
        let b = sheet(&mut doc, "b", "A-150");
        assert!(doc.set_folder_series(
            "Construction",
            Some(FolderSeries {
                prefix: "A-".to_owned(),
                first: 101,
                digits: 3,
            }),
        ));
        run(&mut doc, &["RenumberFolder", "Construction"]);
        // Asked, not yet done: the numbers are as they were.
        assert_eq!(number(&doc, a).as_deref(), Some("X-9"));
        run(&mut doc, &["RenumberFolder", "Construction", "Yes"]);
        assert_eq!(number(&doc, a).as_deref(), Some("A-101"));
        assert_eq!(number(&doc, b).as_deref(), Some("A-102"));
        assert!(doc.undo());
        assert_eq!(number(&doc, a).as_deref(), Some("X-9"));
        assert_eq!(number(&doc, b).as_deref(), Some("A-150"));
    }

    #[test]
    fn a_no_keeps_the_numbers_and_a_folder_without_a_series_is_refused() {
        let mut doc = Document::default();
        doc.add_layout_folder("Construction");
        doc.add_layout_folder("Client");
        let a = sheet(&mut doc, "a", "X-9");
        let other = doc.add_layout("b".to_owned(), paper_size("A3").expect("a size"), true);
        doc.set_layout_text(other, FOLDER, "Client");
        assert!(doc.set_folder_series(
            "Construction",
            Some(FolderSeries {
                prefix: "A-".to_owned(),
                first: 101,
                digits: 3,
            }),
        ));
        run(&mut doc, &["RenumberFolder", "Construction"]);
        let processor = run(&mut doc, &["RenumberFolder", "Construction", "No"]);
        assert!(processor.log().last().unwrap().contains("kept"));
        assert_eq!(number(&doc, a).as_deref(), Some("X-9"));
        let processor = run(&mut doc, &["RenumberFolder", "Client"]);
        assert!(processor.log().last().unwrap().contains("series"));
    }
}
