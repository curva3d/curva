//! `ViewFolderNew`: makes a folder of the Views panel, which saved views can be moved into. The
//! name is typed; an empty name, or one a folder already has, is refused. One undo step takes the
//! folder back.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct ViewFolderNew;

impl Command for ViewFolderNew {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.viewfoldernew.name", Kind::Path)),
            Some(Answer::Path(name)) => {
                let name = name.trim().to_owned();
                if doc.add_view_folder(&name) {
                    Step::Done(Some(Message::with("done.viewfoldernew", vec![name])))
                } else {
                    Step::Failed(Message::with("error.viewfolder_name", vec![name]))
                }
            }
            Some(Answer::Empty) => {
                Step::Failed(Message::with("error.viewfolder_name", vec![String::new()]))
            }
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_new_folder_is_listed_and_one_undo_takes_it_back() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["ViewFolderNew", "Client"]);
        assert!(processor.log().last().unwrap().contains("Client"));
        assert!(doc.view_folders().iter().any(|f| f == "Client"));
        assert!(doc.undo());
        assert!(!doc.view_folders().iter().any(|f| f == "Client"));
    }

    #[test]
    fn a_name_a_folder_has_is_refused_and_no_step_is_added() {
        let mut doc = Document::default();
        run(&mut doc, &["ViewFolderNew", "Client"]);
        let processor = run(&mut doc, &["ViewFolderNew", " client "]);
        assert!(processor.log().last().unwrap().contains("already exists"));
        let processor = run(&mut doc, &["ViewFolderNew", "Plan"]);
        assert!(processor.log().last().unwrap().contains("already exists"));
        // Only the first folder is an undo step: undo takes it, and nothing else is left to undo.
        assert!(doc.undo());
        assert!(!doc.undo());
    }
}
