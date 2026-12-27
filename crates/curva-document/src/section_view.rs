//! The cut of a section view: the stretches its pieces cut from a section line, and the side it
//! keeps. A section view is a saved view whose cut is kept with it (see `SavedView::section_cut`).
//! Each section line makes its view when it is added; the view follows the line when the line
//! moves, turns, changes depth or flips, and keeps its last cut when the line is deleted.

use crate::Document;
use crate::views::SavedView;
use curva_kernel::{Curve, Point};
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
}

impl SectionCut {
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
            if let Some(cut) = view.section_cut.as_mut() {
                if lines.contains(&cut.line) {
                    cut.line = 0;
                }
            }
        }
    }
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
    fn a_piece_at_another_angle_is_refused() {
        let slanted = [at(0.0, 0.0), at(4000.0, 0.0), at(5000.0, 1000.0)];
        assert!(SectionCut::of(&slanted, false, 10000.0, 7).is_none());
    }
}
