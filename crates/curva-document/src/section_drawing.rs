//! The cut outlines of a straight section view: the outlines where a section view's plane cuts a solid,
//! kept between the view's ends and its depth. The plane is the one through the section line, vertical,
//! and the outlines come from [`cut_outlines`], the same cut the plan page and section drawings use.
//! Only the first stretch is drawn for now; a jogged section is drawn stretch by stretch later.

use crate::clipping::{PlaneCut, SectionFill};
use crate::cutting::cut_outlines;
use crate::section_view::SectionCut;
use curva_kernel::{Body, Curve, Point};

/// The clipping planes that keep a section view's cut: the two ends of its first stretch, and its depth.
#[must_use]
pub fn section_ends(cut: &SectionCut) -> Vec<PlaneCut> {
    let Some(stretch) = cut.stretches.first() else {
        return Vec::new();
    };
    let at = |along: f64, across: f64| -> Point {
        [
            cut.origin[0] + cut.along[0] * along + cut.keep[0] * across,
            cut.origin[1] + cut.along[1] * along + cut.keep[1] * across,
            0.0,
        ]
    };
    let back = [-cut.keep[0], -cut.keep[1], 0.0];
    let reverse = [-cut.along[0], -cut.along[1], 0.0];
    vec![
        PlaneCut {
            frame: 0,
            origin: at(stretch.from, stretch.offset),
            keep: cut.along,
            section: SectionFill::None,
        },
        PlaneCut {
            frame: 0,
            origin: at(stretch.to, stretch.offset),
            keep: reverse,
            section: SectionFill::None,
        },
        PlaneCut {
            frame: 0,
            origin: at(0.0, stretch.offset + cut.depth),
            keep: back,
            section: SectionFill::None,
        },
    ]
}

/// The outlines a straight section view draws for one solid: where the plane through its line cuts it, kept
/// between the view's ends and its depth. Empty when the plane misses the solid.
#[must_use]
pub fn section_outlines(body: &Body, cut: &SectionCut) -> Vec<Curve> {
    if cut.stretches.is_empty() {
        return Vec::new();
    }
    let at = [cut.origin[0], cut.origin[1], 0.0];
    cut_outlines(body, at, cut.keep, &section_ends(cut))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::section_view::cut_of_path;

    /// A wall running along y, 200 thick in x, 1000 long and 3000 high, cut by a line at x = 100 that runs
    /// from y = -100 to y = 1100, looking west to a depth of 500.
    fn wall_cut() -> (Body, SectionCut) {
        let wall = Body::cuboid([0.0, 0.0, 0.0], [200.0, 1000.0, 3000.0]).expect("a wall");
        let path = [[100.0, -100.0, 0.0], [100.0, 1100.0, 0.0]];
        let cut = cut_of_path(&path, false, 500.0).expect("a cut");
        (wall, cut)
    }

    /// The extent of the outlines' points along each axis, as (min, max) pairs.
    fn extent(curves: &[Curve]) -> [(f64, f64); 3] {
        let mut out = [(f64::INFINITY, f64::NEG_INFINITY); 3];
        for curve in curves {
            for p in curve.sample().expect("points") {
                for (axis, slot) in out.iter_mut().enumerate() {
                    slot.0 = slot.0.min(p[axis]);
                    slot.1 = slot.1.max(p[axis]);
                }
            }
        }
        out
    }

    #[test]
    fn a_wall_cut_at_its_middle_draws_its_length_and_height() {
        let (wall, cut) = wall_cut();
        let outlines = section_outlines(&wall, &cut);
        assert!(!outlines.is_empty(), "the plane cuts the wall");
        let [_, (y_low, y_high), (z_low, z_high)] = extent(&outlines);
        assert!(
            (y_low - 0.0).abs() < 1e-6 && (y_high - 1000.0).abs() < 1e-6,
            "the length"
        );
        assert!(
            (z_low - 0.0).abs() < 1e-6 && (z_high - 3000.0).abs() < 1e-6,
            "the height"
        );
    }

    #[test]
    fn a_wall_the_plane_misses_draws_nothing() {
        let (wall, cut) = wall_cut();
        // A wall 600 west of the line, which the plane through the line does not reach.
        let missed = Body::cuboid([-700.0, 0.0, 0.0], [200.0, 1000.0, 3000.0]).expect("a wall");
        assert!(section_outlines(&missed, &cut).is_empty());
        assert!(!section_outlines(&wall, &cut).is_empty());
    }

    #[test]
    fn four_walls_cut_by_one_line_each_draw_their_own_outline() {
        // A line across four walls, each 200 thick, 1000 deep in y and 3000 high, at y = 500.
        let line = [[-100.0, 500.0, 0.0], [3300.0, 500.0, 0.0]];
        let cut = cut_of_path(&line, false, 2000.0).expect("a cut");
        for x in [0.0, 1000.0, 2000.0, 3000.0] {
            let wall = Body::cuboid([x, 0.0, 0.0], [200.0, 1000.0, 3000.0]).expect("a wall");
            let outlines = section_outlines(&wall, &cut);
            assert!(!outlines.is_empty(), "the line cuts the wall at x = {x}");
            let [(x_low, x_high), _, (z_low, z_high)] = extent(&outlines);
            assert!(
                (x_low - x).abs() < 1e-6 && (x_high - (x + 200.0)).abs() < 1e-6,
                "the thickness"
            );
            assert!(
                z_low.abs() < 1e-6 && (z_high - 3000.0).abs() < 1e-6,
                "the height"
            );
        }
    }
}
