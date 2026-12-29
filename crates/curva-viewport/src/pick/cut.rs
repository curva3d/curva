//! What a clipping plane takes away from picking and snapping: the kept part of a line, and
//! whether a point or a box is cut away.

use super::*;

impl Outlines {
    /// The parts of a line a cut leaves on the kept side, as the pieces a box and a click count.
    pub(crate) fn kept_pieces(&self, points: &[Point]) -> Vec<(Point, Point)> {
        if points.len() == 1 {
            return if cut_away(&self.cut, points[0]) {
                Vec::new()
            } else {
                vec![(points[0], points[0])]
            };
        }
        points
            .windows(2)
            .filter_map(|pair| kept_part(&self.cut, pair[0], pair[1]))
            .collect()
    }
}

/// Whether a box takes a line given as pieces: every end inside for a window, any piece touching
/// the box for a crossing box.
pub(super) fn box_takes(
    camera: &Camera,
    size: [f64; 2],
    pieces: &[(Point, Point)],
    (low, high): ([f64; 2], [f64; 2]),
    window: bool,
) -> bool {
    if window {
        let ends: Vec<Option<[f64; 2]>> = pieces
            .iter()
            .flat_map(|(a, b)| [*a, *b])
            .map(|p| camera.project(p, size))
            .collect();
        return !ends.is_empty()
            && ends
                .iter()
                .all(|p| p.is_some_and(|p| inside_box(p, low, high)));
    }
    pieces.iter().any(
        |(a, b)| match (camera.project(*a, size), camera.project(*b, size)) {
            (Some(a), Some(b)) => touches_box(a, b, low, high),
            _ => false,
        },
    )
}

/// Whether a point is cut away by one of a pane's clipping planes: `planes` are `[nx, ny, nz, d]`,
/// each cutting away where `n·p + d > 0`, for points measured from the same origin as the planes.
/// A point cut away cannot be picked or snapped to, so the next hit behind it is taken.
#[must_use]
pub fn cut_away(planes: &[[f32; 4]], point: Point) -> bool {
    planes.iter().any(|plane| {
        let [nx, ny, nz, d] = plane.map(f64::from);
        nx * point[0] + ny * point[1] + nz * point[2] + d > 0.0
    })
}

/// The part of the segment from `a` to `b` on the kept side of every plane, as its two ends, or
/// `None` where all of it is cut away. A plane cuts away where `n·p + d > 0`.
#[must_use]
pub fn kept_part(planes: &[[f32; 4]], a: Point, b: Point) -> Option<(Point, Point)> {
    let (mut low, mut high) = (0.0_f64, 1.0_f64);
    for plane in planes {
        let [nx, ny, nz, d] = plane.map(f64::from);
        let value = |p: Point| nx * p[0] + ny * p[1] + nz * p[2] + d;
        let (fa, fb) = (value(a), value(b));
        if fa <= 0.0 && fb <= 0.0 {
            continue;
        }
        if fa > 0.0 && fb > 0.0 {
            return None;
        }
        // Where the segment crosses the plane.
        let t = fa / (fa - fb);
        if fa > 0.0 {
            low = low.max(t);
        } else {
            high = high.min(t);
        }
    }
    if low > high {
        return None;
    }
    let at = |t: f64| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    Some((at(low), at(high)))
}

#[cfg(test)]
mod cut_away_tests {
    use super::cut_away;

    /// A level's plan cuts at z = 1200 and keeps the side below: a point above is cut away, one
    /// below is not, and a point on the plane is kept.
    #[test]
    fn a_hit_above_the_plane_is_passed_over_and_one_below_is_taken() {
        let plane = [[0.0, 0.0, 1.0, -1200.0]];
        assert!(cut_away(&plane, [0.0, 0.0, 3000.0]), "above the cut");
        assert!(!cut_away(&plane, [0.0, 0.0, 0.0]), "below the cut");
        assert!(!cut_away(&plane, [0.0, 0.0, 1200.0]), "on the cut");
    }

    /// With no planes nothing is cut away, so an ordinary view picks as before.
    #[test]
    fn with_no_planes_nothing_is_cut_away() {
        assert!(!cut_away(&[], [0.0, 0.0, 1e9]));
    }

    /// A line from z = 0 to z = 3000 keeps only its part below the cut at 1200: its visible end
    /// is at the cut, and a line wholly above is not picked at all.
    #[test]
    fn a_line_across_the_cut_keeps_its_visible_part() {
        let plane = [[0.0, 0.0, 1.0, -1200.0]];
        let (a, b) = super::kept_part(&plane, [0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]).unwrap();
        assert!(
            a[2].abs() < 1e-9 && (b[2] - 1200.0).abs() < 1e-9,
            "{a:?} {b:?}"
        );
        assert!(super::kept_part(&plane, [0.0, 0.0, 2000.0], [0.0, 0.0, 3000.0]).is_none());
    }
}
