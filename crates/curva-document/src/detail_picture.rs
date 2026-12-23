//! A detail's picture and the view it shows: a detail that moves takes its view with it, and every
//! other unlocked detail showing that view follows (spec `layouts-and-views-panels.md` §4). Each
//! detail keeps its own scale and frame.

use crate::Document;
use crate::layouts::Detail;
use curva_kernel::Point;

impl Document {
    /// Shares the picture of the detail `frame` with the view it shows, and with every other
    /// unlocked detail showing that view. A locked view keeps its picture. Returns whether any
    /// picture was shared.
    pub fn share_detail_picture(&mut self, frame: u64) -> bool {
        let Some(view_id) = self.state.detail_views.get(&frame).copied() else {
            return false;
        };
        let Some(source) = crate::sheet::detail_in(&self.state, frame).cloned() else {
            return false;
        };
        let Some(mut saved) = self.view_by_id(view_id).cloned() else {
            return false;
        };
        if saved.locked {
            return false;
        }
        saved.kind.clone_from(&source.projection);
        saved.target = source.target;
        saved.distance = source.distance;
        saved.parallel = source.projection != "Perspective";
        saved.lens = source.look.and_then(|look| look.lens);
        saved.axes = source.look.map(|look| axes_of(look.direction, look.up));
        self.save_view(saved);
        let others: Vec<u64> = self
            .state
            .layouts
            .iter()
            .flat_map(|layout| &layout.details)
            .filter(|detail| detail.frame != frame && !detail.locked)
            .filter(|detail| self.state.detail_views.get(&detail.frame) == Some(&view_id))
            .map(|detail| detail.frame)
            .collect();
        for other in &others {
            self.change_detail(*other, |detail| copy_picture(detail, &source));
        }
        true
    }
}

/// The forward, right and up of a view looking along `direction` with `up` on the sheet, as the
/// saved views keep them.
fn axes_of(direction: Point, up: Point) -> [Point; 3] {
    let back = [-direction[0], -direction[1], -direction[2]];
    let right = [
        up[1] * back[2] - up[2] * back[1],
        up[2] * back[0] - up[0] * back[2],
        up[0] * back[1] - up[1] * back[0],
    ];
    [direction, right, up]
}

/// Takes the picture of `source` into `detail`, keeping its own scale and frame.
fn copy_picture(detail: &mut Detail, source: &Detail) {
    detail.projection.clone_from(&source.projection);
    detail.look = source.look;
    detail.target = source.target;
    detail.distance = source.distance;
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layouts::{Detail, paper_size};
    use crate::views::SavedView;
    use curva_kernel::Point;

    fn view(name: &str) -> SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name, "kind": "Top", "target": [1.0, 2.0, 0.0], "yaw": 0.0, "pitch": 0.0,
            "distance": 5.0, "parallel": true, "scale": 0.02,
        }))
        .unwrap()
    }

    fn frames(doc: &Document) -> Vec<u64> {
        doc.state()
            .layouts
            .iter()
            .flat_map(|layout| &layout.details)
            .map(|detail: &Detail| detail.frame)
            .collect()
    }

    fn target_of(doc: &Document, frame: u64) -> Point {
        doc.state()
            .layouts
            .iter()
            .flat_map(|layout| &layout.details)
            .find(|detail| detail.frame == frame)
            .map(|detail| detail.target)
            .unwrap()
    }

    #[test]
    fn a_moved_detail_takes_its_view_and_the_other_unlocked_details_showing_it() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let id = doc.saved_view("Plan").unwrap().id;
        let paper = paper_size("A3").unwrap();
        let first = doc.add_layout("A-101".to_owned(), paper, true);
        let second = doc.add_layout("A-102".to_owned(), paper, true);
        let third = doc.add_layout("A-103".to_owned(), paper, true);
        doc.place_view_in_free_space(id, first, None, None).unwrap();
        doc.place_view_in_free_space(id, second, None, None)
            .unwrap();
        doc.place_view_in_free_space(id, third, None, None).unwrap();
        let [moved, follower, locked] = [frames(&doc)[0], frames(&doc)[1], frames(&doc)[2]];
        doc.change_detail(locked, |d| d.locked = true);
        doc.change_detail(moved, |d| d.target = [5.0, 6.0, 0.0]);
        assert!(doc.share_detail_picture(moved));
        assert_eq!(target_of(&doc, follower), [5.0, 6.0, 0.0], "follows");
        assert_eq!(
            target_of(&doc, locked),
            [1.0, 2.0, 0.0],
            "a locked detail keeps its picture"
        );
        assert_eq!(
            doc.saved_view("Plan").unwrap().target,
            [5.0, 6.0, 0.0],
            "the view takes it"
        );
    }

    #[test]
    fn a_locked_view_keeps_its_picture() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let id = doc.saved_view("Plan").unwrap().id;
        let sheet = doc.add_layout("A-101".to_owned(), paper_size("A3").unwrap(), true);
        doc.place_view_in_free_space(id, sheet, None, None).unwrap();
        let frame = frames(&doc)[0];
        let mut locked = doc.saved_view("Plan").unwrap().clone();
        locked.locked = true;
        doc.save_view(locked);
        doc.change_detail(frame, |d| d.target = [9.0, 9.0, 0.0]);
        assert!(!doc.share_detail_picture(frame));
        assert_eq!(doc.saved_view("Plan").unwrap().target, [1.0, 2.0, 0.0]);
    }
}
