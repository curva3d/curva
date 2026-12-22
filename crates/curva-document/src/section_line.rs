//! A section line: the plan line a section is cut along, kept in the model as an object with what
//! the section keeps: which side it looks to, how deep it sees, its reference text, the view it
//! makes and where its detail is placed on a sheet. The line is an ordinary curve object, so it
//! moves, copies and undoes like one; its record lives in [`crate::State`] and is saved with it.

use crate::Document;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// Where a section line's detail sits on a sheet: the sheet and the detail frame on it. The same
/// shape the layouts thread keeps (`marker_sheet`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    /// The sheet's id.
    pub layout: u64,
    /// The detail frame's id on that sheet.
    pub frame: u64,
}

/// One section line: the curve object it is drawn as, and what it keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionLine {
    /// The curve object the line is.
    pub object: u64,
    /// Whether the section looks to the other side of the line.
    pub flip: bool,
    /// How far the section sees from the line, in the model's unit.
    pub depth: f64,
    /// The reference text, such as `A`, that marks the line and its view.
    pub reference: String,
    /// The name of the saved view the line makes, if one has been made. Saved views have no id,
    /// so the link is by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    /// Where the detail is placed on a sheet, if it has been.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placement: Option<Placement>,
}

impl Document {
    /// The section line that `object` is, if it is one and still in the model.
    #[must_use]
    pub fn section_line(&self, object: u64) -> Option<&SectionLine> {
        self.state
            .section_lines
            .iter()
            .find(|line| line.object == object && self.state.objects.iter().any(|o| o.id == object))
    }

    /// Adds a section line through `points`, with its depth and reference, as a curve object.
    /// Returns the object's id, or None when the points do not make a curve.
    pub fn add_section_line(
        &mut self,
        points: Vec<Point>,
        depth: f64,
        reference: &str,
    ) -> Option<u64> {
        let curve = Curve::polyline(points, false).ok()?;
        let object = self.add(curve);
        self.state.section_lines.push(SectionLine {
            object,
            flip: false,
            depth,
            reference: reference.to_owned(),
            view: None,
            placement: None,
        });
        Some(object)
    }

    /// Turns the side a section line looks to. Returns false when `object` is no section line.
    pub fn flip_section_line(&mut self, object: u64) -> bool {
        match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.flip = !line.flip;
                true
            }
            None => false,
        }
    }
}

impl Document {
    /// Gives each copy of a section line its own record, with the same side, depth and reference
    /// but no view and no placement, so the copy makes its own view. `pairs` are (from, to).
    pub(crate) fn copy_section_lines(&mut self, pairs: &[(u64, u64)]) {
        let copies: Vec<SectionLine> = pairs
            .iter()
            .filter_map(|&(from, to)| {
                let line = self.state.section_lines.iter().find(|l| l.object == from)?;
                Some(SectionLine {
                    object: to,
                    flip: line.flip,
                    depth: line.depth,
                    reference: line.reference.clone(),
                    view: None,
                    placement: None,
                })
            })
            .collect();
        self.state.section_lines.extend(copies);
    }

    /// Drops the records of the objects being removed. Undo brings them back with the state.
    pub(crate) fn forget_section_lines(&mut self, ids: &[u64]) {
        self.state
            .section_lines
            .retain(|line| !ids.contains(&line.object));
    }

    /// Points the section lines that link to the view `old` at `new`, after that view is renamed.
    pub(crate) fn relink_section_views(&mut self, old: &str, new: &str) {
        for line in &mut self.state.section_lines {
            if line
                .view
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case(old))
            {
                line.view = Some(new.to_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SectionLine;
    use crate::views::SavedView;
    use crate::{Document, State};

    fn view(name: &str) -> SavedView {
        SavedView {
            name: name.to_owned(),
            kind: "Plan".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 1000.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
        }
    }

    /// Makes the line's view: the link is set as the view's making would set it.
    fn link(doc: &mut Document, object: u64, name: &str) {
        doc.save_view(view(name));
        let line = doc
            .state
            .section_lines
            .iter_mut()
            .find(|l| l.object == object)
            .expect("the line");
        line.view = Some(name.to_owned());
    }

    #[test]
    fn renaming_a_view_relinks_its_section_line() {
        let (mut doc, object) = line_doc();
        link(&mut doc, object, "A-view");
        assert!(doc.rename_view("A-view", "Section A"));
        assert_eq!(
            doc.section_line(object).unwrap().view.as_deref(),
            Some("Section A")
        );
    }

    #[test]
    fn a_view_cannot_be_renamed_to_another_views_name() {
        let (mut doc, object) = line_doc();
        link(&mut doc, object, "A-view");
        doc.save_view(view("Taken"));
        assert!(!doc.rename_view("A-view", "Taken"));
        assert_eq!(
            doc.section_line(object).unwrap().view.as_deref(),
            Some("A-view")
        );
    }

    #[test]
    fn deleting_a_line_drops_its_record_and_undo_brings_it_back() {
        let (mut doc, object) = line_doc();
        let before = doc.state().clone();
        doc.remove(&[object]);
        doc.record_change(before);
        assert!(doc.section_line(object).is_none());
        assert!(doc.state().section_lines.is_empty());
        assert!(doc.undo());
        assert!(doc.section_line(object).is_some());
    }

    #[test]
    fn a_copy_keeps_side_depth_and_reference_but_not_its_view() {
        let (mut doc, object) = line_doc();
        assert!(doc.flip_section_line(object));
        link(&mut doc, object, "A-view");
        let copy = doc.copy(&[object], [100.0, 0.0, 0.0])[0];
        let made = doc.section_line(copy).expect("the copy's record");
        assert!(made.flip);
        assert_eq!(made.depth, 3000.0);
        assert_eq!(made.reference, "A");
        assert!(made.view.is_none() && made.placement.is_none());
    }

    fn line_doc() -> (Document, u64) {
        let mut doc = Document::default();
        let object = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line");
        (doc, object)
    }

    #[test]
    fn a_section_line_keeps_its_side_depth_and_reference_through_a_save() {
        let (doc, object) = line_doc();
        let json = serde_json::to_string(doc.state()).expect("saved");
        let back: State = serde_json::from_str(&json).expect("opened");
        assert_eq!(back.section_lines.len(), 1);
        let line: &SectionLine = &back.section_lines[0];
        assert_eq!(line.object, object);
        assert!(!line.flip);
        assert_eq!(line.depth, 3000.0);
        assert_eq!(line.reference, "A");
        assert!(line.view.is_none() && line.placement.is_none());
    }

    #[test]
    fn flip_turns_the_side_and_undo_takes_it_back() {
        let (mut doc, object) = line_doc();
        let before = doc.state().clone();
        assert!(doc.flip_section_line(object));
        doc.record_change(before);
        assert!(doc.section_line(object).expect("the line").flip);
        assert!(doc.undo());
        assert!(!doc.section_line(object).expect("the line").flip);
    }

    #[test]
    fn flip_of_an_object_that_is_no_section_line_changes_nothing() {
        let (mut doc, _) = line_doc();
        assert!(!doc.flip_section_line(999_999));
    }
}
