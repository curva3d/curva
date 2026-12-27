//! Section views: the 2D cut each section line makes. A section view is an ordinary saved view of
//! kind `Section` that holds the id of its section line. Its direction, cut and depth are worked out
//! from the line each time, so moving or turning the line updates the view. A view is named by its
//! line's reference, so renaming either renames the other. Deleting the line leaves the view with the
//! cut it had last. Deleting the view leaves the line, which can make it again.

use crate::{Document, SavedView, section_line::SectionLine};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// The kind a section view has in the saved views.
pub const SECTION_KIND: &str = "Section";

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

/// A section view's saved record, made from its line's cut.
fn section_view_record(name: String, line: u64, cut: SectionCut) -> SavedView {
    let middle = [
        (cut.start[0] + cut.end[0]) / 2.0,
        (cut.start[1] + cut.end[1]) / 2.0,
        0.0,
    ];
    SavedView {
        name,
        kind: SECTION_KIND.to_owned(),
        target: middle,
        yaw: 0.0,
        pitch: 0.0,
        distance: cut.depth,
        axes: Some(cut.axes()),
        parallel: true,
        lens: None,
        style: None,
        hidden_layers: None,
        sun: None,
        locked: false,
        section_line: Some(line),
        section_cut: Some(cut),
    }
}

impl Document {
    /// The section views, oldest first.
    #[must_use]
    pub fn section_views(&self) -> Vec<&SavedView> {
        self.views()
            .iter()
            .filter(|view| view.kind == SECTION_KIND)
            .collect()
    }

    /// The cut of a section line as it lies now, from its ends.
    fn live_cut(&self, line: u64, settings: &SectionLine) -> Option<SectionCut> {
        let points = self.state.object(line)?.curve()?.sample().ok()?;
        let start = *points.first()?;
        let end = *points.last()?;
        cut_of_line(start, end, settings.flip, settings.depth)
    }

    /// The cut a section view makes now: worked out from its line while the line exists, otherwise the
    /// cut it kept. None for a view that is not a section view.
    #[must_use]
    pub fn section_cut_of(&self, view: &SavedView) -> Option<SectionCut> {
        if view.kind != SECTION_KIND {
            return None;
        }
        let live = view
            .section_line
            .and_then(|line| Some((line, self.section_line_settings(line)?)))
            .and_then(|(line, settings)| self.live_cut(line, &settings));
        live.or(view.section_cut)
    }

    /// Makes the section view of a section line, named by its reference. Returns false when `line` is no
    /// section line, has no length, already has a view, or its name is another view's.
    pub fn add_section_view(&mut self, line: u64) -> bool {
        if self
            .views()
            .iter()
            .any(|view| view.section_line == Some(line))
        {
            return false;
        }
        let Some(settings) = self.section_line_settings(line) else {
            return false;
        };
        if self.saved_view(&settings.reference).is_some() {
            return false;
        }
        let Some(cut) = self.live_cut(line, &settings) else {
            return false;
        };
        self.save_view(section_view_record(settings.reference, line, cut));
        true
    }

    /// Renames a section view, and with it its line's reference. False when there is no section view
    /// called `old`, the new name is empty, or another line or view has it.
    pub fn rename_section_view(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        let Some(view) = self
            .saved_view(old)
            .filter(|view| view.kind == SECTION_KIND)
            .cloned()
        else {
            return false;
        };
        if new.is_empty()
            || self
                .saved_view(new)
                .is_some_and(|other| other.name != view.name)
        {
            return false;
        }
        match view.section_line {
            Some(line) => self.set_section_line_reference(line, new),
            None => self.rename_view(&view.name, new),
        }
    }

    /// Forgets a section view. Its line stays, and can make it again. False when there is no such view.
    pub fn delete_section_view(&mut self, name: &str) -> bool {
        match self.saved_view(name) {
            Some(view) if view.kind == SECTION_KIND => self.delete_view(name),
            _ => false,
        }
    }

    /// Before lines go: each section view of a removed line keeps the cut it has now and is no longer
    /// tied to its line. Returns the names of those views, so the caller can say so.
    pub(crate) fn keep_section_cuts(&mut self, ids: &[u64]) -> Vec<String> {
        let updates: Vec<(usize, SectionCut)> = self
            .views()
            .iter()
            .enumerate()
            .filter(|(_, view)| view.section_line.is_some_and(|line| ids.contains(&line)))
            .filter_map(|(index, view)| Some((index, self.section_cut_of(view)?)))
            .collect();
        let mut kept = Vec::new();
        for (index, cut) in updates {
            let view = &mut self.views[index];
            view.section_cut = Some(cut);
            view.section_line = None;
            kept.push(view.name.clone());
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
        let view = doc.saved_view(name).expect("a view");
        doc.section_cut_of(view).expect("a cut")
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
        assert!(doc.saved_view("C").is_some());
        assert!(doc.set_section_line_reference(line, "D"));
        assert!(doc.saved_view("D").is_some());
        assert!(doc.saved_view("C").is_none());
    }

    #[test]
    fn deleting_the_line_keeps_its_last_cut_and_deleting_the_view_keeps_the_line() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        let last = cut(&doc, "A");
        let kept = doc.keep_section_cuts(&[line]);
        assert_eq!(kept, vec!["A".to_owned()]);
        assert_eq!(cut(&doc, "A"), last);
        assert!(doc.saved_view("A").unwrap().section_line.is_none());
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
        assert!(doc.saved_view("B").is_some());
        assert_eq!(doc.section_views().len(), 2);
    }
}
