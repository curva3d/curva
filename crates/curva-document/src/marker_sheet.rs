//! What a section or detail marker shows for the view it points to (spec `layouts-and-views-panels.md`
//! §4). A marker points to one chosen placement of its
//! view: its sheet and the detail frame on it. It shows that sheet's number, "not placed" when the
//! view is on no sheet and the marker has no choice, and "lost its sheet" when the chosen placement
//! is gone. It never jumps to another placement. The section line that stores the choice is built
//! separately; this takes the placement it is given.

use std::collections::BTreeMap;

use crate::Document;
use crate::layouts::Layout;

/// One placement of a view: the sheet it is on, and the detail frame that shows it there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Placement {
    /// The sheet's id.
    pub layout: u64,
    /// The detail frame's id on that sheet.
    pub frame: u64,
}

/// What a marker shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkerSheet {
    /// The sheet's number, or its name when it has no number.
    Sheet(String),
    /// The view is on no sheet, and the marker has no chosen placement.
    NotPlaced,
    /// The chosen placement is gone: its sheet or its detail was deleted, or the view was removed.
    LostSheet,
}

/// Every placement of a view, in the sheets' order.
#[must_use]
pub fn placements_of(
    view: u64,
    layouts: &[Layout],
    detail_views: &BTreeMap<u64, u64>,
) -> Vec<Placement> {
    layouts
        .iter()
        .flat_map(|sheet| {
            sheet
                .details
                .iter()
                .filter(move |detail| detail_views.get(&detail.frame) == Some(&view))
                .map(move |detail| Placement {
                    layout: sheet.id,
                    frame: detail.frame,
                })
        })
        .collect()
}

/// What a marker shows for `view`, given the placement it chose (None when it has not chosen one,
/// in which case the first placement is used).
#[must_use]
pub fn marker_sheet_of(
    view: u64,
    chosen: Option<Placement>,
    layouts: &[Layout],
    detail_views: &BTreeMap<u64, u64>,
) -> MarkerSheet {
    let placed = placements_of(view, layouts, detail_views);
    let picked = match chosen {
        // A chosen placement that is no longer one of the view's is lost; the marker does not
        // move to another one.
        Some(chosen) if placed.contains(&chosen) => chosen,
        Some(_) => return MarkerSheet::LostSheet,
        None => match placed.first() {
            Some(first) => *first,
            None => return MarkerSheet::NotPlaced,
        },
    };
    match layouts.iter().find(|sheet| sheet.id == picked.layout) {
        Some(sheet) => MarkerSheet::Sheet(sheet.number().unwrap_or(sheet.name.as_str()).to_owned()),
        None => MarkerSheet::LostSheet,
    }
}

impl Document {
    /// What a marker shows for `view`, given the placement it chose (see `marker_sheet_of`).
    #[must_use]
    pub fn marker_sheet(&self, view: u64, chosen: Option<Placement>) -> MarkerSheet {
        marker_sheet_of(view, chosen, &self.state.layouts, &self.state.detail_views)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SavedView;
    use crate::layout_folders::NUMBER;
    use crate::layouts::PaperUnit;

    fn sheet(doc: &mut Document, name: &str) -> u64 {
        doc.add_layout_sized(name.to_owned(), [420.0, 297.0], PaperUnit::Millimetres)
    }

    fn view(doc: &mut Document, name: &str) -> u64 {
        doc.save_view(SavedView {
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
            scale: Some(0.02),
            look: None,
            display: None,
        });
        doc.saved_view(name).expect("the view is saved").id
    }

    /// A placement of `view` on `sheet`, through the same call the Views panel uses.
    fn place(doc: &mut Document, view: u64, sheet: u64) -> Placement {
        let frame = doc
            .place_view_in_free_space(view, sheet, None, None)
            .expect("the view fits")
            .frame;
        Placement {
            layout: sheet,
            frame,
        }
    }

    #[test]
    fn a_view_on_no_sheet_with_no_choice_is_not_placed() {
        let mut doc = Document::default();
        let _a = sheet(&mut doc, "A-101");
        let plan = view(&mut doc, "Plan");
        assert_eq!(doc.marker_sheet(plan, None), MarkerSheet::NotPlaced);
    }

    #[test]
    fn with_no_choice_the_first_placement_shows_its_sheet_name() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A-101");
        let b = sheet(&mut doc, "A-102");
        let plan = view(&mut doc, "Plan");
        place(&mut doc, plan, b);
        place(&mut doc, plan, a);
        assert_eq!(
            doc.marker_sheet(plan, None),
            MarkerSheet::Sheet("A-101".into())
        );
    }

    #[test]
    fn a_chosen_placement_shows_its_own_sheet() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A-101");
        let b = sheet(&mut doc, "A-102");
        let plan = view(&mut doc, "Plan");
        place(&mut doc, plan, a);
        let on_b = place(&mut doc, plan, b);
        assert_eq!(
            doc.marker_sheet(plan, Some(on_b)),
            MarkerSheet::Sheet("A-102".into())
        );
    }

    #[test]
    fn a_deleted_detail_loses_its_sheet_and_does_not_jump_to_another() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A-101");
        let b = sheet(&mut doc, "A-102");
        let plan = view(&mut doc, "Plan");
        let on_a = place(&mut doc, plan, a);
        place(&mut doc, plan, b);
        doc.state
            .layouts
            .iter_mut()
            .find(|l| l.id == a)
            .expect("sheet a is there")
            .details
            .clear();
        assert_eq!(doc.marker_sheet(plan, Some(on_a)), MarkerSheet::LostSheet);
    }

    #[test]
    fn a_deleted_layout_loses_its_sheet() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A-101");
        let b = sheet(&mut doc, "A-102");
        let plan = view(&mut doc, "Plan");
        let on_a = place(&mut doc, plan, a);
        place(&mut doc, plan, b);
        doc.delete_layout(a);
        assert_eq!(doc.marker_sheet(plan, Some(on_a)), MarkerSheet::LostSheet);
    }

    #[test]
    fn a_renumbered_sheet_shows_its_new_number_and_keeps_its_placement() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A-101");
        let plan = view(&mut doc, "Plan");
        let on_a = place(&mut doc, plan, a);
        doc.state
            .layouts
            .iter_mut()
            .find(|l| l.id == a)
            .expect("sheet a is there")
            .user_text
            .insert(NUMBER.to_owned(), "A-201".to_owned());
        assert_eq!(
            doc.marker_sheet(plan, Some(on_a)),
            MarkerSheet::Sheet("A-201".into())
        );
    }

    #[test]
    fn a_view_on_two_sheets_with_no_choice_moves_to_the_other_when_one_is_deleted() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A-101");
        let b = sheet(&mut doc, "A-102");
        let plan = view(&mut doc, "Plan");
        place(&mut doc, plan, a);
        place(&mut doc, plan, b);
        doc.delete_layout(a);
        assert_eq!(
            doc.marker_sheet(plan, None),
            MarkerSheet::Sheet("A-102".into())
        );
    }

    #[test]
    fn a_chosen_placement_is_lost_when_its_view_is_deleted() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A-101");
        let plan = view(&mut doc, "Plan");
        let on_a = place(&mut doc, plan, a);
        let _ = doc.delete_view("Plan");
        assert_eq!(doc.marker_sheet(plan, Some(on_a)), MarkerSheet::LostSheet);
    }
}

/// The placement a marker shows for `view`: the one chosen when it is still the view's, else the
/// first; None when the marker shows none.
#[must_use]
pub fn shown_placement(
    view: u64,
    chosen: Option<Placement>,
    layouts: &[Layout],
    detail_views: &BTreeMap<u64, u64>,
) -> Option<Placement> {
    let placed = placements_of(view, layouts, detail_views);
    match chosen {
        Some(chosen) if placed.contains(&chosen) => Some(chosen),
        Some(_) => None,
        None => placed.first().copied(),
    }
}

impl Document {
    /// The text a section mark shows under its divider for `view`: the sheet's number, with the
    /// number of the detail that shows the view before it, as `3 / A-101`. None when the view is on
    /// no sheet.
    #[must_use]
    /// The placements a section line's marker can point to: each sheet its view is on, in the
    /// sheets' order. Empty for a line with no view.
    #[must_use]
    pub fn section_line_placements(&self, object: u64) -> Vec<Placement> {
        let Some(view) = self.section_line(object).and_then(|line| line.view) else {
            return Vec::new();
        };
        placements_of(view, &self.state.layouts, &self.state.detail_views)
    }

    /// What a placement is called in the choice: its detail's number and its sheet's number, or
    /// its name when the sheet has no number.
    #[must_use]
    pub fn placement_label(&self, placement: Placement) -> String {
        let sheet = self
            .layout(placement.layout)
            .map_or_else(String::new, |sheet| {
                sheet
                    .number()
                    .map_or_else(|| sheet.name.clone(), str::to_owned)
            });
        match self.detail_title_of(placement.frame).number {
            Some(number) => format!("{number} / {sheet}"),
            None => sheet,
        }
    }

    /// Points a section line's marker at one of its view's placements, or at the first one when
    /// `placement` is `None`. False when the line is not there or the placement is not one of its
    /// view's. The marker is drawn again.
    pub fn set_section_line_placement(
        &mut self,
        object: u64,
        placement: Option<Placement>,
    ) -> bool {
        if placement.is_some_and(|chosen| !self.section_line_placements(object).contains(&chosen)) {
            return false;
        }
        let Some(line) = self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        else {
            return false;
        };
        line.placement = placement;
        self.draw_section_mark(object);
        true
    }

    pub fn mark_sheet_text(&self, view: u64, chosen: Option<Placement>) -> Option<String> {
        let sheet = match self.marker_sheet(view, chosen) {
            MarkerSheet::Sheet(sheet) => sheet,
            // Said plainly, so the marker never looks finished when it is not.
            MarkerSheet::NotPlaced => return Some("Not placed".to_owned()),
            MarkerSheet::LostSheet => return Some("Lost its sheet".to_owned()),
        };
        let placed = shown_placement(view, chosen, &self.state.layouts, &self.state.detail_views)?;
        Some(match self.detail_title_of(placed.frame).number {
            Some(number) => format!("{number} / {sheet}"),
            None => sheet,
        })
    }
}
