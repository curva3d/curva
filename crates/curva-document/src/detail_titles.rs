//! Drawing titles under details (the coordinator's decision on check/views-polish): every detail that shows a saved
//! view can carry a title under its lower left corner, "number  view name  scale", in the sheet's text style. The
//! number runs per sheet in the order the details were added, and can be typed over. The title follows the view's
//! name and the detail's scale, so renaming or rescaling updates it. A detail with no entry has no title, so sheets
//! made before titles existed print unchanged.

use crate::Document;
use serde::{Deserialize, Serialize};

/// The title of one detail, kept by its frame in the state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailTitle {
    /// Whether the title is drawn.
    pub shown: bool,
    /// The number typed over the automatic one; files leave out none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
}

impl Document {
    /// The title of the detail framed by `frame`, if it has one.
    #[must_use]
    pub fn detail_title(&self, frame: u64) -> Option<&DetailTitle> {
        self.state().detail_titles.get(&frame)
    }

    /// Whether the frame rectangle of the detail framed by `frame` is left off the print. A detail made before this
    /// existed prints its frame; a new detail does not.
    #[must_use]
    pub fn frame_printed_off(&self, frame: u64) -> bool {
        self.state().frames_printed_off.contains(&frame)
    }

    /// Sets whether the frame of the detail framed by `frame` prints. False when no detail has that frame.
    pub fn set_frame_printed_off(&mut self, frame: u64, off: bool) -> bool {
        if self.detail_of(frame).is_none() {
            return false;
        }
        if off {
            self.state.frames_printed_off.insert(frame);
        } else {
            self.state.frames_printed_off.remove(&frame);
        }
        true
    }

    /// Shows or hides the title of the detail framed by `frame`; a detail that has none gets one. False when no
    /// detail has that frame.
    pub fn set_detail_title_shown(&mut self, frame: u64, shown: bool) -> bool {
        if self.detail_of(frame).is_none() {
            return false;
        }
        self.state.detail_titles.entry(frame).or_default().shown = shown;
        true
    }

    /// Types over the number of the detail framed by `frame`; None takes the automatic number back. False when no
    /// detail has that frame.
    pub fn set_detail_title_number(&mut self, frame: u64, number: Option<String>) -> bool {
        if self.detail_of(frame).is_none() {
            return false;
        }
        let number = number
            .map(|n| n.trim().to_owned())
            .filter(|n| !n.is_empty());
        self.state.detail_titles.entry(frame).or_default().number = number;
        true
    }

    /// The number a detail's title shows: the typed one, else its place among the sheet's details in the order they
    /// were added. None when the frame is not a detail on `layout`.
    #[must_use]
    pub fn detail_title_number(&self, layout: u64, frame: u64) -> Option<String> {
        if let Some(typed) = self
            .detail_title(frame)
            .and_then(|title| title.number.clone())
        {
            return Some(typed);
        }
        let place = self
            .layout(layout)?
            .details
            .iter()
            .position(|d| d.frame == frame)?;
        Some((place + 1).to_string())
    }

    /// The words of a detail's title, "number  view name  scale", with the parts it has joined by two spaces; None
    /// when the detail has no title shown.
    #[must_use]
    pub fn detail_title_text(&self, layout: u64, frame: u64) -> Option<String> {
        if !self.detail_title(frame)?.shown {
            return None;
        }
        let (detail, _) = self
            .details_on(layout)
            .into_iter()
            .find(|(d, _)| d.frame == frame)?;
        let number = self.detail_title_number(layout, frame)?;
        let name = self
            .state()
            .detail_views
            .get(&frame)
            .and_then(|view| self.view_by_id(*view))
            .map(|view| view.name.clone())
            .unwrap_or_default();
        let scale = detail
            .scale
            .map(crate::layouts::scale_text)
            .unwrap_or_default();
        let parts: Vec<String> = [number, name, scale]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect();
        Some(parts.join("  "))
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layouts::{Detail, paper_size};

    fn detail(frame: u64, scale: Option<f64>) -> Detail {
        Detail {
            crop: None,
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 10.0,
            scale,
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }
    }

    fn sheet_with_two_details() -> (Document, u64) {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(7, Some(0.01)));
        doc.add_detail(sheet, detail(8, None));
        (doc, sheet)
    }

    #[test]
    fn a_detail_with_no_title_has_no_text_and_a_titled_one_is_numbered_by_its_place() {
        let (mut doc, sheet) = sheet_with_two_details();
        assert_eq!(doc.detail_title_text(sheet, 7), None);
        assert!(doc.set_detail_title_shown(7, true));
        assert!(doc.set_detail_title_shown(8, true));
        assert_eq!(doc.detail_title_text(sheet, 7).as_deref(), Some("1  1:100"));
        assert_eq!(doc.detail_title_text(sheet, 8).as_deref(), Some("2"));
    }

    #[test]
    fn the_view_name_and_the_scale_follow_and_a_typed_number_wins() {
        let (mut doc, sheet) = sheet_with_two_details();
        doc.save_view(crate::SavedView {
            crop: None,
            id: 0,
            look: None,
            display: None,
            name: "Ground floor".to_owned(),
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
            section_cut: None,
        });
        let view = doc.saved_view("Ground floor").unwrap().id;
        doc.state.detail_views.insert(7, view);
        doc.set_detail_title_shown(7, true);
        assert_eq!(
            doc.detail_title_text(sheet, 7).as_deref(),
            Some("1  Ground floor  1:100")
        );
        doc.set_detail_title_number(7, Some(" A1 ".to_owned()));
        assert_eq!(
            doc.detail_title_text(sheet, 7).as_deref(),
            Some("A1  Ground floor  1:100")
        );
        doc.set_detail_title_number(7, None);
        assert_eq!(
            doc.detail_title_text(sheet, 7).as_deref(),
            Some("1  Ground floor  1:100")
        );
    }

    #[test]
    fn a_new_detail_leaves_its_frame_off_the_print_and_an_old_one_keeps_it() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(7, Some(0.01)));
        doc.add_new_detail(sheet, detail(8, Some(0.01)));
        assert!(!doc.frame_printed_off(7));
        assert!(doc.frame_printed_off(8));
        assert!(doc.set_frame_printed_off(8, false));
        assert!(!doc.frame_printed_off(8));
        assert!(!doc.set_frame_printed_off(999, true));
    }

    #[test]
    fn a_frame_that_is_no_detail_takes_no_title() {
        let (mut doc, _) = sheet_with_two_details();
        assert!(!doc.set_detail_title_shown(999, true));
        assert!(!doc.set_detail_title_number(999, Some("3".to_owned())));
    }
}
