//! A section line: the plan line a section is cut along, kept in the model as an object with what
//! the section keeps: which side it looks to, how deep it sees and its reference text. The line is
//! an ordinary curve object, so it moves, copies and undoes like one; its record lives in
//! [`crate::State`] and is saved with it.
//!
//! Lines made before the record existed keep their settings as user text on the object (the keys
//! below). [`Document::section_line_settings`] reads either, so an old line draws and edits as a new
//! one with the same settings; the first edit of an old line writes its record.

use crate::Document;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// The depth a new section sees, in millimetres.
pub const DEFAULT_DEPTH_MM: f64 = 10_000.0;
/// The reference prefix; the suggestion is the next free number after the existing ones.
pub const REFERENCE_PREFIX: &str = "S";
/// The layer the section lines go on.
pub const LAYER: &str = "Sections";
/// The user-text key of an old line's viewing side: "+1" for the left of its direction, "-1" for the right.
pub const VIEWER_KEY: &str = "curva.va.section.viewer";
/// The user-text key of an old line's depth, in millimetres.
pub const DEPTH_KEY: &str = "curva.va.section.depth";
/// The user-text key of an old line's reference.
pub const REFERENCE_KEY: &str = "curva.va.section.reference";

/// One section line's settings: the curve object it is drawn as, and what it keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionLine {
    /// The curve object the line is.
    pub object: u64,
    /// Whether the section looks to the other side of the line.
    pub flip: bool,
    /// How far the section sees from the line, in the model's unit.
    pub depth: f64,
    /// The reference text, such as `S1`, that marks the line and its view.
    pub reference: String,
}

impl Document {
    /// The record of the section line that `object` is, if it has one. An old line has none; see
    /// [`Self::section_line_settings`].
    #[must_use]
    pub fn section_line(&self, object: u64) -> Option<&SectionLine> {
        self.state
            .section_lines
            .iter()
            .find(|line| line.object == object && self.state.objects.iter().any(|o| o.id == object))
    }

    /// The settings of the section line that `object` is, from its record or, for an old line, from its user
    /// text. None when it is no section line.
    #[must_use]
    pub fn section_line_settings(&self, object: u64) -> Option<SectionLine> {
        if let Some(line) = self.section_line(object) {
            return Some(line.clone());
        }
        let found = self.state.objects.iter().find(|o| o.id == object)?;
        let viewer = found.user_text.get(VIEWER_KEY)?;
        let unit_mm = self.state.unit.millimetres();
        let depth_mm: f64 = found
            .user_text
            .get(DEPTH_KEY)
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_DEPTH_MM);
        Some(SectionLine {
            object,
            flip: viewer.parse::<f64>().is_ok_and(|v| v < 0.0),
            depth: depth_mm / unit_mm,
            reference: found
                .user_text
                .get(REFERENCE_KEY)
                .cloned()
                .unwrap_or_default(),
        })
    }

    /// Every section line's settings, records first, then the old lines that have none.
    #[must_use]
    pub fn section_line_list(&self) -> Vec<SectionLine> {
        let mut lines: Vec<SectionLine> = self.state.section_lines.clone();
        for object in &self.state.objects {
            if lines.iter().all(|line| line.object != object.id)
                && let Some(line) = self.section_line_settings(object.id)
            {
                lines.push(line);
            }
        }
        lines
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
        });
        Some(object)
    }

    /// The first reference no section line has yet: S1, S2, and so on after the highest number in use.
    #[must_use]
    pub fn next_section_reference(&self) -> String {
        let highest = self
            .section_line_list()
            .iter()
            .filter_map(|line| {
                line.reference
                    .strip_prefix(REFERENCE_PREFIX)?
                    .parse::<u32>()
                    .ok()
            })
            .max()
            .unwrap_or(0);
        format!("{REFERENCE_PREFIX}{}", highest + 1)
    }

    /// Whether another section line already has `reference`.
    #[must_use]
    pub fn section_reference_taken(&self, reference: &str, except: u64) -> bool {
        self.section_line_list()
            .iter()
            .any(|line| line.object != except && line.reference.eq_ignore_ascii_case(reference))
    }

    /// Gives an old line its record, from its user text, if it has none yet.
    fn ensure_section_record(&mut self, object: u64) {
        if self.state.section_lines.iter().any(|l| l.object == object) {
            return;
        }
        if let Some(line) = self.section_line_settings(object) {
            self.state.section_lines.push(line);
        }
    }

    /// Turns the side a section line looks to. Returns false when `object` is no section line.
    pub fn flip_section_line(&mut self, object: u64) -> bool {
        self.ensure_section_record(object);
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

    /// Sets the depth of a section line, in model units. Returns false when `object` is no section
    /// line or the depth is not above zero.
    pub fn set_section_line_depth(&mut self, object: u64, depth: f64) -> bool {
        if depth <= 0.0 {
            return false;
        }
        self.ensure_section_record(object);
        match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.depth = depth;
                true
            }
            None => false,
        }
    }

    /// Sets the reference of a section line. Returns false when `object` is no section line, the
    /// reference is empty, or another section line already has it.
    pub fn set_section_line_reference(&mut self, object: u64, reference: &str) -> bool {
        let reference = reference.trim();
        if reference.is_empty() || self.section_reference_taken(reference, object) {
            return false;
        }
        self.ensure_section_record(object);
        match self
            .state
            .section_lines
            .iter_mut()
            .find(|line| line.object == object)
        {
            Some(line) => {
                line.reference = reference.to_owned();
                true
            }
            None => false,
        }
    }

    /// Gives each copy of a section line its own record, with the same side, depth and reference.
    /// `pairs` are (from, to).
    pub(crate) fn copy_section_lines(&mut self, pairs: &[(u64, u64)]) {
        let copies: Vec<SectionLine> = pairs
            .iter()
            .filter_map(|&(from, to)| {
                let line = self.section_line_settings(from)?;
                Some(SectionLine { object: to, ..line })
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
}

#[cfg(test)]
mod tests {
    use super::{DEPTH_KEY, REFERENCE_KEY, VIEWER_KEY};
    use crate::Document;

    fn line(doc: &mut Document, reference: &str) -> u64 {
        doc.add_section_line(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], 3.0, reference)
            .expect("a line")
    }

    #[test]
    fn references_are_numbered_after_the_highest_in_use() {
        let mut doc = Document::default();
        assert_eq!(doc.next_section_reference(), "S1");
        line(&mut doc, "S1");
        line(&mut doc, "S4");
        assert_eq!(doc.next_section_reference(), "S5");
    }

    #[test]
    fn an_old_line_reads_its_user_text_and_its_first_edit_writes_a_record() {
        let mut doc = Document::default();
        let curve = Curve::polyline(vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0]], false).unwrap();
        let old = doc.add(curve);
        doc.set_user_text(&[old], VIEWER_KEY, "-1");
        doc.set_user_text(&[old], DEPTH_KEY, "4500");
        doc.set_user_text(&[old], REFERENCE_KEY, "S3");
        let settings = doc.section_line_settings(old).expect("an old line");
        assert!(settings.flip);
        assert_eq!(settings.depth, 4500.0);
        assert_eq!(settings.reference, "S3");
        assert!(doc.section_line(old).is_none());
        assert!(doc.set_section_line_depth(old, 6000.0));
        assert_eq!(doc.section_line(old).expect("a record").depth, 6000.0);
        assert!(doc.section_line(old).expect("a record").flip);
    }

    #[test]
    fn flip_depth_and_reference_are_one_record_and_refuse_a_taken_reference() {
        let mut doc = Document::default();
        let a = line(&mut doc, "S1");
        let b = line(&mut doc, "S2");
        assert!(doc.flip_section_line(a));
        assert!(doc.section_line(a).unwrap().flip);
        assert!(doc.set_section_line_depth(a, 5.0));
        assert_eq!(doc.section_line(a).unwrap().depth, 5.0);
        assert!(!doc.set_section_line_reference(b, "s1"));
        assert!(doc.set_section_line_reference(b, "Entrance"));
        assert_eq!(doc.section_line(b).unwrap().reference, "Entrance");
    }
}
