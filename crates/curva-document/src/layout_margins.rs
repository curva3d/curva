//! A sheet's drawing margins (spec `layouts-and-views-panels.md` §3): four distances in
//! millimetres from the paper's edges, left, top, right and bottom, that the sheet's drawing
//! border is kept inside. They are the sheet's own; the print margin is not touched.

use crate::Document;

impl Document {
    /// Sets the drawing margins of layout `id`: left, top, right and bottom, in millimetres. False
    /// when there is no such layout. One undo step.
    pub fn set_layout_margins(&mut self, id: u64, margins: [f64; 4]) -> bool {
        if self.layout(id).is_none() {
            return false;
        }
        self.styles_edit(|doc| {
            if let Some(layout) = doc.state.layouts.iter_mut().find(|l| l.id == id) {
                layout.margins = margins;
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layouts::PaperUnit;

    #[test]
    fn a_sheet_keeps_its_drawing_margins_and_none_is_the_default() {
        let mut doc = Document::default();
        let id = doc.add_layout_sized("A".to_owned(), [420.0, 297.0], PaperUnit::Millimetres);
        assert_eq!(doc.layout(id).unwrap().margins, [0.0; 4]);
        let margins = [20.0, 10.0, 10.0, 10.0];
        assert!(doc.set_layout_margins(id, margins));
        assert_eq!(doc.layout(id).unwrap().margins, margins);
        assert!(!doc.set_layout_margins(999, margins));
        assert!(doc.undo(), "the margins are one undo step");
        assert_eq!(doc.layout(id).unwrap().margins, [0.0; 4]);
    }
}
