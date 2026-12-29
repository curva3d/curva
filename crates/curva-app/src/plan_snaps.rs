//! Object snaps on a plan page: the ends, middles and crossings of the page's lines, where the page shows
//! them, on the level's floor (live-plans spec §2). The other snaps come from the 3D view.

use std::collections::HashSet;

use crate::*;
use curva_viewport::plan_pick::PageSnap;

/// How far a page snap reaches on screen, in pixels, as the 3D snaps do.
const PAGE_SNAP_REACH: f64 = 12.0;

impl Curva {
    /// The page's snap for a cursor at `screen` in viewport `pane`: an end, middle or crossing that `set`
    /// asks for, within reach, on the level's floor. `None` when the viewport shows no page or none is in
    /// reach, so the 3D snaps answer.
    pub(crate) fn page_snap(
        &self,
        pane: usize,
        screen: [f64; 2],
        size: [f64; 2],
        set: &SnapSet,
    ) -> Option<SnapHit> {
        let kinds = [set.end, set.mid, set.intersection];
        if !kinds.iter().any(|&asked| asked) {
            return None;
        }
        let index = self.plan_pages.borrow().index(pane)?;
        let state = self.doc.state();
        let unit = state.unit.millimetres();
        let camera = &self.panes[pane].camera;
        let model = camera.ground_point(screen, size)?;
        let beside = camera.ground_point([screen[0] + 1.0, screen[1]], size)?;
        let at = [model[0] * unit, model[1] * unit];
        // The reach is PAGE_SNAP_REACH screen pixels, in the page's millimetres.
        let per_pixel = (beside[0] - model[0]).hypot(beside[1] - model[1]) * unit;
        let reach = PAGE_SNAP_REACH * per_pixel;
        // Objects that can be snapped to, locked ones too as in Rhino, and that the page shows as they
        // are: not one with an edit held over the page.
        let held: HashSet<u64> = self
            .held_previews
            .iter()
            .flat_map(|held| held.ids())
            .collect();
        let snappable: HashSet<u64> = self.doc.snappable().into_iter().collect();
        let allowed = |id: u64| snappable.contains(&id) && !held.contains(&id);
        let (kind, page, source) = index.snap_source(at, reach, kinds, &allowed)?;
        let floor = state.levels.current().map_or(0.0, |level| level.elevation);
        let kind = match kind {
            PageSnap::End => SnapKind::End,
            PageSnap::Mid => SnapKind::Mid,
            PageSnap::Crossing => SnapKind::Intersection,
        };
        // The page rounds its points, so the snap takes the model's own point of its object when one
        // lies within reach of the page's; a crossing, or an object without one, keeps the page's point.
        let approx = [page[0] / unit, page[1] / unit];
        let exact = source
            .and_then(|id| state.objects.iter().find(|object| object.id == id))
            .and_then(|object| match &object.shape {
                curva_document::Shape::Curve(curve) => {
                    curve.sample().ok().map(|points| points.to_vec())
                }
                _ => None,
            })
            .and_then(|points: Vec<_>| nearest_model_point(&points, approx, reach / unit));
        let [x, y] = exact.unwrap_or(approx);
        Some(SnapHit {
            kind,
            point: [x, y, floor],
            tie: None,
        })
    }

    /// The 3D view's centre, perpendicular and nearest snaps, when the viewport shows its plan, land on
    /// the level's floor: their x and y stay as they are, and the height becomes the floor's. They come
    /// from the objects' own curves, so the page does not need arcs. Other snaps are left as they are.
    pub(crate) fn plan_floor(
        &self,
        pane: usize,
        aimed: Option<(Point, Option<SnapHit>)>,
    ) -> Option<(Point, Option<SnapHit>)> {
        let Some((_, Some(hit))) = aimed else {
            return aimed;
        };
        let on_plan = matches!(
            hit.kind,
            SnapKind::Center | SnapKind::Perpendicular | SnapKind::Near
        );
        if !on_plan || self.plan_pages.borrow().index(pane).is_none() {
            return aimed;
        }
        let floor = self
            .doc
            .state()
            .levels
            .current()
            .map_or(0.0, |level| level.elevation);
        let point = [hit.point[0], hit.point[1], floor];
        Some((point, Some(SnapHit { point, ..hit })))
    }
}

/// The point of `points` nearest `at` on the ground plane, if it lies within `reach`: the model's own
/// point, which a snap on the page takes in place of the page's rounded one.
fn nearest_model_point(points: &[Point], at: [f64; 2], reach: f64) -> Option<[f64; 2]> {
    points
        .iter()
        .map(|p| ([p[0], p[1]], (p[0] - at[0]).hypot(p[1] - at[1])))
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(p, _)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The page is 0.3 mm from a corner it rounded; the snap takes the model's corner, and a reach
    /// that does not hold the corner takes nothing.
    #[test]
    fn a_snap_takes_the_models_own_corner_not_the_pages_rounded_one() {
        let corners = [[0.0, 0.0, 0.0], [5000.0, 3000.0, 0.0]];
        assert_eq!(
            nearest_model_point(&corners, [4999.70, 2999.99], 5.0),
            Some([5000.0, 3000.0])
        );
        assert_eq!(nearest_model_point(&corners, [4999.70, 2999.99], 0.1), None);
    }
}
