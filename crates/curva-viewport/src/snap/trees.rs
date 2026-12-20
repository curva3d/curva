//! The trees that picking and snapping search, made away from the frame.

use super::{SNAP_REACH, SnapSet, box_beyond, places, point_gap};
use crate::Outlines;
use crate::camera::Projector;
use crate::index::BoxTree;
use curva_kernel::Point;
use rayon::prelude::*;
use std::sync::atomic::Ordering;

/// The objects' boxes and the snap places, each in a tree of boxes (#130), so picking and
/// snapping look only at what is near the cursor. Each tree is made once per model: by
/// [`Outlines::prepare_snapping`] away from the frame, or else the first time it is asked for.
/// Picking needs only the objects' tree, much smaller than the places'. Copies of the outlines
/// share the trees. A question asked while a tree is being made does not wait for it: it tries
/// every object or place in turn, with the same answer (#1182).
#[derive(Clone, Debug, Default)]
pub(crate) struct SnapIndex {
    /// One item per entry of `Outlines::objects`, by its box.
    pub(super) objects: std::sync::Arc<std::sync::OnceLock<BoxTree>>,
    /// The entries of `Outlines::sites`, by kind.
    pub(super) sites: std::sync::Arc<std::sync::OnceLock<places::PlaceTrees>>,
    /// Set once a thread has been asked to make the trees.
    pub(super) preparing: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// Outlines compare by what they hold; the index is only a quicker way to search it.
impl PartialEq for SnapIndex {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Outlines {
    /// Starts making the trees picking and snapping search, on a thread of their own, so that the
    /// first snap after a change does not hold up a frame while they are made (half a second for
    /// a scene of 60,000 objects). Snapping before they are ready does without them.
    pub fn prepare_snapping(&self) {
        let index = self.snap_index.clone();
        let boxes = self.object_boxes();
        let kinds = places::parted(&self.sites);
        index.preparing.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            index.objects.get_or_init(|| BoxTree::new(boxes));
            index.sites.get_or_init(|| places::PlaceTrees::new(kinds));
        });
    }

    /// Each object's box, in order; an object without one is never skipped.
    fn object_boxes(&self) -> Vec<(Point, Point)> {
        let everywhere = ([f64::NEG_INFINITY; 3], [f64::INFINITY; 3]);
        (0..self.objects.len())
            .map(|object| self.boxes.get(object).copied().unwrap_or(everywhere))
            .collect()
    }

    /// Waits until the trees are made, however they are being made. For the benchmark, which
    /// measures a settled window: a person's snap does not wait (#1182).
    pub fn wait_for_snapping(&self) {
        let _ = self
            .snap_index
            .objects
            .get_or_init(|| BoxTree::new(self.object_boxes()));
        let _ = self
            .snap_index
            .sites
            .get_or_init(|| places::PlaceTrees::new(places::parted(&self.sites)));
    }

    /// The objects' tree; `None` while a thread is still making it.
    fn object_tree(&self) -> Option<&BoxTree> {
        let tree = &self.snap_index.objects;
        if self.snap_index.preparing.load(Ordering::Relaxed) {
            return tree.get();
        }
        Some(tree.get_or_init(|| BoxTree::new(self.object_boxes())))
    }

    /// The places' trees; `None` while a thread is still making them.
    pub(super) fn place_trees(&self) -> Option<&places::PlaceTrees> {
        let trees = &self.snap_index.sites;
        if self.snap_index.preparing.load(Ordering::Relaxed) {
            return trees.get();
        }
        Some(trees.get_or_init(|| places::PlaceTrees::new(places::parted(&self.sites))))
    }

    /// The entries of `objects` whose boxes come within `reach` pixels of the cursor, in their
    /// own order: from the tree, or one by one while there is none.
    pub(super) fn within(&self, view: &Projector, (cursor, reach): ([f64; 2], f64)) -> Vec<usize> {
        let keep = |bounds| !box_beyond(view, bounds, (cursor, reach));
        if let Some(tree) = self.object_tree() {
            return tree.query(keep);
        }
        let boxes = self.object_boxes();
        (0..boxes.len())
            .into_par_iter()
            .filter(|&object| keep(boxes[object]))
            .collect()
    }

    /// What [`places::PlaceTrees::nearest`] gives, found by trying every place: the number in
    /// `sites` of the nearest one that `seen` takes, and its distance.
    pub(super) fn nearest_site_one_by_one(
        &self,
        view: &Projector,
        cursor: [f64; 2],
        set: &SnapSet,
        seen: &dyn Fn(Point) -> bool,
    ) -> Option<(usize, f64)> {
        let mut offered: Vec<(f64, usize)> = self
            .sites
            .par_iter()
            .enumerate()
            .filter(|(_, site)| set.has(site.kind))
            .filter_map(|(at, site)| {
                let distance = point_gap(view, cursor, site.point)?;
                (distance <= SNAP_REACH).then_some((distance, at))
            })
            .collect();
        offered.par_sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        offered
            .into_iter()
            .find(|&(_, at)| seen(self.sites[at].point))
            .map(|(distance, at)| (at, distance))
    }

    /// The entries of `objects` whose boxes come within `reach` pixels of the cursor, in their own
    /// order; the rest cannot be picked or snapped to there.
    pub(crate) fn objects_near(
        &self,
        view: &Projector,
        (cursor, reach): ([f64; 2], f64),
    ) -> Vec<usize> {
        self.within(view, (cursor, reach))
    }
}
