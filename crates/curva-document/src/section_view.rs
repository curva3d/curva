//! The cut of a section view: the stretches its pieces cut from a section line, and the side it
//! keeps. A section view is a saved view whose cut is kept with it (see `SavedView::section_cut`).
//! Each section line makes its view when it is added; the view follows the line when the line
//! moves, turns, changes depth or flips, and keeps its last cut when the line is deleted.

use crate::Document;
use crate::clipping::{PlaneCut, SectionFill};
use crate::cutting::clipped_body;
use crate::views::SavedView;
use curva_kernel::hidden::{Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};
use serde::{Deserialize, Serialize};

/// The kind a section view has on the Views panel.
pub const KIND: &str = "Section";

/// Lengths and cosines closer than this to their limits count as parallel or square.
const SAME: f64 = 1e-6;

/// One piece's stretch of a cut: where it lies along the cut's direction, and how far it stands from the
/// cut's origin line towards the side kept.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stretch {
    /// Where the piece starts along the cut's direction.
    pub from: f64,
    /// Where the piece ends along the cut's direction.
    pub to: f64,
    /// How far the piece stands from the origin line, towards the side kept.
    pub offset: f64,
}

/// A section's cut: the stretches of its pieces, the side it keeps and how far it sees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionCut {
    /// The first piece's start, in plan (z is 0): the origin of the cut's direction.
    pub origin: Point,
    /// The first piece's direction, of length 1, in plan (z is 0).
    pub along: Point,
    /// The horizontal direction the view looks in, of length 1: the side the line looks to.
    pub keep: Point,
    /// The stretches the pieces cut, in the order the pieces are drawn.
    pub stretches: Vec<Stretch>,
    /// How far the view sees from the line, in model units.
    pub depth: f64,
    /// The section line it follows; 0 once that line is deleted, when the cut is kept as it was.
    #[serde(default)]
    pub line: u64,
    /// How high the view sees, in model units from the ground; `None` for the whole model, as
    /// every section has been until now.
    #[serde(default)]
    pub height: Option<f64>,
}

impl SectionCut {
    /// A point on the plane of the cut at `offset` from the origin line, towards the side kept.
    #[must_use]
    pub fn offset_origin(&self, offset: f64) -> Point {
        [
            self.origin[0] + self.keep[0] * offset,
            self.origin[1] + self.keep[1] * offset,
            0.0,
        ]
    }

    /// A point of plan on the page of this cut: across the cut (x, along its direction from its origin)
    /// and up (y, the height). The cut is square to the page, so its heights are the model heights.
    #[must_use]
    pub fn page_of(&self, p: Point) -> Point {
        let d = [p[0] - self.origin[0], p[1] - self.origin[1]];
        [d[0] * self.keep[1] - d[1] * self.keep[0], p[2], 0.0]
    }

    /// The cut of a section line through `points`, which looks to its left (or its right when
    /// `flip`), out to `depth`. Parallel pieces each give a stretch; a piece square to the first
    /// (a jog's step) cuts nothing. None when a piece runs at any other angle, or there is no
    /// direction to cut along.
    #[must_use]
    pub fn of(points: &[Point], flip: bool, depth: f64, line: u64) -> Option<SectionCut> {
        let [first, second, ..] = points else {
            return None;
        };
        let (dx, dy) = (second[0] - first[0], second[1] - first[1]);
        let len = dx.hypot(dy);
        if len <= 0.0 {
            return None;
        }
        let along = [dx / len, dy / len, 0.0];
        let side = if flip { -1.0 } else { 1.0 };
        let keep = [-along[1] * side, along[0] * side, 0.0];
        let origin = [first[0], first[1], 0.0];
        let mut stretches = Vec::new();
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
            let l = ux.hypot(uy);
            if l <= 0.0 {
                continue;
            }
            let (ux, uy) = (ux / l, uy / l);
            let cross = ux * along[1] - uy * along[0];
            let cos = ux * along[0] + uy * along[1];
            if cross.abs() < SAME {
                let pa = (a[0] - origin[0]) * along[0] + (a[1] - origin[1]) * along[1];
                let pb = (b[0] - origin[0]) * along[0] + (b[1] - origin[1]) * along[1];
                let offset = (a[0] - origin[0]) * keep[0] + (a[1] - origin[1]) * keep[1];
                stretches.push(Stretch {
                    from: pa.min(pb),
                    to: pa.max(pb),
                    offset,
                });
            } else if cos.abs() >= SAME {
                return None;
            }
        }
        if stretches.is_empty() {
            return None;
        }
        Some(SectionCut {
            height: None,
            origin,
            along,
            keep,
            stretches,
            depth,
            line,
        })
    }
}

impl Document {
    /// The plan points of a section line's polyline, or None if `object` is not one.
    fn section_points(&self, object: u64) -> Option<Vec<Point>> {
        match self
            .state
            .objects
            .iter()
            .find(|o| o.id == object)?
            .shape
            .curve()?
        {
            Curve::Polyline {
                points,
                closed: false,
            } => Some(points.clone()),
            Curve::Line { start, end } => Some(vec![*start, *end]),
            _ => None,
        }
    }

    /// Makes the section view of a section line just added, named for its reference. A line whose
    /// cut cannot be worked out makes no view.
    pub(crate) fn put_section_view(&mut self, line: u64, reference: &str) {
        let Some(record) = self
            .state
            .section_lines
            .iter()
            .find(|l| l.object == line)
            .cloned()
        else {
            return;
        };
        let Some(points) = self.section_points(line) else {
            return;
        };
        let Some(cut) = SectionCut::of(&points, record.flip, record.depth, line) else {
            return;
        };
        self.put_view(SavedView {
            name: format!("Section {reference}"),
            kind: KIND.to_owned(),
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
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: Some(cut),
        });
    }

    /// Works out again the cut of each section view that follows one of `lines`, after the line
    /// moved, turned, changed depth or flipped. A view whose line now makes no cut keeps its last.
    pub(crate) fn refresh_section_views(&mut self, lines: &[u64]) {
        for index in 0..self.views.len() {
            let Some(line) = self.views[index].section_cut.as_ref().map(|c| c.line) else {
                continue;
            };
            if line == 0 || !lines.contains(&line) {
                continue;
            }
            let Some(record) = self
                .state
                .section_lines
                .iter()
                .find(|l| l.object == line)
                .cloned()
            else {
                continue;
            };
            let Some(points) = self.section_points(line) else {
                continue;
            };
            if let Some(cut) = SectionCut::of(&points, record.flip, record.depth, line) {
                self.views[index].section_cut = Some(cut);
            }
        }
    }

    /// The section views that follow a section line are left with their last cut, unlinked from
    /// it, when the line is deleted.
    pub(crate) fn unlink_section_views(&mut self, lines: &[u64]) {
        for view in &mut self.views {
            if let Some(cut) = view.section_cut.as_mut()
                && lines.contains(&cut.line)
            {
                cut.line = 0;
            }
        }
    }
}

impl Document {
    /// The outlines a section view draws of its cut, on the page. Each stretch is cut at its own
    /// offset, over its own run along the cut, and only the material between that offset and the
    /// depth ahead is kept. The cut faces are drawn as outlines, and what stands behind them is
    /// drawn as the visible lines of that kept material, seen flat along the cut (as a detail
    /// draws a front view). The step of a jog is square to the cut and is not cut, so the stretches
    /// join with no line at the jog. The hatch and fill of the cut faces are not drawn yet.
    #[must_use]
    pub fn section_view_outlines(&self, cut: &SectionCut) -> Vec<Curve> {
        let mut out = Vec::new();
        let right = [cut.keep[1], -cut.keep[0], 0.0];
        for stretch in &cut.stretches {
            let plane = cut.offset_origin(stretch.offset);
            let mut kept_bodies = Vec::new();
            for object in &self.state().objects {
                let Some(body) = object.shape.body().filter(|b| b.is_solid()) else {
                    continue;
                };
                let Some(clipped) = clip_stretch(body, cut, stretch) else {
                    continue;
                };
                for outline in clipped.section(plane, cut.keep).unwrap_or_default() {
                    out.extend(page_line(&outline, cut));
                }
                kept_bodies.push(clipped);
            }
            // The view stands a unit behind the cut, so the plane of the cut is its base: a point of
            // the view plane is then a point on the page (across the cut, and the height).
            let view = View {
                eye: [plane[0] - cut.keep[0], plane[1] - cut.keep[1], 0.0],
                forward: cut.keep,
                right,
                up: [0.0, 0.0, 1.0],
                parallel: true,
            };
            for drawn in
                hidden_lines(&kept_bodies, &[], &view, Options::default()).unwrap_or_default()
            {
                if !drawn.visible {
                    continue;
                }
                let Ok(points) = drawn.curve.sample() else {
                    continue;
                };
                let page: Vec<Point> = points.iter().map(|p| [p[0], p[1], 0.0]).collect();
                if let Ok(line) = Curve::polyline(page, false) {
                    out.push(line);
                }
            }
        }
        out
    }
}

/// A curve of the cut's plane, on the page of the cut.
fn page_line(outline: &Curve, cut: &SectionCut) -> Option<Curve> {
    let points = outline.sample().ok()?;
    let page: Vec<Point> = points.iter().map(|p| cut.page_of(*p)).collect();
    Curve::polyline(page, false).ok()
}

/// The half of space a clipping plane keeps: the side `keep` points to, of the plane through `at`.
fn half_space(at: Point, keep: Point) -> PlaneCut {
    PlaneCut {
        frame: 0,
        origin: at,
        keep,
        section: SectionFill::None,
    }
}

/// The part of `body` that one stretch of `cut` shows: between the stretch's two ends along the
/// cut, and between its offset plane and the depth ahead of it. None when nothing is left.
fn clip_stretch(body: &Body, cut: &SectionCut, stretch: &Stretch) -> Option<Body> {
    let along_at = |d: f64| -> Point {
        let o = cut.offset_origin(stretch.offset);
        [o[0] + cut.along[0] * d, o[1] + cut.along[1] * d, 0.0]
    };
    let neg = |p: Point| [-p[0], -p[1], -p[2]];
    let far = cut.offset_origin(stretch.offset);
    let far = [
        far[0] + cut.keep[0] * cut.depth,
        far[1] + cut.keep[1] * cut.depth,
        0.0,
    ];
    let mut planes = vec![
        half_space(along_at(stretch.from), cut.along),
        half_space(along_at(stretch.to), neg(cut.along)),
        half_space(cut.offset_origin(stretch.offset), cut.keep),
        half_space(far, neg(cut.keep)),
    ];
    // A height limit keeps what is below it.
    if let Some(height) = cut.height {
        planes.push(half_space([0.0, 0.0, height], [0.0, 0.0, -1.0]));
    }
    let mut kept = body.clone();
    for plane in &planes {
        kept = clipped_body(&kept, plane).ok().flatten()?;
    }
    Some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64) -> Point {
        [x, y, 0.0]
    }

    #[test]
    fn a_straight_line_cuts_one_stretch_on_its_own_origin_line() {
        let cut =
            SectionCut::of(&[at(0.0, 0.0), at(5000.0, 0.0)], false, 10000.0, 7).expect("a cut");
        assert_eq!(
            cut.stretches,
            vec![Stretch {
                from: 0.0,
                to: 5000.0,
                offset: 0.0
            }]
        );
        assert_eq!(cut.keep, at(0.0, 1.0), "the left of the line is kept");
        assert_eq!(cut.line, 7);
    }

    #[test]
    fn a_flipped_line_keeps_the_other_side() {
        let cut =
            SectionCut::of(&[at(0.0, 0.0), at(5000.0, 0.0)], true, 10000.0, 7).expect("a cut");
        assert_eq!(cut.keep, at(0.0, -1.0));
    }

    #[test]
    fn a_jog_cuts_one_stretch_per_parallel_piece_and_the_step_cuts_nothing() {
        let jogged = [
            at(0.0, 0.0),
            at(4000.0, 0.0),
            at(4000.0, 800.0),
            at(10000.0, 800.0),
        ];
        let cut = SectionCut::of(&jogged, false, 10000.0, 7).expect("a cut");
        assert_eq!(
            cut.stretches,
            vec![
                Stretch {
                    from: 0.0,
                    to: 4000.0,
                    offset: 0.0
                },
                Stretch {
                    from: 4000.0,
                    to: 10000.0,
                    offset: 800.0
                },
            ]
        );
    }

    #[test]
    fn the_page_puts_the_cut_across_and_the_height_up() {
        let cut =
            SectionCut::of(&[at(1000.0, 0.0), at(6000.0, 0.0)], false, 10000.0, 7).expect("a cut");
        // Across the page is the distance along the cut; up the page is the height, here 500.
        assert_eq!(cut.page_of([3000.0, 0.0, 500.0]), [2000.0, 500.0, 0.0]);
    }

    #[test]
    fn a_piece_at_another_angle_is_refused() {
        let slanted = [at(0.0, 0.0), at(4000.0, 0.0), at(5000.0, 1000.0)];
        assert!(SectionCut::of(&slanted, false, 10000.0, 7).is_none());
    }
}
