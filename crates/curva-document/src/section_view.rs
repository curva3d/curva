//! Section views: the 2D cut each section line makes. A view keeps no copy of its line's direction,
//! cut or depth; they are worked out from the line each time, so moving or turning the line updates
//! the view. A view is named by its line's reference, so renaming either renames the other. Deleting
//! the line leaves the view with the cut it had last. The views are part of the state, so undo takes
//! them back with their lines.

use crate::Document;
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// A section view: the cut of one section line, or the last cut of a line that has gone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionView {
    /// The name it had when it was last named: its line's reference while the line exists.
    pub name: String,
    /// The section line it follows; None once that line is deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u64>,
    /// The cut it kept when its line was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<SectionCut>,
}

/// A section's cut: the vertical plane through a section line, the side it keeps and how far it sees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionCut {
    /// The line's start, in plan (z is 0).
    pub start: Point,
    /// The line's end, in plan (z is 0).
    pub end: Point,
    /// The horizontal direction the view looks in, of length 1: the side the line looks to.
    pub keep: Point,
    /// How far the view sees from the line, in model units.
    pub depth: f64,
}

impl SectionCut {
    /// The view's forward, right and up. Right is forward turned clockwise seen from above, so turning
    /// the line to its other side mirrors the drawing.
    #[must_use]
    pub fn axes(&self) -> [Point; 3] {
        let forward = self.keep;
        [forward, [forward[1], -forward[0], 0.0], [0.0, 0.0, 1.0]]
    }

    /// Whether the cut keeps the point `p`: ahead of the line within the depth, and between the line's ends.
    #[must_use]
    pub fn keeps(&self, p: Point) -> bool {
        let (ux, uy, length) = along_line(self.start, self.end);
        let (dx, dy) = (p[0] - self.start[0], p[1] - self.start[1]);
        let ahead = dx * self.keep[0] + dy * self.keep[1];
        let beside = dx * ux + dy * uy;
        (0.0..=self.depth).contains(&ahead) && (0.0..=length).contains(&beside)
    }
}

/// The unit direction from `start` to `end` in plan, and the length between them.
fn along_line(start: Point, end: Point) -> (f64, f64, f64) {
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = (dx * dx + dy * dy).sqrt();
    if length > 0.0 {
        (dx / length, dy / length, length)
    } else {
        (0.0, 0.0, 0.0)
    }
}

/// The cut a section line makes, from its ends, its side and its depth; None for a line with no length.
/// The side is the left of the line as it runs, as the SectionLine command offers it; a flip turns it.
#[must_use]
pub fn cut_of_line(start: Point, end: Point, flip: bool, depth: f64) -> Option<SectionCut> {
    let (ux, uy, length) = along_line(start, end);
    if length <= 0.0 {
        return None;
    }
    let sign = if flip { -1.0 } else { 1.0 };
    Some(SectionCut {
        start: [start[0], start[1], 0.0],
        end: [end[0], end[1], 0.0],
        keep: [sign * -uy, sign * ux, 0.0],
        depth,
    })
}

impl Document {
    /// The section views, oldest first.
    #[must_use]
    pub fn section_views(&self) -> &[SectionView] {
        &self.state.section_views
    }

    /// The name a section view goes by now: its line's reference while the line exists.
    #[must_use]
    pub fn section_view_name(&self, view: &SectionView) -> String {
        view.line
            .and_then(|line| self.section_line_settings(line))
            .map_or_else(|| view.name.clone(), |settings| settings.reference)
    }

    /// The section view with this name, ignoring case.
    #[must_use]
    pub fn section_view(&self, name: &str) -> Option<&SectionView> {
        self.state
            .section_views
            .iter()
            .find(|view| self.section_view_name(view).eq_ignore_ascii_case(name))
    }

    /// The cut a section view makes now: worked out from its line, or the cut it kept when its line went.
    #[must_use]
    pub fn section_cut(&self, view: &SectionView) -> Option<SectionCut> {
        match view.line {
            Some(line) => {
                let settings = self.section_line_settings(line)?;
                let points = self.state.object(line)?.curve()?.sample().ok()?;
                let start = *points.first()?;
                let end = *points.last()?;
                cut_of_line(start, end, settings.flip, settings.depth)
            }
            None => view.kept,
        }
    }

    /// Makes the section view of a section line, named by its reference. Returns false when `line` is no
    /// section line, has no length, already has a view, or its name is another view's.
    pub fn add_section_view(&mut self, line: u64) -> bool {
        if self
            .state
            .section_views
            .iter()
            .any(|view| view.line == Some(line))
        {
            return false;
        }
        let Some(settings) = self.section_line_settings(line) else {
            return false;
        };
        if self.section_view(&settings.reference).is_some() {
            return false;
        }
        let view = SectionView {
            name: settings.reference.clone(),
            line: Some(line),
            kept: None,
        };
        if self.section_cut(&view).is_none() {
            return false;
        }
        self.state.section_views.push(view);
        true
    }

    /// Renames a section view, and with it its line's reference. False when there is no view called `old`,
    /// the new name is empty, or another line or view has it.
    pub fn rename_section_view(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        let Some(view) = self.section_view(old).cloned() else {
            return false;
        };
        let taken_by_other_view = self.state.section_views.iter().any(|other| {
            let name = self.section_view_name(other);
            name.eq_ignore_ascii_case(new) && !name.eq_ignore_ascii_case(old)
        });
        if new.is_empty() || taken_by_other_view {
            return false;
        }
        match view.line {
            Some(line) => self.set_section_line_reference(line, new),
            None => {
                if self.section_reference_taken(new, u64::MAX) {
                    return false;
                }
                if let Some(held) = self
                    .state
                    .section_views
                    .iter_mut()
                    .find(|held| held.line.is_none() && held.name.eq_ignore_ascii_case(old))
                {
                    new.clone_into(&mut held.name);
                }
                true
            }
        }
    }

    /// Forgets a section view. Its line stays, and can make it again. False when there is no such view.
    pub fn delete_section_view(&mut self, name: &str) -> bool {
        let keep: Vec<bool> = self
            .state
            .section_views
            .iter()
            .map(|view| !self.section_view_name(view).eq_ignore_ascii_case(name))
            .collect();
        let before = self.state.section_views.len();
        let mut index = 0;
        self.state.section_views.retain(|_| {
            let kept = keep[index];
            index += 1;
            kept
        });
        self.state.section_views.len() != before
    }

    /// Before lines go: each view of a removed line keeps the cut it has now and is no longer tied to its
    /// line. Returns the names of those views, so the caller can say so.
    pub(crate) fn keep_section_cuts(&mut self, ids: &[u64]) -> Vec<String> {
        let updates: Vec<(usize, Option<SectionCut>, String)> = self
            .state
            .section_views
            .iter()
            .enumerate()
            .filter(|(_, view)| view.line.is_some_and(|line| ids.contains(&line)))
            .map(|(index, view)| (index, self.section_cut(view), self.section_view_name(view)))
            .collect();
        let mut kept = Vec::new();
        for (index, cut, name) in updates {
            let view = &mut self.state.section_views[index];
            view.kept = cut;
            view.name.clone_from(&name);
            view.line = None;
            kept.push(name);
        }
        kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    /// A two-room house cut by a section line across x = 5, from y = -2 to y = 12, looking west (its left
    /// as it runs north). With a depth of 10, the west wall at x = 1 is seen; the east wall at x = 9 is not.
    fn house() -> (Document, u64) {
        let mut doc = Document::default();
        let line = doc
            .add_section_line(vec![[5.0, -2.0, 0.0], [5.0, 12.0, 0.0]], 10.0, "A")
            .expect("a line");
        (doc, line)
    }

    fn cut(doc: &Document, name: &str) -> SectionCut {
        let view = doc.section_view(name).expect("a view");
        doc.section_cut(view).expect("a cut")
    }

    #[test]
    fn a_line_across_a_two_room_house_cuts_the_walls_on_its_looking_side() {
        let (mut doc, line) = house();
        assert!(doc.add_section_view(line));
        let cut = cut(&doc, "A");
        assert!(
            cut.keeps([1.0, 5.0, 0.0]),
            "the west wall, within the depth"
        );
        assert!(!cut.keeps([9.0, 5.0, 0.0]), "the east wall, the other side");
        assert!(!cut.keeps([-20.0, 5.0, 0.0]), "beyond the depth");
        assert!(!cut.keeps([1.0, 20.0, 0.0]), "beyond the line's end");
    }

    #[test]
    fn turning_the_line_to_its_other_side_mirrors_the_drawing() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        let before = cut(&doc, "A");
        assert!(doc.flip_section_line(line));
        let after = cut(&doc, "A");
        assert!(after.keeps([9.0, 5.0, 0.0]), "the east wall now");
        assert!(!after.keeps([1.0, 5.0, 0.0]), "not the west wall");
        assert_eq!(
            before.axes()[1],
            after.axes()[1].map(|v| -v),
            "right is mirrored"
        );
    }

    #[test]
    fn moving_the_line_moves_the_cut_with_it() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        doc.translate(&[line], [3.0, 0.0, 0.0]);
        let moved = cut(&doc, "A");
        assert!(
            moved.keeps([4.0, 5.0, 0.0]),
            "the wall the line now stands beside"
        );
        assert!(
            !moved.keeps([-3.0, 5.0, 0.0]),
            "beyond the depth from the moved line"
        );
    }

    #[test]
    fn a_renamed_view_renames_its_mark_and_the_mark_renames_the_view() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        assert!(doc.rename_section_view("A", "C"));
        assert_eq!(doc.section_line_settings(line).unwrap().reference, "C");
        assert!(doc.section_view("C").is_some());
        assert!(doc.set_section_line_reference(line, "D"));
        assert!(doc.section_view("D").is_some());
        assert!(doc.section_view("C").is_none());
    }

    #[test]
    fn deleting_the_line_keeps_its_last_cut_and_deleting_the_view_keeps_the_line() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        let last = cut(&doc, "A");
        let kept = doc.keep_section_cuts(&[line]);
        assert_eq!(kept, vec!["A".to_owned()]);
        assert_eq!(cut(&doc, "A"), last);
        assert!(doc.section_view("A").unwrap().line.is_none());
        assert!(doc.delete_section_view("A"));
        let (mut again, line) = house();
        again.add_section_view(line);
        assert!(again.delete_section_view("A"));
        assert!(
            again.section_line_settings(line).is_some(),
            "the line stays"
        );
        assert!(again.add_section_view(line), "and can make its view again");
    }

    #[test]
    fn a_copied_line_makes_its_own_view_with_the_next_letter() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        let copy =
            doc.add(Curve::polyline(vec![[30.0, 0.0, 0.0], [30.0, 10.0, 0.0]], false).unwrap());
        doc.copy_section_lines(&[(line, copy)]);
        assert_eq!(doc.section_line(copy).unwrap().reference, "B");
        assert!(doc.section_view("B").is_some());
        assert_eq!(doc.section_views().len(), 2);
    }
}
