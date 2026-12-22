//! Joins between members (spec `docs/specs/columns-and-beams.md`, step 3): a beam stops at a
//! column's face. The beam's end that lies in the column's footprint is moved out to the face the
//! beam leaves the column through, so the two solids meet and do not overlap.
//!
//! The footprint is the column's section in plan, centred on its axis, between its base and its
//! top. A beam end counts as in the column only when it is inside the footprint in plan and
//! between the base and the top, so a beam above a column's top, or below its base, is not trimmed.

use curva_kernel::Point;

/// The tolerance for a point on a footprint's edge, in the model's unit.
const EPS: f64 = 1e-9;

/// A column's footprint: its axis point in plan, its width (along x) and depth (along y), and
/// the heights of its base and top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    /// The column's axis, in plan.
    pub centre: [f64; 2],
    /// Width along x, in the model's unit.
    pub width: f64,
    /// Depth along y, in the model's unit.
    pub depth: f64,
    /// The height of the column's base, in the model's unit.
    pub base: f64,
    /// The height of the column's top, in the model's unit.
    pub top: f64,
}

impl Footprint {
    /// True when the plan position `p` lies inside the footprint, edges included.
    #[must_use]
    pub fn contains(&self, p: [f64; 2]) -> bool {
        (p[0] - self.centre[0]).abs() <= self.width / 2.0 + EPS
            && (p[1] - self.centre[1]).abs() <= self.depth / 2.0 + EPS
    }

    /// True when the 3D point `p` is in the column: inside its footprint in plan and between its
    /// base and its top, edges included.
    #[must_use]
    pub fn contains_point(&self, p: Point) -> bool {
        self.contains([p[0], p[1]]) && p[2] >= self.base - EPS && p[2] <= self.top + EPS
    }

    /// The distance along the unit plan direction `u` from `p` to where a ray leaves the
    /// footprint, or `None` when `u` is zero or the ray never leaves (it is parallel to the
    /// footprint and stays inside it).
    #[must_use]
    pub fn exit_distance(&self, p: [f64; 2], u: [f64; 2]) -> Option<f64> {
        let mut best: Option<f64> = None;
        let axes = [
            (self.width / 2.0, self.centre[0], u[0], p[0]),
            (self.depth / 2.0, self.centre[1], u[1], p[1]),
        ];
        for (half, origin, dir, from) in axes {
            if dir.abs() < EPS {
                continue;
            }
            // The edge the ray heads for on this axis, measured from `p`.
            let edge = if dir > 0.0 {
                origin + half
            } else {
                origin - half
            };
            let t = (edge - from) / dir;
            best = Some(best.map_or(t, |b: f64| b.min(t)));
        }
        best.filter(|t| *t >= 0.0)
    }
}

/// Moves the end of a beam that lies in `column` out to the face the beam leaves it through.
///
/// `beam` is the beam's path, its two points in the model's unit. `end` picks the end: `0` the
/// first point, `1` the second. Returns the trimmed path, or `None` when that end is not in the
/// column's footprint (nothing to trim), when the beam is vertical (it has no plan direction),
/// or when the beam lies entirely inside the column (nothing is left of it).
#[must_use]
pub fn trim_end_to_face(beam: [Point; 2], end: usize, column: Footprint) -> Option<[Point; 2]> {
    let (p, other) = match end {
        0 => (beam[0], beam[1]),
        1 => (beam[1], beam[0]),
        _ => return None,
    };
    if !column.contains_point(p) {
        return None;
    }
    let plan = [other[0] - p[0], other[1] - p[1]];
    let horizontal = plan[0].hypot(plan[1]);
    if horizontal < EPS {
        return None;
    }
    let u = [plan[0] / horizontal, plan[1] / horizontal];
    let exit = column.exit_distance([p[0], p[1]], u)?;
    if exit >= horizontal {
        return None;
    }
    // Move the end toward the other point by `exit` in plan; in 3D the same fraction of the
    // whole path, so a sloped beam keeps its slope.
    let fraction = exit / horizontal;
    let moved = [
        p[0] + (other[0] - p[0]) * fraction,
        p[1] + (other[1] - p[1]) * fraction,
        p[2] + (other[2] - p[2]) * fraction,
    ];
    Some(match end {
        0 => [moved, beam[1]],
        _ => [beam[0], moved],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 1e-6;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < TOL
    }

    fn column_300() -> Footprint {
        Footprint {
            centre: [0.0, 0.0],
            width: 300.0,
            depth: 300.0,
            base: 0.0,
            top: 3000.0,
        }
    }

    #[test]
    fn a_beam_above_the_column_top_is_not_trimmed() {
        let beam = [[0.0, 0.0, 3500.0], [5000.0, 0.0, 3500.0]];
        assert_eq!(trim_end_to_face(beam, 0, column_300()), None);
    }

    #[test]
    fn a_beam_at_the_column_top_is_trimmed() {
        let beam = [[0.0, 0.0, 3000.0], [5000.0, 0.0, 3000.0]];
        let [start, _] = trim_end_to_face(beam, 0, column_300()).expect("trimmed");
        assert!(near(start[0], 150.0));
    }

    #[test]
    fn a_beam_below_the_column_base_is_not_trimmed() {
        let column = Footprint {
            base: 500.0,
            ..column_300()
        };
        let beam = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        assert_eq!(trim_end_to_face(beam, 0, column), None);
    }

    #[test]
    fn a_beam_along_x_stops_at_the_column_face() {
        let beam = [[0.0, 0.0, 3000.0], [5000.0, 0.0, 3000.0]];
        let [start, end] = trim_end_to_face(beam, 0, column_300()).expect("trimmed");
        assert!(near(start[0], 150.0) && near(start[1], 0.0) && near(start[2], 3000.0));
        assert_eq!(end, beam[1]);
    }

    #[test]
    fn the_second_end_trims_the_same_way() {
        let beam = [[5000.0, 0.0, 3000.0], [0.0, 0.0, 3000.0]];
        let [start, end] = trim_end_to_face(beam, 1, column_300()).expect("trimmed");
        assert_eq!(start, beam[0]);
        assert!(near(end[0], 150.0) && near(end[1], 0.0));
    }

    #[test]
    fn a_diagonal_beam_stops_at_the_corner_face_crossing() {
        let beam = [[0.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]];
        let [start, _] = trim_end_to_face(beam, 0, column_300()).expect("trimmed");
        // The diagonal leaves the 300 square at its corner (150, 150).
        assert!(near(start[0], 150.0) && near(start[1], 150.0));
    }

    #[test]
    fn a_sloped_beam_keeps_its_slope() {
        let beam = [[0.0, 0.0, 3000.0], [5000.0, 0.0, 4000.0]];
        let [start, _] = trim_end_to_face(beam, 0, column_300()).expect("trimmed");
        assert!(near(start[0], 150.0));
        assert!(near(start[2], 3000.0 + 1000.0 * 150.0 / 5000.0));
    }

    #[test]
    fn an_end_outside_the_column_is_left_alone() {
        let beam = [[1000.0, 0.0, 3000.0], [5000.0, 0.0, 3000.0]];
        assert_eq!(trim_end_to_face(beam, 0, column_300()), None);
    }

    #[test]
    fn a_vertical_beam_has_no_plan_direction() {
        let beam = [[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]];
        assert_eq!(trim_end_to_face(beam, 1, column_300()), None);
    }

    #[test]
    fn a_beam_inside_the_column_is_refused() {
        let beam = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]];
        assert_eq!(trim_end_to_face(beam, 0, column_300()), None);
    }

    #[test]
    fn an_end_off_centre_in_the_column_exits_at_the_nearer_face() {
        let column = Footprint {
            centre: [0.0, 0.0],
            width: 300.0,
            depth: 300.0,
            base: 0.0,
            top: 3000.0,
        };
        let beam = [[100.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        let [start, _] = trim_end_to_face(beam, 0, column).expect("trimmed");
        assert!(near(start[0], 150.0));
    }

    #[test]
    fn a_bad_end_index_is_refused() {
        let beam = [[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        assert_eq!(trim_end_to_face(beam, 2, column_300()), None);
    }
}
