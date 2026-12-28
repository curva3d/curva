//! Moving a detail to another sheet (spec `layouts-and-views-panels.md` §3): the detail keeps its
//! view, scale and settings, and its frame goes onto the new sheet with it. The model is not
//! changed.

use crate::Document;

impl Document {
    /// Moves the detail framed by object `frame` to layout `to`. False when `frame` frames no
    /// detail, `to` is not a layout, or the detail is on `to` already.
    pub fn move_detail(&mut self, frame: u64, to: u64) -> bool {
        let Some((from, _)) = self.detail_of(frame) else {
            return false;
        };
        if from == to || self.layout(to).is_none() {
            return false;
        }
        let Some(source) = self.state.layouts.iter_mut().find(|l| l.id == from) else {
            return false;
        };
        let Some(at) = source.details.iter().position(|d| d.frame == frame) else {
            return false;
        };
        // Pushed as it is: unlike a new detail, it does not take the layers that are off in new
        // details, because it keeps the layers it had.
        let detail = source.details.remove(at);
        if let Some(target) = self.state.layouts.iter_mut().find(|l| l.id == to) {
            target.details.push(detail);
        }
        if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == frame) {
            std::sync::Arc::make_mut(object).space = Some(to);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layouts::{Detail, PAPER_SIZES};
    use curva_kernel::Curve;

    /// A model line, and a sheet `source` with one detail framed by a rectangle on it, plus an
    /// empty sheet `target`. Returns the document, the two sheets and the frame's object id.
    fn two_sheets() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10_000.0, 0.0, 0.0]).unwrap());
        let source = doc.add_layout("Plan".to_owned(), PAPER_SIZES[1], true);
        let target = doc.add_layout("Section".to_owned(), PAPER_SIZES[1], true);
        doc.set_space(Some(source));
        let frame = doc.add(Curve::line([20.0, 20.0, 0.0], [220.0, 20.0, 0.0]).unwrap());
        let detail = Detail {
            frame,
            projection: "Top".to_owned(),
            target: [5_000.0, 0.0, 0.0],
            distance: 100.0,
            scale: Some(0.02),
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        };
        doc.add_detail(source, detail);
        doc.set_space(None);
        (doc, source, target, frame)
    }

    #[test]
    fn a_detail_moves_with_its_frame_and_keeps_its_scale() {
        let (mut doc, source, target, frame) = two_sheets();
        assert!(doc.move_detail(frame, target));
        assert!(doc.details_on(source).is_empty());
        let (on, detail) = doc.detail_of(frame).unwrap();
        assert_eq!(on, target);
        assert_eq!(detail.scale, Some(0.02));
        assert_eq!(doc.state().object(frame).unwrap().space, Some(target));
    }

    #[test]
    fn a_move_to_the_same_sheet_or_to_no_sheet_does_nothing() {
        let (mut doc, source, _, frame) = two_sheets();
        assert!(!doc.move_detail(frame, source));
        assert!(!doc.move_detail(frame, 999));
        assert!(!doc.move_detail(12_345, 0));
        assert_eq!(doc.detail_of(frame).map(|(on, _)| on), Some(source));
    }
}
