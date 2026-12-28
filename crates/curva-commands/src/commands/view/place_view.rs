//! `PlaceView`: puts a saved view on a layout at its scale, as a detail on the layout that shows it,
//! in the layout's first free space. A view can sit on several layouts. One undo step.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct PlaceView {
    /// The view being placed, once it is named.
    view: Option<String>,
}

impl Command for PlaceView {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        // Enter on the layout step takes the open layout, as a typed empty name does.
        let answer = match answer {
            Some(Answer::Empty) => Some(Answer::Path(String::new())),
            other => other,
        };
        match (self.view.take(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.placeview.view", Kind::Path)),
            (None, Some(Answer::Path(name))) => match doc.saved_view(name.trim()) {
                Some(view) => {
                    self.view = Some(view.name.clone());
                    Step::Ask(Request {
                        allow_empty: true,
                        ..Request::new("prompt.placeview.layout", Kind::Path)
                    })
                }
                None => Step::Failed(Message::with("error.no_view", vec![name.trim().to_owned()])),
            },
            (Some(name), Some(Answer::Path(layout))) => {
                let Some(view) = doc.saved_view(&name).map(|v| v.id) else {
                    return Step::Failed(Message::with("error.no_view", vec![name]));
                };
                let sheet = match layout.trim() {
                    "" => match doc.space() {
                        Some(open) => open,
                        None => return Step::Failed(Message::new("error.placeview_no_layout")),
                    },
                    typed => match doc
                        .layouts()
                        .iter()
                        .find(|l| l.name.eq_ignore_ascii_case(typed))
                    {
                        Some(found) => found.id,
                        None => {
                            return Step::Failed(Message::with(
                                "error.placeview_no_such_layout",
                                vec![typed.to_owned()],
                            ));
                        }
                    },
                };
                let sheet_name = doc
                    .layout(sheet)
                    .map(|l| l.name.clone())
                    .unwrap_or_default();
                // The scale that would fit, worked out before the frame is placed; placed at the view's
                // own scale either way, so the note only says what would fit.
                let fit = doc.view_fit_scale(view, sheet);
                match doc.place_view(view, sheet) {
                    Some(_) => Step::Done(Some(match fit {
                        Some(scale) => Message::with(
                            "done.placed_view_does_not_fit",
                            vec![curva_document::layouts::scale_text(scale)],
                        ),
                        None => Message::with("done.placeview", vec![name, sheet_name]),
                    })),
                    None => Step::Failed(Message::with("error.placeview_full", vec![sheet_name])),
                }
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::layouts::paper_size;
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
            scale: Some(0.02),
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn placing_a_view_makes_one_detail_showing_it_and_undo_removes_it() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let plan = doc.saved_view("Plan").unwrap().id;
        let sheet = doc.add_layout("Ground".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        run(&mut doc, &["PlaceView", "Plan", ""]);
        let details = doc.details_on(sheet);
        assert_eq!(details.len(), 1);
        assert_eq!(details[0].0.view, Some(plan));
        assert_eq!(details[0].0.scale, Some(0.02));
        assert!(doc.undo());
        assert!(doc.details_on(sheet).is_empty());
    }

    #[test]
    fn a_view_can_be_placed_on_a_second_sheet_by_name() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let plan = doc.saved_view("Plan").unwrap().id;
        let first = doc.add_layout("One".to_owned(), paper_size("A3").unwrap(), true);
        let second = doc.add_layout("Two".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(first));
        run(&mut doc, &["PlaceView", "Plan", ""]);
        run(&mut doc, &["PlaceView", "Plan", "Two"]);
        assert_eq!(doc.details_on(second).len(), 1);
        assert_eq!(doc.sheets_showing(plan).len(), 2);
    }

    #[test]
    fn placing_needs_a_layout_open_or_named() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        run(&mut doc, &["PlaceView", "Plan", ""]);
        assert!(doc.layouts().is_empty());
        assert!(
            doc.sheets_showing(doc.saved_view("Plan").unwrap().id)
                .is_empty()
        );
    }

    #[test]
    fn a_view_that_fits_its_sheet_gives_no_note() {
        let mut doc = Document::default();
        let mut plan = view("Plan");
        plan.crop = Some(curva_document::ViewCrop {
            min: [0.0, 0.0],
            max: [3_000.0, 2_000.0],
        });
        doc.save_view(plan);
        let sheet = doc.add_layout("Ground".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let processor = run(&mut doc, &["PlaceView", "Plan", ""]);
        assert_eq!(doc.details_on(sheet).len(), 1);
        assert!(
            !processor
                .log()
                .iter()
                .any(|line| line.contains("would fit"))
        );
    }

    #[test]
    fn a_view_too_big_for_its_sheet_is_placed_and_the_note_gives_the_scale_that_fits() {
        let mut doc = Document::default();
        let mut plan = view("Plan");
        // 30 m across and up at 1:50 is 600 mm on paper: far more than an A3 sheet.
        plan.crop = Some(curva_document::ViewCrop {
            min: [0.0, 0.0],
            max: [30_000.0, 30_000.0],
        });
        doc.save_view(plan);
        let sheet = doc.add_layout("Ground".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let processor = run(&mut doc, &["PlaceView", "Plan", ""]);
        // Placed at the view's own scale, as it is.
        let details = doc.details_on(sheet);
        assert_eq!(details.len(), 1);
        assert_eq!(details[0].0.scale, Some(0.02));
        // The usable height of an A3 landscape sheet is 277 mm: 267 mm of model at 1:113 fits it.
        assert!(
            processor.log().iter().any(|line| line.contains("1:113")),
            "log: {:?}",
            processor.log()
        );
    }
}
