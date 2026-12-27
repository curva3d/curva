//! Which sheets show a saved view: the sheets with a detail placed from it. Deleting a view says
//! these sheets, since their details keep their picture and lose the link to the view.

use crate::Document;

impl Document {
    /// The ids of the sheets with a detail that shows `view`, in the sheets' order.
    #[must_use]
    pub fn sheet_ids_showing_view(&self, view: u64) -> Vec<u64> {
        self.state
            .layouts
            .iter()
            .filter(|layout| {
                layout
                    .details
                    .iter()
                    .any(|detail| self.state.detail_views.get(&detail.frame) == Some(&view))
            })
            .map(|layout| layout.id)
            .collect()
    }

    /// The names of the sheets with a detail that shows `view`, in the sheets' order.
    #[must_use]
    pub fn sheets_showing_view(&self, view: u64) -> Vec<String> {
        self.state
            .layouts
            .iter()
            .filter(|layout| {
                layout
                    .details
                    .iter()
                    .any(|detail| self.state.detail_views.get(&detail.frame) == Some(&view))
            })
            .map(|layout| layout.name.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{Document, SavedView};
    use curva_kernel::Curve;

    fn save_top_view(doc: &mut Document, name: &str) -> u64 {
        doc.save_view(SavedView {
            crop: None,
            id: 0,
            look: None,
            display: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 4000.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: Some(0.01),
            section_cut: None,
        });
        doc.saved_view(name).unwrap().id
    }

    /// A sheet called `name` with one detail placed from `view`; returns the sheet.
    fn sheet_with_view(doc: &mut Document, name: &str, view: u64) -> u64 {
        let paper = crate::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout(name.to_owned(), paper, true);
        doc.set_space(Some(sheet));
        let outline = Curve::polyline(
            vec![
                [20.0, 20.0, 0.0],
                [120.0, 20.0, 0.0],
                [120.0, 100.0, 0.0],
                [20.0, 100.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let frame = doc.add(outline);
        doc.set_space(None);
        doc.place_view_on_layout(view, sheet, frame).unwrap();
        sheet
    }

    #[test]
    fn a_view_shows_on_the_sheets_its_details_are_placed_on() {
        let mut doc = Document::default();
        let plan = save_top_view(&mut doc, "Plan");
        let other = save_top_view(&mut doc, "Section");
        sheet_with_view(&mut doc, "Sheet 1", plan);
        assert_eq!(doc.sheets_showing_view(plan), vec!["Sheet 1".to_owned()]);
        assert!(doc.sheets_showing_view(other).is_empty());
    }

    #[test]
    fn deleting_a_placed_view_keeps_its_detail_and_no_sheet_shows_it() {
        let mut doc = Document::default();
        let plan = save_top_view(&mut doc, "Plan");
        let sheet = sheet_with_view(&mut doc, "Sheet 1", plan);
        assert!(doc.delete_view("Plan"));
        assert!(doc.sheets_showing_view(plan).is_empty());
        assert_eq!(doc.layout(sheet).unwrap().details.len(), 1);
    }
}
