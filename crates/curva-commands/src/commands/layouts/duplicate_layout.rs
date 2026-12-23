//! `DuplicateLayout`: a copy of the layout being worked on, with its title block and its annotation, but none of its
//! details, so the new sheet is set up with details of its own (spec `layouts-and-views-panels.md` §3).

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
        // As CopyLayout: a named sheet's copy takes the next number after its name.
        let name = if layout.name.is_empty() {
            String::new()
        } else {
            let mut n = 2;
            while doc
                .layouts()
                .iter()
                .any(|l| l.name == format!("{} {n}", layout.name))
            {
                n += 1;
            }
            format!("{} {n}", layout.name)
        };
        match doc.duplicate_layout(layout.id, name) {
            Some(copy) => {
                doc.set_space(Some(copy));
                Step::Done(Some(Message::new("done.duplicatelayout")))
            }
            None => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::layouts::PAPER_SIZES;
    use curva_document::{Document, layout_folders};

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
