//! A table's grip: the anchor of a placed table, at the baseline of its first line, which is its
//! top left. Dragging it moves the whole table; its lines and cells stay as they are.

use curva_document::annotation::{Annotation, Text};
use curva_document::schedule::TABLE_KEY;
use curva_document::{Document, Shape};
use curva_kernel::Point;

/// The text of a placed table, if the object is one.
fn table_text(doc: &Document, id: u64) -> Option<&Text> {
    let object = doc.state().object(id)?;
    let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
        return None;
    };
    object.user_text.contains_key(TABLE_KEY).then_some(text)
}

/// The anchors of the selected tables, each with its table.
pub(crate) fn selected_points(doc: &Document) -> Vec<(u64, Point)> {
    doc.selection()
        .into_iter()
        .filter_map(|id| table_text(doc, id).map(|text| (id, text.origin)))
        .collect()
}

/// Moves a placed table's anchor from `from` to `to`, as one undo step. False when the object is
/// not a table, its anchor is not at `from`, or nothing moves.
pub(crate) fn move_origin(doc: &mut Document, id: u64, from: Point, to: Point) -> bool {
    let Some(text) = table_text(doc, id) else {
        return false;
    };
    if text.origin != from || from == to {
        return false;
    }
    let mut moved = text.clone();
    moved.origin = to;
    let before = doc.state().clone();
    doc.replace_shape(id, Shape::Annotation(Annotation::Text(moved)));
    doc.record_change(before);
    true
}

/// Whether an object is a placed table.
pub(crate) fn is_table(doc: &Document, id: u64) -> bool {
    table_text(doc, id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::annotation::TextAlign;

    fn note(doc: &mut Document) -> u64 {
        let style = doc.current_annotation_style();
        doc.add_shape(Shape::Annotation(Annotation::Text(Text {
            content: "Name".to_owned(),
            origin: [1000.0, 2000.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::Left,
            style,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
        })))
    }

    #[test]
    fn a_selected_table_shows_its_anchor_and_moves_as_one_step() {
        let mut doc = Document::default();
        let id = note(&mut doc);
        doc.set_user_text(&[id], TABLE_KEY, "1");
        assert!(selected_points(&doc).is_empty());
        doc.select(&[id]);
        assert_eq!(selected_points(&doc), vec![(id, [1000.0, 2000.0, 0.0])]);
        let (from, to) = ([1000.0, 2000.0, 0.0], [3000.0, 500.0, 0.0]);
        assert!(move_origin(&mut doc, id, from, to));
        assert_eq!(table_text(&doc, id).map(|t| t.origin), Some(to));
        doc.undo();
        assert_eq!(table_text(&doc, id).map(|t| t.origin), Some(from));
    }

    #[test]
    fn a_note_that_is_not_a_table_has_no_anchor_and_does_not_move() {
        let mut doc = Document::default();
        let id = note(&mut doc);
        doc.select(&[id]);
        assert!(!is_table(&doc, id));
        assert!(selected_points(&doc).is_empty());
        assert!(!move_origin(
            &mut doc,
            id,
            [1000.0, 2000.0, 0.0],
            [0.0, 0.0, 0.0]
        ));
    }
}
