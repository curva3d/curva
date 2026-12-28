//! `DeleteView`: forgets a saved view. A view that is placed on a sheet asks first, and says which
//! sheets it is on and how many details there keep their picture and lose the view; Yes deletes it.
//! One undo step, which brings the view and its links back.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::layouts::Layout;

const YES: &str = "Yes";
const NO: &str = "No";

/// The running command.
#[derive(Default)]
pub struct DeleteView {
    /// The question about a placed view, shared with NamedView's Delete.
    ask: DeleteAsk,
}

impl Command for DeleteView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.ask.waiting() {
            return self.ask.answer(doc, answer);
        }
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
        self.ask.start(doc, name, id, "done.deleteview")
    }
}

/// Deleting a saved view: a view no sheet shows is deleted at once; a placed one asks first, naming
/// the sheets it is on, and Yes deletes it. Shared by DeleteView and NamedView's Delete, so both ask
/// the same question. One undo step, which brings the view back.
#[derive(Default)]
pub(crate) struct DeleteAsk {
    /// The placed view asked about, by name, id and the message of a plain delete, while the
    /// command waits for Yes or No.
    asked: Option<(String, u64, &'static str)>,
}

impl DeleteAsk {
    /// Whether the question is waiting for Yes or No.
    pub(crate) fn waiting(&self) -> bool {
        self.asked.is_some()
    }

    /// Answers the question: Yes deletes the view, No keeps it.
    pub(crate) fn answer(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some((name, id, plain)) = self.asked.take() else {
            return unexpected();
        };
        match answer {
            Some(Answer::Option(YES)) => delete(doc, &name, id, plain),
            Some(Answer::Option(NO)) => {
                Step::Done(Some(Message::with("done.deleteview_kept", vec![name])))
            }
            _ => unexpected(),
        }
    }

    /// Deletes the view `name` (with id `id`) with the message `plain` when no sheet shows it;
    /// otherwise asks first.
    pub(crate) fn start(
        &mut self,
        doc: &mut Document,
        name: String,
        id: u64,
        plain: &'static str,
    ) -> Step {
        let placed = placed_on(doc, id);
        if placed.sheets.is_empty() {
            return delete(doc, &name, id, plain);
        }
        let sheets = placed.sheets.join(", ");
        let prompt = Message::with(
            "prompt.deleteview.placed",
            vec![name.clone(), sheets, placed.details.to_string()],
        );
        self.asked = Some((name, id, plain));
        Step::Ask(Request {
            prompt,
            options: vec![YES, NO],
            ..Request::new("prompt.deleteview.placed", Kind::Choice)
        })
    }
}

/// Deletes the view `name` (with id `id`) and reports the sheets it was on.
fn delete(doc: &mut Document, name: &str, id: u64, plain: &'static str) -> Step {
    let sheets = placed_on(doc, id).sheets.len();
    if !doc.delete_view(name) {
        return unexpected();
    }
    if sheets == 0 {
        Step::Done(Some(Message::with(plain, vec![name.to_owned()])))
    } else {
        Step::Done(Some(Message::with(
            "done.deleteview_on_sheets",
            vec![name.to_owned(), sheets.to_string()],
        )))
    }
}

/// Where a view is placed: the sheets whose details show it, named by their numbers (or names), and
/// the clone sheet folders with sheets showing it, named by their folder; and how many details show it.
struct Placed {
    sheets: Vec<String>,
    details: usize,
}

fn placed_on(doc: &Document, id: u64) -> Placed {
    let mut sheets: Vec<String> = doc
        .sheets_showing(id)
        .into_iter()
        .filter_map(|sheet| doc.layout(sheet).map(sheet_label))
        .collect();
    sheets.extend(
        doc.clone_sheet_folders()
            .iter()
            .filter(|folder| folder.sheets.iter().any(|sheet| sheet.view == id))
            .map(|folder| folder.folder.clone()),
    );
    Placed {
        sheets,
        details: doc.details_showing(id).len(),
    }
}

/// A sheet's number, or its name when it has none.
fn sheet_label(layout: &Layout) -> String {
    layout
        .number()
        .filter(|number| !number.is_empty())
        .map_or_else(|| layout.name.clone(), str::to_owned)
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
            depends_on: None,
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

    /// A layout with one detail made from its corners, which shows a view made for it. Returns the
    /// document, the view's name and id, and the detail's target and scale.
    fn placed_view() -> (Document, String, u64, [f64; 3], Option<f64>) {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Detail", "20,20", "220,170", ""]);
        let sheet = doc.space().expect("a sheet is open");
        let (detail, _) = doc.details_on(sheet).remove(0);
        let id = detail.view.expect("a view");
        let name = doc.view_by_id(id).expect("the view").name.clone();
        (doc, name, id, detail.target, detail.scale)
    }

    #[test]
    fn a_placed_view_asks_and_yes_deletes_it_and_the_detail_keeps_its_picture() {
        let (mut doc, name, id, target, scale) = placed_view();
        let sheet = doc.space().expect("a sheet is open");
        // Without an answer the view stays: the command is asking.
        run(&mut doc, &["DeleteView", name.as_str()]);
        assert!(doc.saved_view(&name).is_some(), "not deleted before Yes");
        run(&mut doc, &["DeleteView", name.as_str(), "Yes"]);
        assert!(doc.view_by_id(id).is_none());
        let (detail, _) = doc.details_on(sheet).remove(0);
        assert_eq!(detail.view, None, "the link is gone");
        assert_eq!(detail.target, target);
        assert_eq!(detail.scale, scale);
        // One undo brings the view and its link back.
        assert!(doc.undo());
        assert_eq!(doc.view_by_id(id).expect("back").name, name);
        assert_eq!(doc.details_on(sheet).remove(0).0.view, Some(id));
    }

    #[test]
    fn a_placed_view_kept_on_no_stays_with_its_link() {
        let (mut doc, name, id, _, _) = placed_view();
        let sheet = doc.space().expect("a sheet is open");
        run(&mut doc, &["DeleteView", name.as_str(), "No"]);
        assert!(doc.view_by_id(id).is_some());
        assert_eq!(doc.details_on(sheet).remove(0).0.view, Some(id));
    }

    #[test]
    fn deleting_a_parent_hands_its_look_to_the_dependent_and_undo_restores_the_link() {
        let mut doc = Document::default();
        let mut plan = view("Plan");
        plan.scale = Some(0.02);
        plan.style = Some("Sketch".to_owned());
        plan.hidden_layers = Some(vec![3]);
        plan.sun = Some([45.0, 30.0]);
        doc.save_view(plan);
        let parent = doc.saved_view("Plan").expect("the parent").id;
        run(&mut doc, &["DependentView", "Plan", "Crop"]);
        let dependent = doc.saved_view("Crop").expect("the dependent").id;
        let before = doc.effective_view(dependent).expect("shown before");

        run(&mut doc, &["DeleteView", "Plan"]);
        assert!(doc.saved_view("Plan").is_none());
        let after = doc.effective_view(dependent).expect("shown after");
        assert_eq!(after.scale, before.scale);
        assert_eq!(after.style, before.style);
        assert_eq!(after.hidden_layers, before.hidden_layers);
        assert_eq!(after.sun, before.sun);
        assert_eq!(after.distance, before.distance);
        assert_eq!(after.target, before.target);
        assert_eq!(after.name, "Crop");
        let kept = doc.view_by_id(dependent).expect("the dependent stays");
        assert_eq!(kept.depends_on, None);
        assert_eq!(kept.scale, Some(0.02));

        // One undo brings the parent back and the dependent's link with it.
        assert!(doc.undo());
        assert_eq!(doc.saved_view("Plan").expect("back").id, parent);
        assert_eq!(
            doc.view_by_id(dependent).expect("kept").depends_on,
            Some(parent)
        );
    }

    #[test]
    fn a_view_a_sheet_shows_is_still_deleted_with_the_count_and_undo_brings_it_back() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        let title_block = doc.layouts()[0].id;
        let level = doc.add_level("Ground", 0.0).expect("a level");
        doc.save_view(view("Plan"));
        let base = doc.saved_view("Plan").expect("the set-up view").id;
        doc.add_clone_view_folder("Views", base, &[level], false)
            .expect("the view folder is made");
        doc.add_clone_sheet_folder("Floors", "Views", title_block, &[level])
            .expect("the folder is made");
        // The folder's sheet shows the clone view folder's view for its level, `Views, Ground`.
        let shown = doc.clone_sheet_folders()[0].sheets[0].view;
        let name = doc.view_by_id(shown).expect("the view").name.clone();
        let processor = run(&mut doc, &["DeleteView", name.as_str(), "Yes"]);
        assert!(processor.log().last().unwrap().contains('1'));
        assert!(doc.view_by_id(shown).is_none());
        assert!(doc.undo());
        assert_eq!(doc.view_by_id(shown).expect("back").name, name);
    }
}
