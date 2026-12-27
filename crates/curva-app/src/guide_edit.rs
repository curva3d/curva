//! A guide's ends: the grips on a straight guide's line. Dragging one end moves it; the line
//! follows the pointer, and the other end stays where it is.

use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point, gap};

/// The user text key a guide keeps its label under (`LABEL_KEY` in the guide command).
const LABEL_KEY: &str = ".curva.va.guide.label";

/// The two ends of a guide, if the object is a labelled straight line.
fn ends(doc: &Document, id: u64) -> Option<(Point, Point)> {
    let object = doc.state().objects.iter().find(|o| o.id == id)?;
    if !object.user_text.contains_key(LABEL_KEY) {
        return None;
    }
    let Shape::Curve(curve) = &object.shape else {
        return None;
    };
    let [start, middle, end]: [Point; 3] = curve.divided(2).ok()?.try_into().ok()?;
    let straight = gap(
        middle,
        [
            (start[0] + end[0]) / 2.0,
            (start[1] + end[1]) / 2.0,
            (start[2] + end[2]) / 2.0,
        ],
    ) < 1.0;
    straight.then_some((start, end))
}

/// The ends of the selected guides, each with its guide's id.
pub(crate) fn selected_points(doc: &Document) -> Vec<(u64, Point)> {
    doc.selection()
        .into_iter()
        .filter_map(|id| ends(doc, id).map(|(a, b)| [(id, a), (id, b)]))
        .flatten()
        .collect()
}

/// Moves a guide's end from `from` to `to`, as one undo step. False when the object is not a
/// guide, `from` is not one of its ends, or the guide would be left without length.
pub(crate) fn move_point(doc: &mut Document, id: u64, from: Point, to: Point) -> bool {
    let Some((start, end)) = ends(doc, id) else {
        return false;
    };
    if from != start && from != end || from == to {
        return false;
    }
    let line = if from == start {
        Curve::line(to, end)
    } else {
        Curve::line(start, to)
    };
    let Ok(line) = line else {
        return false;
    };
    let before = doc.state().clone();
    doc.replace_shape(id, Shape::Curve(line));
    doc.refresh_history();
    doc.record_change(before);
    true
}

/// What the drag shows while it lasts: the guide with the moved end, as a line.
pub(crate) fn preview(doc: &Document, id: u64, from: Point, to: Point) -> Vec<Curve> {
    let Some((start, end)) = ends(doc, id) else {
        return Vec::new();
    };
    let line = if from == start {
        Curve::line(to, end)
    } else if from == end {
        Curve::line(start, to)
    } else {
        return Vec::new();
    };
    line.ok().into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;

    fn guide(doc: &mut Document, from: Point, to: Point) -> u64 {
        let id = doc.add_shape(Shape::Curve(Curve::line(from, to).expect("a line")));
        doc.add_user_text(id, &[(LABEL_KEY.to_owned(), "A".to_owned())]);
        id
    }

    #[test]
    fn a_selected_guide_shows_its_ends_and_one_moves_as_one_undo_step() {
        let mut doc = Document::default();
        let at = guide(&mut doc, [0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]);
        assert!(selected_points(&doc).is_empty());
        doc.select(&[at]);
        assert_eq!(selected_points(&doc).len(), 2);
        assert_eq!(preview(&doc, at, [0.0; 3], [0.0, 2000.0, 0.0]).len(), 1);
        assert!(move_point(&mut doc, at, [0.0; 3], [0.0, 2000.0, 0.0]));
        assert_eq!(
            ends(&doc, at),
            Some(([0.0, 2000.0, 0.0], [10000.0, 0.0, 0.0]))
        );
        assert!(doc.undo());
        assert_eq!(ends(&doc, at), Some(([0.0; 3], [10000.0, 0.0, 0.0])));
    }

    #[test]
    fn a_line_without_a_label_is_not_a_guide() {
        let mut doc = Document::default();
        let id = doc.add_shape(Shape::Curve(
            Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).expect("a line"),
        ));
        doc.select(&[id]);
        assert!(selected_points(&doc).is_empty());
        assert!(!move_point(&mut doc, id, [0.0; 3], [0.0, 1000.0, 0.0]));
    }
}
