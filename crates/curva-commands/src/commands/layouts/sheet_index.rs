//! `SheetIndex`: a table of every layout's number, name, latest revision, its date and title (spec `layouts.md` §4),
//! Serpentine3D's command, as Rhino has none. It follows the layouts as they are added,
//! renamed, reordered or given a `Title` (layout user text).

use crate::commands::annotate::text::usual_height;
use crate::commands::unexpected;
use crate::text::Translations;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::sheet::{Table, TableKind};
use curva_kernel::{Curve, Point};

/// The running command: where the table's top left corner goes, on a layout.
#[derive(Default)]
pub struct SheetIndex;

/// The sheet index placed at `at`, its words in the user's language.
fn index_at(doc: &Document, at: Point) -> Table {
    let words = Translations::english();
    let say = |key: &'static str| words.render(&Message::new(key));
    let [x, y] = doc.work_plane();
    Table {
        at: Text {
            content: String::new(),
            origin: at,
            x,
            y,
            height: usual_height(doc),
            font: None,
            align: TextAlign::Left,
            style: doc.current_annotation_style(),
        },
        kind: TableKind::SheetIndex,
        headings: vec![
            say("sheet.heading.number"),
            say("sheet.heading.sheet"),
            say("sheet.heading.mark"),
            say("sheet.heading.date"),
            say("sheet.heading.title"),
        ],
        title: Some(say("sheet.index_title")),
        unnamed: Some(say("ui.layout.unnamed")),
        width: None,
    }
}

/// Places the sheet index on the open sheet at its top left inside the margins, without asking
/// for a point. An index already on the sheet is selected instead: it follows the sheet, so
/// there is never a second one. False when no sheet is open.
pub fn place_sheet_index(doc: &mut Document) -> bool {
    let Some(sheet) = doc.space() else {
        return false;
    };
    let held = doc.state().objects.iter().find(|object| {
        object.space == Some(sheet)
            && matches!(
                &object.shape,
                curva_document::Shape::Annotation(Annotation::Table(table))
                    if table.kind == TableKind::SheetIndex
            )
    });
    if let Some(id) = held.map(|object| object.id) {
        doc.select(&[id]);
        return true;
    }
    let Some(layout) = doc.layout(sheet) else {
        return false;
    };
    let per_mm = 1.0 / layout.unit.millimetres();
    let margins = super::title_block::margins_of(layout).unwrap_or([20.0, 10.0, 10.0, 10.0]);
    let height = layout.size[1];
    let at: Point = [margins[0] * per_mm, height - margins[1] * per_mm, 0.0];
    let table = index_at(doc, at);
    doc.add_annotation(Annotation::Table(table));
    true
}

impl Command for SheetIndex {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if doc.space().is_none() {
            return Step::Failed(Message::new("error.sheet_only"));
        }
        match answer {
            None => Step::Ask(Request::new("prompt.sheetindex.place", Kind::Point)),
            Some(Answer::Point(at)) => {
                doc.add_annotation(Annotation::Table(index_at(doc, at)));
                Step::Done(Some(Message::with(
                    "done.sheetindex",
                    vec![doc.sheets().len().to_string()],
                )))
            }
            Some(_) => unexpected(),
        }
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some(at) = live.cursor.filter(|_| doc.space().is_some()) else {
            return Vec::new();
        };
        let table = Annotation::Table(index_at(doc, at));
        curva_document::shape::annotation_drawing(&table, doc.state(), doc.space()).lines
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use crate::{Command, Live};
    use curva_document::annotation::Annotation;
    use curva_document::sheet::{Table, TableKind, table_rows};
    use curva_document::{Document, Shape};

    #[test]
    fn a_second_press_keeps_one_index_and_lists_a_sheet_added_since() {
        let mut doc = Document::default();
        let first = doc.add_layout(
            "Plan".to_owned(),
            curva_document::layouts::paper_size("A3").unwrap(),
            true,
        );
        doc.set_space(Some(first));
        assert!(place_sheet_index(&mut doc));
        doc.add_layout(
            "Section".to_owned(),
            curva_document::layouts::paper_size("A3").unwrap(),
            true,
        );
        doc.set_space(Some(first));
        assert!(place_sheet_index(&mut doc));
        let tables: Vec<Table> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Table(t)) => Some(t.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(tables.len(), 1, "a second press adds no table");
        assert_eq!(table_rows(&tables[0], doc.state()).len(), 2);
    }

    #[test]
    fn the_index_lists_every_sheet_and_follows_them() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "Layout", "", "0"]);
        let mut command = super::SheetIndex;
        command.step(&mut doc, None);
        let live = Live {
            cursor: Some([20.0, 280.0, 0.0]),
            number: None,
        };
        assert!(!command.preview(&doc, &live).is_empty());
        run(&mut doc, &["SheetIndex", "20,280"]);
        let table = doc
            .state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Table(t)) => Some(t.clone()),
                _ => None,
            })
            .expect("a table");
        assert_eq!(table.kind, TableKind::SheetIndex);
        assert_eq!(table.headings.len(), 5);
        assert_eq!(table_rows(&table, doc.state()).len(), 2);
        run(&mut doc, &["Layout", "", "0"]);
        assert_eq!(
            table_rows(&table, doc.state()).len(),
            3,
            "a new sheet is listed"
        );
    }

    #[test]
    fn the_index_goes_on_a_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["SheetIndex", "0,0"]);
        assert!(doc.state().objects.is_empty());
    }
}
