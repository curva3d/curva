//! The views a layout holds, for the warning Delete gives before a layout goes (spec
//! `layouts-and-views-panels.md` §3): the views stay in the Views panel, and the warning says which.

use super::Document;

impl Document {
    /// The names of the views the layout's details show, each once, in their order on the sheet.
    /// A detail with no view is left out.
    #[must_use]
    pub fn views_on_layout(&self, layout: u64) -> Vec<String> {
        let Some(found) = self.state.layouts.iter().find(|l| l.id == layout) else {
            return Vec::new();
        };
        let mut names: Vec<String> = Vec::new();
        for detail in &found.details {
            if let Some(view) = self.detail_view(detail.frame)
                && !names.contains(&view.name)
            {
                names.push(view.name.clone());
            }
        }
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::{Detail, paper_size};
    use crate::{SavedView, Shape};
    use curva_kernel::Curve;

    fn view(doc: &mut Document, name: &str) -> u64 {
        doc.save_view(SavedView {
            crop: None,
            id: 0,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: None,
            look: None,
            display: None,
            section_cut: None,
        });
        doc.saved_view(name).unwrap().id
    }

    fn detail_on(doc: &mut Document, sheet: u64, at: f64) -> u64 {
        doc.set_space(Some(sheet));
        let line = Curve::line([at, 0.0, 0.0], [at + 10.0, 0.0, 0.0]).unwrap();
        let frame = doc.add_shape(Shape::Curve(line));
        doc.set_space(None);
        doc.add_detail(
            sheet,
            Detail {
                crop: None,
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 5.0,
                scale: None,
                display: "Shaded".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        frame
    }

    #[test]
    fn a_layout_lists_each_view_its_details_show_once_and_skips_empty_details() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        let plan = view(&mut doc, "Ground plan");
        let section = view(&mut doc, "Section A");
        let f1 = detail_on(&mut doc, sheet, 0.0);
        let f2 = detail_on(&mut doc, sheet, 20.0);
        let f3 = detail_on(&mut doc, sheet, 40.0);
        assert!(doc.link_detail_to_view(f1, Some(plan)));
        assert!(doc.link_detail_to_view(f2, Some(section)));
        assert!(doc.link_detail_to_view(f3, Some(plan)));
        assert_eq!(doc.views_on_layout(sheet), ["Ground plan", "Section A"]);
        assert!(doc.views_on_layout(99).is_empty());
    }
}
