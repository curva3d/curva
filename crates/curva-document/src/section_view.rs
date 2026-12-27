//! Section views: the 2D cut each section line makes. A section view is a saved view of kind `Section`
//! whose viewpoint is its section line (see [`Viewpoint::Section`]). Its direction, cut and depth are
//! worked out from the line each time, so moving or turning the line updates the view. A view is named
//! by its line's reference, so renaming either renames the other. Deleting the line leaves the view with
//! the cut it had last. Deleting the view leaves the line, which can make it again. A view whose line has
//! gone, and which kept no cut, is not shown; undoing a line's creation takes its viewpoint with it.

use crate::viewpoints::Viewpoint;
use crate::{Document, SavedView};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// The kind a section view has in the saved views.
pub const SECTION_KIND: &str = "Section";

/// A section's cut: the vertical plane through a section line, the side it keeps and how far it sees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionCut {
    /// The start of the cut along the first piece's direction, in plan (z is 0).
    pub start: Point,
    /// The end of the cut along the first piece's direction, in plan (z is 0).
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

    /// Whether the cut keeps the point `p`: ahead of the line within the depth, and between the cut's ends.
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

/// The cut a section line's path makes. Its direction is the first piece's, and its extent is the whole
/// path's along that direction, so a line with jogs gives one straight cut and no slanted one. The side is
/// the left of the first piece as it runs; a flip turns it. None for a path with no length.
#[must_use]
pub fn cut_of_path(points: &[Point], flip: bool, depth: f64) -> Option<SectionCut> {
    let first = *points.first()?;
    let second = *points.get(1)?;
    let (ux, uy, length) = along_line(first, second);
    if length <= 0.0 {
        return None;
    }
    let (mut low, mut high) = (0.0_f64, 0.0_f64);
    for p in points {
        let along = (p[0] - first[0]) * ux + (p[1] - first[1]) * uy;
        low = low.min(along);
        high = high.max(along);
    }
    let sign = if flip { -1.0 } else { 1.0 };
    Some(SectionCut {
        start: [first[0] + ux * low, first[1] + uy * low, 0.0],
        end: [first[0] + ux * high, first[1] + uy * high, 0.0],
        keep: [sign * -uy, sign * ux, 0.0],
        depth,
    })
}

/// Sets a section view's camera to its cut, so a sheet showing it draws the cut as it lies.
fn set_camera_to_cut(view: &mut SavedView, cut: &SectionCut) {
    view.target = [
        (cut.start[0] + cut.end[0]) / 2.0,
        (cut.start[1] + cut.end[1]) / 2.0,
        0.0,
    ];
    view.distance = cut.depth;
    view.axes = Some(cut.axes());
}

/// A section view's saved record. Its cut is worked out from its line, so it keeps none until its line goes.
fn section_view_record(name: String, cut: SectionCut) -> SavedView {
    let middle = [
        (cut.start[0] + cut.end[0]) / 2.0,
        (cut.start[1] + cut.end[1]) / 2.0,
        0.0,
    ];
    SavedView {
        crop: None,
        id: 0,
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
        folder: None,
        scale: None,
        look: None,
        display: None,
        section_cut: None,
    }
}

impl Document {
    /// The section line a saved view follows, if it is a section view whose viewpoint is a section line.
    fn section_line_of(&self, view: &SavedView) -> Option<u64> {
        if view.kind != SECTION_KIND {
            return None;
        }
        match self.viewpoint_of(view.id) {
            Some(Viewpoint::Section(line)) => Some(*line),
            _ => None,
        }
    }

    /// The ids of the section views that follow this section line.
    pub(crate) fn section_view_ids_of(&self, line: u64) -> Vec<u64> {
        self.views()
            .iter()
            .filter(|view| self.section_line_of(view) == Some(line))
            .map(|view| view.id)
            .collect()
    }

    /// The cut of a section line as it lies now, from its path.
    fn live_cut(&self, line: u64, flip: bool, depth: f64) -> Option<SectionCut> {
        let points = self.state.object(line)?.curve()?.sample().ok()?;
        cut_of_path(&points, flip, depth)
    }

    /// The cut a section view makes now: worked out from its line while the line exists, otherwise the cut
    /// it kept. None for a view that is not a section view, or one whose line has gone with no kept cut.
    #[must_use]
    pub fn section_cut_of(&self, view: &SavedView) -> Option<SectionCut> {
        if view.kind != SECTION_KIND {
            return None;
        }
        let live = self.section_line_of(view).and_then(|line| {
            let settings = self.section_line_settings(line)?;
            self.live_cut(line, settings.flip, settings.depth)
        });
        live.or(view.section_cut)
    }

    /// Whether the Views panel shows a view: every view except a section view with nothing to cut.
    #[must_use]
    pub fn shows_view(&self, view: &SavedView) -> bool {
        view.kind != SECTION_KIND || self.section_cut_of(view).is_some()
    }

    /// The section views that make a cut, oldest first.
    #[must_use]
    pub fn section_views(&self) -> Vec<&SavedView> {
        self.views()
            .iter()
            .filter(|view| view.kind == SECTION_KIND && self.section_cut_of(view).is_some())
            .collect()
    }

    /// Makes the section view of a section line, named by its reference. Returns false when `line` is no
    /// section line, has no length, already has a view, or its reference is another view's name.
    pub fn add_section_view(&mut self, line: u64) -> bool {
        if !self.section_view_ids_of(line).is_empty() {
            return false;
        }
        let Some(settings) = self.section_line_settings(line) else {
            return false;
        };
        if let Some(view) = self.saved_view(&settings.reference) {
            if view.kind != SECTION_KIND || self.section_line_of(view).is_some() {
                return false;
            }
        }
        // A view left behind by an undone line has no line now; its name is free for the new one.
        self.delete_view(&settings.reference);
        let Some(cut) = self.live_cut(line, settings.flip, settings.depth) else {
            return false;
        };
        let name = settings.reference;
        self.save_view(section_view_record(name.clone(), cut));
        let Some(id) = self.saved_view(&name).map(|view| view.id) else {
            return false;
        };
        self.set_viewpoint(id, Some(Viewpoint::Section(line)))
    }

    /// Renames a section view, and with it its line's reference. False when there is no section view called
    /// `old`, the new name is empty, or another line or view has it.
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
                .is_some_and(|other| other.id != view.id)
        {
            return false;
        }
        match self.section_line_of(&view) {
            Some(line) if self.section_line_settings(line).is_some() => {
                self.set_section_line_reference(line, new)
            }
            _ => self.rename_view(&view.name, new),
        }
    }

    /// Forgets a section view. Its line stays, and can make it again. False when there is no such view.
    pub fn delete_section_view(&mut self, name: &str) -> bool {
        match self.saved_view(name) {
            Some(view) if view.kind == SECTION_KIND => self.delete_view(name),
            _ => false,
        }
    }

    /// Brings every section view that has its line up to date with the line as it lies now, so a sheet
    /// showing it draws the change. Called after each change, undo and redo.
    pub(crate) fn refresh_section_views(&mut self) {
        let updates: Vec<(usize, SectionCut)> = self
            .views()
            .iter()
            .enumerate()
            .filter(|(_, view)| self.section_line_of(view).is_some())
            .filter_map(|(index, view)| Some((index, self.section_cut_of(view)?)))
            .collect();
        for (index, cut) in updates {
            set_camera_to_cut(&mut self.views[index], &cut);
            self.views[index].section_cut = Some(cut);
        }
    }

    /// Before lines go: each section view of a removed line keeps the cut it has now. Its viewpoint stays,
    /// so it still says its line is gone. Returns the names of those views, so the caller can say so.
    pub(crate) fn keep_section_cuts(&mut self, ids: &[u64]) -> Vec<String> {
        let updates: Vec<(usize, SectionCut, String)> = self
            .views()
            .iter()
            .enumerate()
            .filter(|(_, view)| {
                self.section_line_of(view)
                    .is_some_and(|line| ids.contains(&line))
            })
            .filter_map(|(index, view)| {
                Some((index, self.section_cut_of(view)?, view.name.clone()))
            })
            .collect();
        let mut kept = Vec::new();
        for (index, cut, name) in updates {
            set_camera_to_cut(&mut self.views[index], &cut);
            self.views[index].section_cut = Some(cut);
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
    fn a_jogged_line_cuts_straight_along_its_first_piece() {
        let points = [
            [0.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [3.0, 10.0, 0.0],
            [3.0, 20.0, 0.0],
        ];
        let cut = cut_of_path(&points, false, 5.0).expect("a cut");
        assert_eq!(cut.keep, [-1.0, 0.0, 0.0]);
        assert_eq!(cut.start, [0.0, 0.0, 0.0]);
        assert_eq!(cut.end, [0.0, 20.0, 0.0]);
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
        doc.remove(&[line]);
        assert_eq!(cut(&doc, "A"), last);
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
    fn a_view_whose_line_was_never_kept_is_not_shown() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        let id = doc.saved_view("A").expect("a view").id;
        assert!(
            doc.set_viewpoint(id, None),
            "undoing the line takes its viewpoint back"
        );
        assert!(doc.section_views().is_empty());
        let view = doc.saved_view("A").expect("the view is still saved");
        assert!(!doc.shows_view(view));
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

    #[test]
    fn creating_a_line_with_its_view_is_one_undo_step() {
        let mut doc = Document::default();
        let before = doc.state().clone();
        let line = doc
            .add_section_line(vec![[5.0, -2.0, 0.0], [5.0, 12.0, 0.0]], 10.0, "A")
            .expect("a line");
        assert!(doc.add_section_view(line));
        doc.record_change(before);
        assert!(doc.undo());
        assert!(
            doc.section_views().is_empty(),
            "the view goes with its line"
        );
        assert!(doc.redo());
        assert_eq!(doc.section_views().len(), 1, "and comes back with it");
    }

    #[test]
    fn a_new_line_takes_the_name_an_undone_line_left_free() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        let id = doc.saved_view("A").expect("a view").id;
        doc.set_viewpoint(id, None);
        doc.remove(&[line]);
        let again = doc
            .add_section_line(vec![[5.0, -2.0, 0.0], [5.0, 12.0, 0.0]], 10.0, "A")
            .expect("a line");
        assert!(doc.add_section_view(again));
        assert_eq!(doc.section_views().len(), 1);
    }

    #[test]
    fn a_removed_line_leaves_its_view_showing_its_last_cut() {
        let (mut doc, line) = house();
        doc.add_section_view(line);
        let before = doc.state().clone();
        doc.translate(&[line], [3.0, 0.0, 0.0]);
        doc.record_change(before);
        let moved = cut(&doc, "A");
        doc.remove(&[line]);
        let view = doc.saved_view("A").expect("a view");
        assert_eq!(
            view.target,
            [8.0, 5.0, 0.0],
            "the camera stays at the last cut"
        );
        assert_eq!(view.distance, 10.0);
        assert_eq!(doc.section_cut_of(view), Some(moved));
    }
}
