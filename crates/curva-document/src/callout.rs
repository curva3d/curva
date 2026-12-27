//! The geometry and numbering of detail callouts (`docs/drafts/detail-callout.md`): the next free detail
//! number, the rounded rectangle a callout is drawn with, and its dashes. Pure functions, so their tests
//! check positions, not pictures.

/// The smallest detail number from 1 that no existing callout uses.
#[must_use]
pub fn next_detail_number(used: &[u64]) -> u64 {
    (1..).find(|n| !used.contains(n)).unwrap_or(1)
}

/// A closed rounded rectangle from `low` to `high` with corners of `radius`, each corner drawn with
/// `steps` segments. Points run counter-clockwise from the lower left; the last point is the first.
#[must_use]
pub fn rounded_rectangle(
    low: [f64; 2],
    high: [f64; 2],
    radius: f64,
    steps: usize,
) -> Vec<[f64; 2]> {
    let r = radius.clamp(
        0.0,
        ((high[0] - low[0]) / 2.0)
            .min((high[1] - low[1]) / 2.0)
            .max(0.0),
    );
    let steps = steps.max(1);
    // Corner centres and the angle each corner's arc starts at.
    let corners = [
        ([low[0] + r, low[1] + r], std::f64::consts::PI),
        ([high[0] - r, low[1] + r], 1.5 * std::f64::consts::PI),
        ([high[0] - r, high[1] - r], 0.0),
        ([low[0] + r, high[1] - r], 0.5 * std::f64::consts::PI),
    ];
    let mut points = Vec::new();
    for (centre, start) in corners {
        for i in 0..=steps {
            let angle = start + std::f64::consts::FRAC_PI_2 * i as f64 / steps as f64;
            points.push([centre[0] + r * angle.cos(), centre[1] + r * angle.sin()]);
        }
    }
    let first = points[0];
    points.push(first);
    points
}

/// Dashes along a polyline: `dash` long, then `gap` of nothing, from its first point. Each dash is a pair of
/// points. The last dash is cut short at the polyline's end.
#[must_use]
pub fn dashes(points: &[[f64; 2]], dash: f64, gap: f64) -> Vec<[[f64; 2]; 2]> {
    let mut out = Vec::new();
    if points.len() < 2 || dash <= 0.0 || gap < 0.0 {
        return out;
    }
    let period = dash + gap;
    let mut along = 0.0_f64;
    let total: f64 = points
        .windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
        .sum();
    while along < total {
        let start = at(points, along);
        let end_along = (along + dash).min(total);
        out.push([start, at(points, end_along)]);
        along += period;
    }
    out
}

/// The point `distance` along the polyline from its first point, clamped to its end.
fn at(points: &[[f64; 2]], distance: f64) -> [f64; 2] {
    let mut left = distance.max(0.0);
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if left <= length && length > 0.0 {
            let t = left / length;
            return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        }
        left -= length;
    }
    *points.last().unwrap_or(&[0.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_number_is_the_smallest_free_one_from_one() {
        assert_eq!(next_detail_number(&[]), 1);
        assert_eq!(next_detail_number(&[1, 2, 4]), 3);
        assert_eq!(next_detail_number(&[2, 3]), 1);
    }

    #[test]
    fn a_rounded_rectangle_spans_its_corners_and_closes() {
        let pts = rounded_rectangle([0.0, 0.0], [100.0, 50.0], 5.0, 4);
        assert_eq!(pts.first(), pts.last());
        let min_x = pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let max_x = pts.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        let max_y = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!(close(min_x, 0.0) && close(max_x, 100.0) && close(max_y, 50.0));
        // The corner is cut: no point sits on the sharp corner (0, 0).
        assert!(!pts.iter().any(|p| close(p[0], 0.0) && close(p[1], 0.0)));
    }

    #[test]
    fn dashes_run_from_the_first_point_with_gaps_between() {
        let line = [[0.0, 0.0], [10.0, 0.0]];
        let d = dashes(&line, 2.0, 1.0);
        assert_eq!(d.len(), 4);
        assert!(close(d[0][0][0], 0.0) && close(d[0][1][0], 2.0));
        assert!(close(d[1][0][0], 3.0) && close(d[1][1][0], 5.0));
        assert!(close(d[3][0][0], 9.0) && close(d[3][1][0], 10.0));
    }

    #[test]
    fn dashes_follow_a_bend_and_stop_at_the_end() {
        let bent = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]];
        let d = dashes(&bent, 3.0, 0.0);
        assert_eq!(d.len(), 3);
        assert!(close(d[1][0][0], 3.0) && close(d[1][0][1], 0.0));
        assert!(close(d[1][1][0], 4.0) && close(d[1][1][1], 2.0));
        assert!(close(d[2][1][1], 4.0));
    }
}

/// A model point seen in a viewport's plane: across along `right` and up along `up`, from the model's origin.
#[must_use]
pub fn to_plane(p: [f64; 3], right: [f64; 3], up: [f64; 3]) -> [f64; 2] {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    [dot(p, right), dot(p, up)]
}

/// The model point at `across` and `up` in a viewport's plane, with no depth along its forward direction.
#[must_use]
pub fn from_plane(plane: [f64; 2], right: [f64; 3], up: [f64; 3]) -> [f64; 3] {
    [
        right[0] * plane[0] + up[0] * plane[1],
        right[1] * plane[0] + up[1] * plane[1],
        right[2] * plane[0] + up[2] * plane[1],
    ]
}

#[cfg(test)]
mod plane_tests {
    use super::{from_plane, to_plane};

    #[test]
    fn a_section_reads_across_and_up_and_comes_back_to_the_model() {
        // A side view looking along X: across is Y, up is Z.
        let (right, up) = ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let plane = to_plane([5.0, 3.0, 7.0], right, up);
        assert_eq!(plane, [3.0, 7.0]);
        assert_eq!(from_plane(plane, right, up), [0.0, 3.0, 7.0]);
    }

    #[test]
    fn a_plan_reads_x_and_y() {
        let (right, up) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(to_plane([2.0, -4.0, 9.0], right, up), [2.0, -4.0]);
    }
}
