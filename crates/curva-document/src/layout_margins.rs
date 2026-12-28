//! A sheet's drawing margins (spec `layouts-and-views-panels.md` §3): four distances in
//! millimetres from the paper's edges, left, top, right and bottom, that the sheet's drawing
//! border is kept inside. They are the sheet's own; the print margin is not touched.

use crate::Document;
use crate::layouts::Layout;

impl Layout {
    /// Its drawing margins, left, top, right and bottom, in millimetres.
    #[must_use]
    pub fn margins(&self) -> [f64; 4] {
        self.margins
    }
}

impl Document {
    /// Sets the drawing margins of layout `id`: left, top, right and bottom, in millimetres. False
    /// when there is no such layout.
    pub fn set_layout_margins(&mut self, id: u64, margins: [f64; 4]) -> bool {
        let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        layout.margins = margins;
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
        assert_eq!(doc.layout(id).unwrap().margins(), [0.0; 4]);
        let margins = [20.0, 10.0, 10.0, 10.0];
        assert!(doc.set_layout_margins(id, margins));
        assert_eq!(doc.layout(id).unwrap().margins(), margins);
        assert!(!doc.set_layout_margins(999, margins));
        let other = doc.add_layout_sized("B".to_owned(), [420.0, 297.0], PaperUnit::Millimetres);
        assert_eq!(
            doc.layout(other).unwrap().margins(),
            [0.0; 4],
            "a new sheet has none"
        );
    }

    #[test]
    fn a_copy_of_a_sheet_keeps_its_margins() {
        let mut doc = Document::default();
        let id = doc.add_layout_sized("A".to_owned(), [420.0, 297.0], PaperUnit::Millimetres);
        let margins = [12.0, 12.0, 12.0, 12.0];
        assert!(doc.set_layout_margins(id, margins));
        let copy = doc.copy_layout(id, "A copy".to_owned()).unwrap();
        assert_eq!(doc.layout(copy).unwrap().margins(), margins);
    }
}
