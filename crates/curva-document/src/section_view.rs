//! The cut of a section view: the stretches its pieces cut from a section line, and the side it
//! keeps. A section view is a saved view whose cut is kept with it (see `SavedView::section_cut`).
//! The cut comes from the section line it was made from (its `line`), so the section line is the
//! one kind of section: a view made by NewSection and a line's own view are the same thing.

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
    /// The section line it was cut from, by object id; 0 for a cut kept without a line.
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
    #[must_use]
    pub fn section_line_points(&self, object: u64) -> Option<Vec<Point>> {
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

    /// The cut a section line makes now, from its points, side and depth. None if the line is
    /// not a section line or its cut cannot be worked out.
    #[must_use]
    pub fn section_cut_of_line(&self, object: u64) -> Option<SectionCut> {
        let record = self.section_line_settings(object)?;
        let points = self.section_line_points(object)?;
        SectionCut::of(&points, record.flip, record.depth, object)
    }

    /// Makes a section view from a section line, named `name` (made unique), with the cut the line
    /// makes now. One undo step. None if `object` is not a section line or its cut cannot be made.
    pub fn add_section_view(&mut self, object: u64, name: &str) -> Option<u64> {
        let cut = self.section_cut_of_line(object)?;
        let name = self.unused_view_name(name);
        let mut id = None;
        self.styles_edit(|doc| {
            doc.put_view(SavedView {
                name: name.clone(),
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
                folder: Some(KIND.to_owned()),
                scale: None,
                section_cut: Some(cut),
                depends_on: None,
                shows_above: false,
                level: None,
            });
            id = doc.saved_view(&name).map(|view| view.id);
        });
        id
    }
}
