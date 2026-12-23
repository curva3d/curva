//! Clipping planes (spec `layouts.md` §3): a rectangle in the model that cuts away everything on
//! its back side in the views it is enabled in, with closed solids it cuts filled by its section
//! style. The rectangle is an ordinary curve, so it moves, turns and is picked like any other;
//! this holds what it does.

use crate::Document;
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// A view a clipping plane can cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClipView {
    /// One of the model's viewports, by its place (0 to 3).
    Viewport(usize),
    /// A detail on a layout, by its frame.
    Detail(u64),
    /// A saved view, by its id: the cut the view carries. Every pane and detail that shows the view
    /// cuts the same way; a pane's own edits change its cut only until the view is updated.
    /// The planes list their views as cut by what is shown, so a section line can own this cut
    /// later (#1416) by a source of its own.
    View(u64),
}

/// How the cut faces of closed solids are filled.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SectionFill {
    /// Left open: the cut shows the inside.
    None,
    /// Filled with a colour, red, green and blue from 0 to 1.
    Solid([f32; 3]),
}

impl Default for SectionFill {
    fn default() -> Self {
        Self::Solid([0.55, 0.56, 0.6])
    }
}

/// A clipping plane's record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClippingPlane {
    /// The rectangle that is the plane.
    pub frame: u64,
    /// Whether it keeps the other side.
    pub flipped: bool,
    /// The views it cuts.
    pub views: Vec<ClipView>,
    /// How it fills the cut faces of closed solids.
    pub section: SectionFill,
    /// A hatch pattern drawn over its fill, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hatch: Option<crate::section::SectionHatch>,
}

/// A clipping plane where it lies now: a point on it, and the direction of the side it keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneCut {
    /// The rectangle that is the plane.
    pub frame: u64,
    /// A point on the plane.
    pub origin: Point,
    /// The side kept, of length 1.
    pub keep: Point,
    /// How it fills the cut faces of closed solids.
    pub section: SectionFill,
}

impl PlaneCut {
    /// The plane as the graphics card cuts with it: `[nx, ny, nz, d]`, cutting away where
    /// `n·p + d > 0`.
    #[must_use]
    pub fn for_drawing(&self) -> [f32; 4] {
        let n = self.keep.map(|v| -v);
        let d = (0..3).map(|i| self.keep[i] * self.origin[i]).sum::<f64>();
        #[allow(clippy::cast_possible_truncation)]
        [n[0] as f32, n[1] as f32, n[2] as f32, d as f32]
    }

    /// Whether a point is cut away.
    #[must_use]
    pub fn cuts(&self, p: Point) -> bool {
        (0..3)
            .map(|i| self.keep[i] * (p[i] - self.origin[i]))
            .sum::<f64>()
            < 0.0
    }
}

/// The plane of a closed polygon, by Newell's method: its middle and its unit normal.
fn plane_of(points: &[Point]) -> Option<(Point, Point)> {
    if points.len() < 3 {
        return None;
    }
    let mut normal = [0.0; 3];
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        normal[0] += (a[1] - b[1]) * (a[2] + b[2]);
        normal[1] += (a[2] - b[2]) * (a[0] + b[0]);
        normal[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length < 1e-12 {
        return None;
    }
    #[allow(clippy::cast_precision_loss)]
    let count = points.len() as f64;
    let middle = std::array::from_fn(|k| points.iter().map(|p| p[k]).sum::<f64>() / count);
    Some((middle, normal.map(|v| v / length)))
}

impl Document {
    /// The view being drawn in: the active viewport, or the detail entered on a sheet. A new
    /// clipping plane cuts only this view, as in Rhino (#813). Perspective until the app says.
    #[must_use]
    pub fn drawing_in(&self) -> ClipView {
        self.drawing_in.unwrap_or(ClipView::Viewport(1))
    }

    /// Sets the view being drawn in; the app sets it each frame.
    pub fn set_drawing_in(&mut self, view: ClipView) {
        self.drawing_in = Some(view);
    }

    /// Adds a clipping plane's record for the rectangle `frame`.
    pub fn add_clipping_plane(&mut self, plane: ClippingPlane) {
        self.state.clipping_planes.push(plane);
    }

    /// The clipping plane made by the rectangle `frame`.
    #[must_use]
    pub fn clipping_plane_of(&self, frame: u64) -> Option<&ClippingPlane> {
        self.state.clipping_planes.iter().find(|c| c.frame == frame)
    }

    /// Changes the clipping plane made by the rectangle `frame`.
    pub fn change_clipping_plane(&mut self, frame: u64, change: impl FnOnce(&mut ClippingPlane)) {
        if let Some(plane) = self
            .state
            .clipping_planes
            .iter_mut()
            .find(|c| c.frame == frame)
        {
            change(plane);
        }
    }

    /// The clipping planes cutting `view`, where they lie now. A plane whose rectangle is
    /// gone, hidden or not flat cuts nothing.
    #[must_use]
    pub fn planes_cutting(&self, view: ClipView) -> Vec<PlaneCut> {
        // A detail also takes the cut of the saved view it shows.
        let shown = match view {
            ClipView::Detail(frame) => self
                .state
                .detail_views
                .get(&frame)
                .map(|id| ClipView::View(*id)),
            _ => None,
        };
        let mut cuts: Vec<PlaneCut> = self
            .state
            .clipping_planes
            .iter()
            .filter(|c| c.views.contains(&view) || shown.is_some_and(|s| c.views.contains(&s)))
            .filter_map(|c| self.cut_of(c))
            .collect();
        // A section view also cuts by its own line, worked out where the line is now.
        let section = [Some(view), shown]
            .into_iter()
            .flatten()
            .find_map(|v| match v {
                ClipView::View(id) => Some(id),
                _ => None,
            })
            .or(match view {
                ClipView::Viewport(pane) => self.pane_section_views.get(&pane).copied(),
                _ => None,
            });
        if let Some(id) = section {
            cuts.extend(self.section_cut(id));
        }
        cuts
    }

    /// Gives a saved view the cut of a pane: every plane the pane cuts now cuts the view too, and
    /// the others no longer do. Used when a view is saved or updated from a pane.
    pub fn save_pane_cut_to_view(&mut self, view: u64, pane: usize) {
        let (pane, view) = (ClipView::Viewport(pane), ClipView::View(view));
        self.edit_cuts(|plane| {
            let cuts_pane = plane.views.contains(&pane);
            plane.views.retain(|v| *v != view);
            if cuts_pane {
                plane.views.push(view);
            }
        });
    }

    /// Gives a pane the cut of a saved view: the pane cuts what the view cuts, and nothing more.
    /// Its own later edits change only the pane until the view is updated.
    pub fn pane_takes_view_cut(&mut self, view: u64, pane: usize) {
        self.pane_section_views.insert(pane, view);
        let (pane, view) = (ClipView::Viewport(pane), ClipView::View(view));
        self.edit_cuts(|plane| {
            let cuts_view = plane.views.contains(&view);
            plane.views.retain(|v| *v != pane);
            if cuts_view {
                plane.views.push(pane);
            }
        });
    }

    /// The section view a pane took the cut of, if it has one; a pane with one shows that section.
    #[must_use]
    pub fn pane_section_view(&self, pane: usize) -> Option<u64> {
        self.pane_section_views.get(&pane).copied()
    }

    /// Changes the cut of every plane that `edit` changes, as one undo step, and only when a
    /// plane really changes: undo then brings back the cut before it, and no earlier change.
    fn edit_cuts(&mut self, edit: impl Fn(&mut ClippingPlane)) {
        let mut planes = self.state.clipping_planes.clone();
        for plane in &mut planes {
            edit(plane);
        }
        if planes != self.state.clipping_planes {
            let before = self.state.clone();
            self.record_change(before);
            self.state.clipping_planes = planes;
        }
    }

    /// The clipping plane whose rectangle is `frame`, where it lies now, whatever views it
    /// cuts; `None` for an object that is not a clipping plane, or one hidden or not flat.
    #[must_use]
    pub fn plane_cut_of(&self, frame: u64) -> Option<PlaneCut> {
        self.cut_of(self.clipping_plane_of(frame)?)
    }

    pub(crate) fn cut_of(&self, c: &ClippingPlane) -> Option<PlaneCut> {
        let frame = self.state.objects.iter().find(|o| o.id == c.frame)?;
        if frame.hidden {
            return None;
        }
        let mut points = frame.curve()?.sample().ok()?;
        // A closed curve's samples end where they start.
        if points.len() > 3 && points.first() == points.last() {
            points.pop();
        }
        let (origin, normal) = plane_of(&points)?;
        let keep = if c.flipped {
            normal.map(|v| -v)
        } else {
            normal
        };
        Some(PlaneCut {
            frame: c.frame,
            origin,
            keep,
            section: c.section,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    fn square(z: f64) -> Curve {
        Curve::polyline(
            vec![
                [0.0, 0.0, z],
                [10.0, 0.0, z],
                [10.0, 10.0, z],
                [0.0, 10.0, z],
            ],
            true,
        )
        .unwrap()
    }

    #[test]
    fn a_plane_cuts_away_its_back_side_in_the_views_it_is_on_in() {
        let mut doc = Document::default();
        let frame = doc.add(square(5.0));
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: false,
            views: vec![ClipView::Viewport(1)],
            section: SectionFill::default(),
            hatch: None,
        });
        assert!(doc.planes_cutting(ClipView::Viewport(0)).is_empty());
        let [cut] = doc.planes_cutting(ClipView::Viewport(1))[..] else {
            panic!("one plane");
        };
        // Drawn counter-clockwise from above, it keeps what is above it.
        assert!((cut.keep[2] - 1.0).abs() < 1e-9);
        assert!(cut.cuts([5.0, 5.0, 0.0]));
        assert!(!cut.cuts([5.0, 5.0, 9.0]));
        let [nx, ny, nz, d] = cut.for_drawing();
        let cut_away = |p: [f32; 3]| nx * p[0] + ny * p[1] + nz * p[2] + d > 0.0;
        assert!(cut_away([5.0, 5.0, 0.0]) && !cut_away([5.0, 5.0, 9.0]));
        doc.change_clipping_plane(frame, |c| c.flipped = true);
        assert!(!doc.planes_cutting(ClipView::Viewport(1))[0].cuts([5.0, 5.0, 0.0]));
    }

    #[test]
    fn a_hidden_or_deleted_plane_cuts_nothing() {
        let mut doc = Document::default();
        let frame = doc.add(square(0.0));
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: false,
            views: vec![ClipView::Detail(7)],
            section: SectionFill::None,
            hatch: None,
        });
        assert_eq!(doc.planes_cutting(ClipView::Detail(7)).len(), 1);
        doc.hide(&[frame]);
        assert!(doc.planes_cutting(ClipView::Detail(7)).is_empty());
        doc.show_all();
        doc.remove(&[frame]);
        assert!(doc.planes_cutting(ClipView::Detail(7)).is_empty());
    }

    /// A saved view built from JSON, as the view tests do, so the fields left out are defaults.
    fn view(name: &str) -> crate::views::SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name,
            "kind": "Top",
            "target": [0.0, 0.0, 0.0],
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": 5.0,
            "parallel": true,
        }))
        .unwrap()
    }

    #[test]
    fn a_view_saved_from_a_pane_carries_that_panes_cut() {
        let mut doc = Document::default();
        let frame = doc.add(square(5.0));
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: false,
            views: vec![ClipView::Viewport(0)],
            section: SectionFill::None,
            hatch: None,
        });
        doc.save_view(view("Plan"));
        let id = doc.saved_view("Plan").unwrap().id;
        assert!(doc.planes_cutting(ClipView::View(id)).is_empty());
        doc.save_pane_cut_to_view(id, 0);
        assert_eq!(doc.planes_cutting(ClipView::View(id)).len(), 1);
        // Pane 1 is not the pane saved from, so the view does not cut for it.
        assert!(doc.planes_cutting(ClipView::Viewport(1)).is_empty());
    }

    #[test]
    fn a_pane_edit_reaches_the_view_only_on_update() {
        let mut doc = Document::default();
        let first = doc.add(square(5.0));
        let second = doc.add(square(7.0));
        doc.add_clipping_plane(ClippingPlane {
            frame: first,
            flipped: false,
            views: vec![ClipView::Viewport(0)],
            section: SectionFill::None,
            hatch: None,
        });
        doc.save_view(view("Plan"));
        let id = doc.saved_view("Plan").unwrap().id;
        doc.save_pane_cut_to_view(id, 0);
        // A pane showing the view takes the view's cut.
        doc.pane_takes_view_cut(id, 1);
        assert_eq!(doc.planes_cutting(ClipView::Viewport(1)).len(), 1);
        // Its own edit: a second plane is added to pane 1 only.
        doc.add_clipping_plane(ClippingPlane {
            frame: second,
            flipped: false,
            views: vec![ClipView::Viewport(1)],
            section: SectionFill::None,
            hatch: None,
        });
        assert_eq!(doc.planes_cutting(ClipView::Viewport(1)).len(), 2);
        assert_eq!(doc.planes_cutting(ClipView::View(id)).len(), 1);
        // Update from pane 1 gives the view pane 1's cut.
        doc.save_pane_cut_to_view(id, 1);
        assert_eq!(doc.planes_cutting(ClipView::View(id)).len(), 2);
    }

    #[test]
    fn a_detail_showing_a_view_takes_the_views_cut() {
        let mut doc = Document::default();
        let frame = doc.add(square(5.0));
        doc.save_view(view("Section A"));
        let id = doc.saved_view("Section A").unwrap().id;
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: false,
            views: vec![ClipView::View(id)],
            section: SectionFill::None,
            hatch: None,
        });
        doc.state.detail_views.insert(42, id);
        assert_eq!(doc.planes_cutting(ClipView::Detail(42)).len(), 1);
        // Another detail, showing no view, takes no cut from it.
        assert!(doc.planes_cutting(ClipView::Detail(43)).is_empty());
    }

    #[test]
    fn a_view_cut_change_is_one_undo_step_and_leaves_the_earlier_change_alone() {
        let mut doc = Document::default();
        let frame = doc.add(square(5.0));
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: false,
            views: vec![ClipView::Viewport(0)],
            section: SectionFill::None,
            hatch: None,
        });
        doc.save_view(view("Plan"));
        let id = doc.saved_view("Plan").unwrap().id;
        let steps = doc.undo_held().0;
        doc.save_pane_cut_to_view(id, 0);
        assert_eq!(doc.undo_held().0, steps + 1);
        // Saving the same cut again changes nothing, so it adds no step.
        doc.save_pane_cut_to_view(id, 0);
        assert_eq!(doc.undo_held().0, steps + 1);
        // A pane taking the view's cut is one step; undo takes it back and nothing else.
        doc.pane_takes_view_cut(id, 1);
        assert_eq!(doc.planes_cutting(ClipView::Viewport(1)).len(), 1);
        assert!(doc.undo());
        assert!(doc.planes_cutting(ClipView::Viewport(1)).is_empty());
        assert_eq!(doc.planes_cutting(ClipView::View(id)).len(), 1);
        assert_eq!(doc.planes_cutting(ClipView::Viewport(0)).len(), 1);
        assert!(doc.undo());
        assert_eq!(doc.undo_held().0, steps);
    }

    /// A pane whose saved section view takes its plane's cut: the pane records its section view, and the
    /// view keeps the cut the pane made. This is what a pane's section page is drawn from.
    #[test]
    fn a_pane_section_view_keeps_the_cut_of_its_plane() {
        let mut doc = Document::default();
        let frame = doc.add(square(5.0));
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: false,
            views: vec![ClipView::Viewport(0)],
            section: SectionFill::None,
            hatch: None,
        });
        doc.save_view(view("Plan"));
        let id = doc.saved_view("Plan").unwrap().id;
        doc.save_pane_cut_to_view(id, 0);
        doc.pane_takes_view_cut(id, 0);
        assert_eq!(doc.pane_section_view(0), Some(id));
        assert_eq!(doc.planes_cutting(ClipView::View(id)).len(), 1);
    }
}
