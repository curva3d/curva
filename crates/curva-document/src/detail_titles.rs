//! The title under each detail on a sheet: its number on the sheet, its view's name and its scale.
//! A detail's number and its title switch are kept on the state, by the detail's frame, so a file
//! from before they were kept opens with no numbers and every title off. A detail placed since is
//! given the next number on its sheet and its title shows. Numbers are unique on a sheet.

use serde::{Deserialize, Serialize};

use crate::Document;
use crate::layouts::{Detail, scale_text};

/// The separator between the parts of a title.
const SEPARATOR: &str = "   ";

/// A detail's number on its sheet, and whether its title shows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailTitle {
    /// The number on the sheet: given in the order placed, kept when others go, and typed by the
    /// user if they like.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// Whether the title shows under the detail.
    #[serde(default)]
    pub shown: bool,
}

impl Document {
    /// A detail's number and title switch, by its frame: the defaults when it has no entry.
    #[must_use]
    pub fn detail_title_of(&self, frame: u64) -> DetailTitle {
        self.state
            .detail_titles
            .get(&frame)
            .cloned()
            .unwrap_or_default()
    }

    /// The sheet the detail framed by `frame` is on, if any.
    fn sheet_of_detail(&self, frame: u64) -> Option<u64> {
        self.state
            .layouts
            .iter()
            .find(|l| l.details.iter().any(|d| d.frame == frame))
            .map(|l| l.id)
    }

    /// Gives the detail framed by `frame` the number `number`; an empty one clears it. Refused, and
    /// false, when another detail on its sheet has that number or the detail is on no sheet.
    pub fn set_detail_number(&mut self, frame: u64, number: &str) -> bool {
        let number = number.trim();
        let Some(sheet) = self.sheet_of_detail(frame) else {
            return false;
        };
        let taken = !number.is_empty()
            && self.details_on(sheet).iter().any(|(detail, _)| {
                detail.frame != frame
                    && self.detail_title_of(detail.frame).number.as_deref() == Some(number)
            });
        if taken {
            return false;
        }
        let entry = self.state.detail_titles.entry(frame).or_default();
        entry.number = (!number.is_empty()).then(|| number.to_owned());
        true
    }

    /// Shows or hides the title under the detail framed by `frame`.
    pub fn set_detail_title_shown(&mut self, frame: u64, shown: bool) {
        self.state.detail_titles.entry(frame).or_default().shown = shown;
    }

    /// The number the next detail on `layout` is given: one more than the highest number the sheet's
    /// details have, so the numbers already given are kept when others are deleted.
    #[must_use]
    pub fn next_detail_number(&self, layout: u64) -> String {
        let highest = self
            .details_on(layout)
            .iter()
            .filter_map(|(detail, _)| self.detail_title_of(detail.frame).number)
            .filter_map(|number| number.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        (highest + 1).to_string()
    }

    /// The title of `detail`: its number, its view's name and its detail's scale, each left out when
    /// it has none. Empty when the title is switched off.
    #[must_use]
    pub fn detail_title(&self, detail: &Detail) -> String {
        let title = self.detail_title_of(detail.frame);
        if !title.shown {
            return String::new();
        }
        let view = self
            .state
            .detail_views
            .get(&detail.frame)
            .and_then(|id| self.view_by_id(*id))
            .map(|view| view.name.clone());
        let scale = detail.scale.map(scale_text);
        [title.number, view, scale]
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

    /// Places the plan `name` on `sheet`, and returns its detail's frame.
    fn place(doc: &mut Document, sheet: u64, name: &str) -> u64 {
        doc.save_view(plan(name));
        let view = doc.saved_view(name).unwrap().id;
        doc.place_view_in_free_space(view, sheet, None, None)
            .unwrap();
        doc.details_on(sheet)
            .last()
            .map(|(detail, _)| detail.frame)
            .unwrap()
    }

    /// A sheet with the ground floor plan on it at 1:50.
    fn sheet_with_a_detail() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let paper = crate::layouts::paper_size("A3").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        let frame = place(&mut doc, sheet, "Ground floor");
        doc.change_detail(frame, |detail| detail.scale = Some(0.02));
        (doc, sheet, frame)
    }

    fn detail_at(doc: &Document, frame: u64) -> Detail {
        doc.details_on(doc.sheet_of_detail(frame).unwrap())
            .into_iter()
            .map(|(detail, _)| detail)
            .find(|detail| detail.frame == frame)
            .unwrap()
    }

    #[test]
    fn a_detail_title_has_its_number_its_view_and_its_scale() {
        let (doc, _, frame) = sheet_with_a_detail();
        assert_eq!(
            doc.detail_title(&detail_at(&doc, frame)),
            "1   Ground floor   1:50"
        );
    }

    #[test]
    fn numbers_go_up_in_the_order_placed() {
        let (mut doc, sheet, _) = sheet_with_a_detail();
        let second = place(&mut doc, sheet, "Section");
        assert_eq!(doc.detail_title_of(second).number.as_deref(), Some("2"));
        assert_eq!(doc.next_detail_number(sheet), "3");
    }

    #[test]
    fn a_typed_number_must_be_unique_on_its_sheet() {
        let (mut doc, sheet, first) = sheet_with_a_detail();
        let second = place(&mut doc, sheet, "Section");
        assert!(
            !doc.set_detail_number(second, "1"),
            "the first detail has 1"
        );
        assert!(doc.set_detail_number(second, "3"));
        assert_eq!(doc.detail_title_of(second).number.as_deref(), Some("3"));
        assert_eq!(doc.detail_title_of(first).number.as_deref(), Some("1"));
    }

    #[test]
    fn a_title_can_be_switched_off_and_follows_its_view() {
        let (mut doc, sheet, frame) = sheet_with_a_detail();
        doc.set_detail_title_shown(frame, false);
        assert!(doc.detail_title(&detail_at(&doc, frame)).is_empty());
        doc.set_detail_title_shown(frame, true);
        assert!(doc.rename_view("Ground floor", "Level 0 plan"));
        assert_eq!(
            doc.detail_title(&detail_at(&doc, frame)),
            "1   Level 0 plan   1:50"
        );
        assert!(doc.sheet_of_detail(frame) == Some(sheet));
    }

    #[test]
    fn a_detail_from_a_file_before_titles_has_no_number_and_no_title() {
        let (mut doc, _, frame) = sheet_with_a_detail();
        doc.state.detail_titles.clear();
        assert!(doc.detail_title(&detail_at(&doc, frame)).is_empty());
        assert_eq!(doc.detail_title_of(frame), DetailTitle::default());
    }
}
