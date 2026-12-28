//! Undo for a drag on a number. A drag of many frames is one undo step, and a typed value is one too. The panels'
//! changes go through [`DragSteps::change`]; each frame the pointer and Escape are read through
//! [`DragSteps::observe`], which ends a drag when the pointer is let go.

use crate::Document;
use crate::state::State;

/// The undo state of the panels' changes.
#[derive(Default)]
pub struct DragSteps {
    /// The drag under way: the undo mark and the state before its first change.
    open: Option<(usize, State)>,
    /// Whether the pointer was down at the last frame.
    down: bool,
}

impl DragSteps {
    /// Makes a change from a panel. It joins a drag under way; a change while the pointer is down starts one; any other
    /// change is one undo step.
    pub fn change(&mut self, doc: &mut Document, edit: impl FnOnce(&mut Document)) {
        if self.open.is_some() {
            edit(doc);
            doc.touch();
            return;
        }
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        let styles = doc.view_styles().to_vec();
        let views = doc.views().to_vec();
        edit(doc);
        // A level change also adds or removes clone views, which the step keeps with the state.
        let views_changed = doc.views() != views.as_slice();
        if doc.state() == &before && !views_changed {
            return;
        }
        if self.down {
            doc.touch();
            self.open = Some((mark, before));
        } else if views_changed {
            let styles = doc.kept_styles(styles);
            let views = doc.kept_views(views);
            doc.record_before(before, styles, views);
        } else {
            doc.record_change(before);
        }
    }

    /// Called once a frame, with whether the pointer is down and whether Escape was pressed. A drag ends when the pointer
    /// is let go and becomes one undo step; Escape during it puts the value back as it was before it.
    pub fn observe(&mut self, doc: &mut Document, down: bool, escape: bool) {
        if let Some((mark, before)) = self.open.take() {
            if !down {
                doc.squash_undo(mark, before);
            } else if escape {
                doc.restore(before);
            } else {
                self.open = Some((mark, before));
            }
        }
        self.down = down;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The current layer's print width, which the panels' rows set.
    fn width(doc: &Document) -> Option<f64> {
        let layer = doc.state().current_layer;
        doc.state()
            .layers
            .iter()
            .find(|l| l.id == layer)
            .and_then(|l| l.print_width)
    }

    /// Sets the current layer's print width, as a row of the panel does.
    fn set(doc: &mut Document, steps: &mut DragSteps, to: f64) {
        let layer = doc.state().current_layer;
        steps.change(doc, |d| d.set_layer_print_width(layer, Some(to)));
    }

    #[test]
    fn a_drag_of_ten_frames_is_one_undo_that_returns_the_first_value() {
        let mut doc = Document::default();
        let mut steps = DragSteps::default();
        let (start, mark) = (width(&doc), doc.undo_mark());
        steps.observe(&mut doc, true, false);
        // Widths are kept to at most 5 mm, so the drag walks from 0.1 mm to 1 mm.
        for n in 1..=10 {
            set(&mut doc, &mut steps, f64::from(n) / 10.0);
        }
        steps.observe(&mut doc, false, false);
        assert_eq!(width(&doc), Some(1.0));
        assert_eq!(doc.undo_mark(), mark + 1);
        assert!(doc.undo());
        assert_eq!(width(&doc), start);
        assert_eq!(doc.undo_mark(), mark);
    }

    #[test]
    fn two_drags_are_two_undo_steps() {
        let mut doc = Document::default();
        let mut steps = DragSteps::default();
        let mark = doc.undo_mark();
        steps.observe(&mut doc, true, false);
        set(&mut doc, &mut steps, 1.0);
        set(&mut doc, &mut steps, 2.0);
        steps.observe(&mut doc, false, false);
        steps.observe(&mut doc, true, false);
        set(&mut doc, &mut steps, 5.0);
        set(&mut doc, &mut steps, 6.0);
        steps.observe(&mut doc, false, false);
        assert_eq!(doc.undo_mark(), mark + 2);
        assert!(doc.undo());
        assert_eq!(width(&doc), Some(2.0));
    }

    #[test]
    fn a_typed_value_is_one_undo_step() {
        let mut doc = Document::default();
        let mut steps = DragSteps::default();
        let mark = doc.undo_mark();
        steps.observe(&mut doc, false, false);
        set(&mut doc, &mut steps, 3.0);
        assert_eq!(doc.undo_mark(), mark + 1);
    }

    #[test]
    fn escape_during_a_drag_puts_the_old_value_back() {
        let mut doc = Document::default();
        let mut steps = DragSteps::default();
        let (start, mark) = (width(&doc), doc.undo_mark());
        steps.observe(&mut doc, true, false);
        set(&mut doc, &mut steps, 3.0);
        set(&mut doc, &mut steps, 4.0);
        steps.observe(&mut doc, true, true);
        assert_eq!(width(&doc), start);
        assert_eq!(doc.undo_mark(), mark);
    }
}
