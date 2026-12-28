//! `DeleteLayout`: deletes the sheet being worked on, with its details. It asks first, and names
//! the views its details show: those views stay in the Views panel (spec `layouts-and-views-panels.md`
//! §3). One undo step, which brings the sheet back with its details.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const YES: &str = "Yes";
const NO: &str = "No";

/// The running command.
#[derive(Default)]
pub struct DeleteLayout {
    /// The sheet asked about, while the command waits for Yes or No.
    asked: Option<u64>,
}

impl Command for DeleteLayout {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if let Some(id) = self.asked.take() {
            return match answer {
                Some(Answer::Option(YES)) => delete(doc, id),
                Some(Answer::Option(NO)) => {
                    Step::Done(Some(Message::new("done.deletelayout_kept")))
                }
                _ => unexpected(),
            };
        }
        let Some(id) = doc.space().filter(|id| doc.layout(*id).is_some()) else {
            return Step::Failed(Message::new("error.deletelayout_no_layout"));
        };
        let Some(layout) = doc.layout(id) else {
            return unexpected();
        };
        let name = sheet_name(layout);
        let details = layout.details.len().to_string();
        let mut views: Vec<String> = Vec::new();
        for detail in &layout.details {
            if let Some(view) = doc.detail_view(id, detail.frame) {
                if !views.contains(&view.name) {
                    views.push(view.name.clone());
                }
            }
        }
        let prompt = if views.is_empty() {
            Message::with("prompt.deletelayout.none", vec![name, details])
        } else {
            Message::with(
                "prompt.deletelayout.views",
                vec![name, details, views.join(", ")],
            )
        };
        self.asked = Some(id);
        Step::Ask(Request {
            prompt,
            options: vec![YES, NO],
            ..Request::new("prompt.deletelayout.none", Kind::Choice)
        })
    }
}

/// Deletes the sheet `id` and everything on it; its views stay in the Views panel.
fn delete(doc: &mut Document, id: u64) -> Step {
    let Some(name) = doc.layout(id).map(sheet_name) else {
        return unexpected();
    };
    doc.delete_layout(id);
    Step::Done(Some(Message::with("done.deletelayout", vec![name])))
}

/// A sheet's number, or its name when it has none.
fn sheet_name(layout: &curva_document::layouts::Layout) -> String {
    layout
        .number()
        .filter(|number| !number.is_empty())
        .map_or_else(|| layout.name.clone(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn deleting_a_layout_names_its_views_and_undo_brings_it_back_with_its_details() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Detail", "20,20", "220,170", ""]);
        run(&mut doc, &["Detail", "300,60", "500,200", ""]);
        let sheet = doc.space().expect("a sheet is open");
        assert_eq!(doc.views().len(), 2, "each detail has its view");
        // Without an answer the sheet stays: the command is asking.
        run(&mut doc, &["DeleteLayout"]);
        assert_eq!(doc.layouts().len(), 1);
        run(&mut doc, &["DeleteLayout", "Yes"]);
        assert!(doc.layouts().is_empty());
        assert_eq!(doc.views().len(), 2, "the views stay in the Views panel");
        assert!(doc.undo());
        assert_eq!(doc.layouts().len(), 1);
        assert_eq!(doc.details_on(sheet).len(), 2, "the details come back");
    }

    #[test]
    fn a_layout_is_kept_when_the_answer_is_no() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["DeleteLayout", "No"]);
        assert_eq!(doc.layouts().len(), 1);
    }

    #[test]
    fn nothing_is_deleted_without_a_sheet_open() {
        let mut doc = Document::default();
        run(&mut doc, &["DeleteLayout", "Yes"]);
        assert!(doc.layouts().is_empty());
    }
}
