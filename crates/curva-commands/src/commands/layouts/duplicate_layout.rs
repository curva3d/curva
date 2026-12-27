//! `DuplicateLayout`: a copy of the layout being worked on, with its title block, its annotation and its details;
//! each copied detail shows the same view as the original (spec `layouts-and-views-panels.md` §3).

use crate::commands::unexpected;
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct DuplicateLayout;

impl Command for DuplicateLayout {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if answer.is_some() {
            return unexpected();
        }
        let Some(layout) = doc.space().and_then(|id| doc.layout(id)).cloned() else {
            return Step::Failed(Message::new("error.copylayout_no_layout"));
        };
        // As CopyLayout: a named sheet's copy takes the next free number after its name.
        let name = if layout.name.is_empty() {
            String::new()
        } else {
            doc.unused_layout_name(&layout.name)
        };
        match doc.copy_layout(layout.id, name) {
            Some(copy) => {
                doc.set_space(Some(copy));
                Step::Done(Some(Message::new("done.duplicatelayout")))
            }
            None => Step::Failed(Message::new("error.copylayout_failed")),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::layouts::PAPER_SIZES;
    use curva_document::{Document, layout_folders};
    use curva_kernel::Curve;

    /// A sheet numbered A-101 with one cell of its title block, made the open one.
    fn sheet() -> (Document, u64) {
        let mut doc = Document::default();
        let id = doc.add_layout("Plan".to_owned(), PAPER_SIZES[1], true);
        assert!(doc.set_layout_text(id, layout_folders::NUMBER, "A-101"));
        doc.set_space(Some(id));
        doc.add_annotation(Annotation::Text(Text {
            content: "Ground floor".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: TextAlign::Left,
            style: 0,
        }));
        (doc, id)
    }

    fn objects_on(doc: &Document, sheet: u64) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.space == Some(sheet))
            .count()
    }

    /// A model with two lines, and a sheet with one detail framing it, made the open one.
    fn sheet_with_detail() -> Document {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10_000.0, 0.0, 0.0]).unwrap());
        doc.add(Curve::line([0.0; 3], [0.0, 5_000.0, 0.0]).unwrap());
        run(&mut doc, &["Layout", "", "0", ""]);
        run(&mut doc, &["Detail", "20,20", "220,170"]);
        doc
    }

    #[test]
    fn the_copy_keeps_its_details_each_showing_the_same_view_and_one_undo_removes_it() {
        let mut doc = sheet_with_detail();
        let original = doc.space().unwrap();
        let frames_before = doc.state().objects.len();
        let original_frame = doc.layout(original).unwrap().details[0].frame;
        let view = doc.state().detail_views.get(&original_frame).copied();
        run(&mut doc, &["DuplicateLayout"]);
        let copy = doc.space().unwrap();
        assert_ne!(copy, original);
        // The copy has its own frame for the detail, showing the same view; the original keeps its own.
        assert_eq!(doc.details_on(copy).len(), 1);
        let copy_frame = doc.layout(copy).unwrap().details[0].frame;
        assert_ne!(copy_frame, original_frame);
        assert_eq!(doc.state().detail_views.get(&copy_frame).copied(), view);
        assert!(view.is_some(), "a detail shows a view");
        assert_eq!(objects_on(&doc, copy), 1);
        assert_eq!(doc.details_on(original).len(), 1);
        assert_eq!(objects_on(&doc, original), 1);
        assert_eq!(doc.state().objects.len(), frames_before + 1);
        // One undo takes the copy away.
        assert!(doc.undo());
        assert_eq!(doc.layouts().len(), 1);
        assert_eq!(doc.details_on(original).len(), 1);
        assert!(!doc.state().detail_views.contains_key(&copy_frame));
    }

    #[test]
    fn the_copy_keeps_the_annotation_and_is_the_open_sheet() {
        let (mut doc, original) = sheet();
        run(&mut doc, &["DuplicateLayout"]);
        let copy = doc.space().unwrap();
        assert_ne!(copy, original);
        assert_eq!(objects_on(&doc, copy), 1);
        assert_eq!(objects_on(&doc, original), 1);
        assert!(doc.layout(copy).unwrap().details.is_empty());
    }

    #[test]
    fn the_copy_takes_the_next_name_and_no_number() {
        let (mut doc, original) = sheet();
        let name = doc.layout(original).unwrap().name.clone();
        run(&mut doc, &["DuplicateLayout"]);
        let copy = doc.layout(doc.space().unwrap()).unwrap();
        assert_eq!(copy.name, format!("{name} 2"));
        assert!(copy.number().is_none());
    }

    #[test]
    fn nothing_is_duplicated_without_a_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["DuplicateLayout"]);
        assert!(doc.layouts().is_empty());
    }
}
