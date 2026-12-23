//! The title under each detail on a sheet: the name of the view it shows, the sheet's number and the
//! detail's scale. It is read live, so it follows a renamed view, a renumbered sheet and a changed
//! scale without being typed again.

use crate::Document;
use crate::layouts::{Detail, scale_text};

/// The separator between the parts of a title.
const SEPARATOR: &str = "   ";

impl Document {
    /// The title of `detail` on `layout`: its view's name, the sheet's number and the detail's scale,
    /// each left out when it has none. Empty for a detail that shows no view, on a sheet with no
    /// number, at no scale.
    #[must_use]
    pub fn detail_title(&self, layout: u64, detail: &Detail) -> String {
        let view = self
            .state()
            .detail_views
            .get(&detail.frame)
            .and_then(|id| self.view_by_id(*id))
            .map(|view| view.name.clone());
        let number = self
            .layout(layout)
            .and_then(|sheet| sheet.number())
            .map(str::to_owned);
        let scale = detail.scale.map(scale_text);
        [view, number, scale]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(SEPARATOR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout_folders::NUMBER;
    use crate::views::SavedView;

    fn plan(name: &str) -> SavedView {
        SavedView {
            id: 0,
            look: None,
            display: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: None,
        }
    }

    /// A sheet numbered A-101 with a plan of the ground floor on it, at 1:50.
    fn sheet_with_a_detail() -> (Document, u64) {
        let mut doc = Document::default();
        doc.save_view(plan("Ground floor"));
        let view = doc.saved_view("Ground floor").unwrap().id;
        let paper = crate::layouts::paper_size("A3").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        assert!(doc.set_layout_text(sheet, NUMBER, "A-101"));
        doc.place_view_in_free_space(view, sheet, None, None)
            .unwrap();
        let frame = doc.details_on(sheet)[0].0.frame;
        doc.change_detail(frame, |detail| detail.scale = Some(0.02));
        (doc, sheet)
    }

    #[test]
    fn a_detail_title_has_its_view_its_sheet_number_and_its_scale() {
        let (doc, sheet) = sheet_with_a_detail();
        let detail = doc.details_on(sheet)[0].0.clone();
        assert_eq!(
            doc.detail_title(sheet, &detail),
            "Ground floor   A-101   1:50"
        );
    }

    #[test]
    fn a_detail_title_follows_its_view_and_its_sheet_number() {
        let (mut doc, sheet) = sheet_with_a_detail();
        assert!(doc.rename_view("Ground floor", "Level 0 plan"));
        assert!(doc.set_layout_text(sheet, NUMBER, "A-102"));
        let detail = doc.details_on(sheet)[0].0.clone();
        assert_eq!(
            doc.detail_title(sheet, &detail),
            "Level 0 plan   A-102   1:50"
        );
    }

    #[test]
    fn a_detail_without_a_scale_or_a_number_has_only_its_view() {
        let (mut doc, sheet) = sheet_with_a_detail();
        let frame = doc.details_on(sheet)[0].0.frame;
        doc.change_detail(frame, |detail| detail.scale = None);
        assert!(doc.set_layout_text(sheet, NUMBER, ""));
        let detail = doc.details_on(sheet)[0].0.clone();
        assert_eq!(doc.detail_title(sheet, &detail), "Ground floor");
    }
}
