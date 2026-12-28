//! `DeleteView`: forgets a saved view. A view a sheet shows is deleted too, and the command says on
//! the command line how many sheets it was on. One undo step, which brings the view back in its
//! place.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct DeleteView;

impl Command for DeleteView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let name = match answer {
            None => return Step::Ask(Request::new("prompt.deleteview.view", Kind::Path)),
            Some(Answer::Path(name)) => name.trim().to_owned(),
            Some(_) => return unexpected(),
        };
        let Some(id) = doc.saved_view(&name).map(|view| view.id) else {
            return Step::Failed(Message::with("error.no_view", vec![name]));
        };
        if doc.view_locked(&name) {
            return Step::Failed(Message::new("error.view_locked"));
        }
        let sheets = sheets_showing(doc, id);
        if !doc.delete_view(&name) {
            return unexpected();
        }
        if sheets == 0 {
            Step::Done(Some(Message::with("done.deleteview", vec![name])))
        } else {
            Step::Done(Some(Message::with(
                "done.deleteview_on_sheets",
                vec![name, sheets.to_string()],
            )))
        }
    }
}

/// How many sheets show the view with this id. The clone sheet folders are the only sheets whose
/// detail is linked to a saved view, so only they are counted.
fn sheets_showing(doc: &Document, id: u64) -> usize {
    doc.clone_sheet_folders()
        .iter()
        .flat_map(|folder| &folder.sheets)
        .filter(|sheet| sheet.view == id)
        .count()
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, SavedView};

    fn view(name: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
        }
    }

    #[test]
    fn a_view_no_sheet_shows_is_deleted_and_undo_brings_it_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        doc.save_view(view("Section"));
        let processor = run(&mut doc, &["DeleteView", "Plan"]);
        assert!(processor.log().last().unwrap().contains("Plan"));
        assert!(doc.saved_view("Plan").is_none());
        assert!(doc.undo());
        assert_eq!(doc.views()[0].name, "Plan");
        assert_eq!(doc.views().len(), 2);
    }

    #[test]
    fn a_locked_view_is_not_deleted_and_the_undo_stack_is_unchanged() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        assert!(doc.set_view_locked("Plan", true));
        let processor = run(&mut doc, &["DeleteView", "Plan"]);
        assert!(processor.log().last().unwrap().contains("locked"));
        assert!(doc.saved_view("Plan").is_some());
        // Only the save and the lock are undo steps: the refused delete added none.
        assert!(doc.undo());
        assert!(!doc.saved_view("Plan").unwrap().locked);
        assert!(doc.undo());
        assert!(doc.views().is_empty());
    }

    #[test]
    fn a_view_a_sheet_shows_is_still_deleted_with_the_count_and_undo_brings_it_back() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        let title_block = doc.layouts()[0].id;
        let level = doc.add_level("Ground", 0.0).expect("a level");
        doc.save_view(view("Plan"));
        let base = doc.saved_view("Plan").expect("the set-up view").id;
        doc.add_clone_sheet_folder("Floors", base, title_block, &[level])
            .expect("the folder is made");
        // The folder's sheet shows the view made for its level, named `Floors, Ground`.
        let shown = doc.clone_sheet_folders()[0].sheets[0].view;
        let name = doc.view_by_id(shown).expect("the view").name.clone();
        let processor = run(&mut doc, &["DeleteView", name.as_str()]);
        assert!(processor.log().last().unwrap().contains('1'));
        assert!(doc.view_by_id(shown).is_none());
        assert!(doc.undo());
        assert_eq!(doc.view_by_id(shown).expect("back").name, name);
    }
}
