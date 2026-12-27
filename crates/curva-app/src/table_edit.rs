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

/// The outline of a table's box with its anchor at `at`, for the drag to show. It is an estimate:
/// the table's lines at the text's height, the widest line for the width, as the table's own layout
/// is not known here. The box hangs below the anchor, as the table's first line does.
pub(crate) fn outline_at(doc: &Document, id: u64, at: Point) -> Option<Vec<Point>> {
    let text = table_text(doc, id)?;
    let lines = text.content.lines().count().max(1) as f64;
    let widest = text
        .content
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
        .max(1) as f64;
    let width = widest * text.height * 0.6;
    let height = lines * text.height * 1.2;
    let [x, y, z] = at;
    Some(vec![
        [x, y, z],
        [x + width, y, z],
        [x + width, y - height, z],
        [x, y - height, z],
    ])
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
            leader: None,
            total_rows: 0,
        })))
    }

    #[test]
    fn a_table_drag_shows_a_box_that_follows_the_pointer() {
        let mut doc = Document::default();
        let id = note(&mut doc);
        doc.set_user_text(&[id], TABLE_KEY, "1");
        let at = [3000.0, 500.0, 0.0];
        let outline = outline_at(&doc, id, at).expect("a table has an outline");
        assert_eq!(outline.len(), 4);
        assert_eq!(outline[0], at);
        assert!(
            outline[1][0] > at[0],
            "the box runs to the right of the anchor"
        );
        assert!(outline[2][1] < at[1], "the box hangs below the anchor");
        assert!(outline_at(&doc, 999, at).is_none());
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
