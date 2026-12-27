//! Floor areas: a closed centre-line loop of a level's outer walls, offset to its faces, and the
//! areas measured from it (see docs/drafts/floor-area.md). Points are in the model's units.

use curva_kernel::Point;

/// What an area is measured to: the outer face of the walls, their centre line or their inner face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    Outer,
    Centre,
    Inner,
}

/// The loop's signed area (positive when it runs counter-clockwise).
fn signed_area(loop_: &[Point]) -> f64 {
    loop_
        .iter()
        .zip(loop_.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum::<f64>()
        / 2.0
}

/// The loop offset by `distance` to its left (positive: inward for a counter-clockwise loop, outward
/// for a clockwise one), with each corner moved along the bisector of its two edges. Right angles
/// and other corners that are not degenerate give the exact face of a straight wall.
#[must_use]
pub fn offset_loop(loop_: &[Point], distance: f64) -> Vec<Point> {
    let n = loop_.len();
    let ccw = signed_area(loop_) >= 0.0;
    // A positive distance moves each edge toward the loop's interior when the loop is counter-clockwise.
    let sign = if ccw { 1.0 } else { -1.0 };
    (0..n)
        .map(|i| {
            let prev = loop_[(i + n - 1) % n];
            let at = loop_[i];
            let next = loop_[(i + 1) % n];
            let normal = |a: Point, b: Point| {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = (dx * dx + dy * dy).sqrt().max(f64::MIN_POSITIVE);
                // The left normal of an edge, for a counter-clockwise loop pointing inward.
                [-dy / len, dx / len]
            };
            let n1 = normal(prev, at);
            let n2 = normal(at, next);
            let dot = n1[0] * n2[0] + n1[1] * n2[1];
            let scale = distance * sign / (1.0 + dot).max(1e-9);
            [
                at[0] + (n1[0] + n2[0]) * scale,
                at[1] + (n1[1] + n2[1]) * scale,
                at[2],
            ]
        })
        .collect()
}

/// The outline a measure gives for a centre loop of walls `thickness` thick: the outer face is half
/// the thickness outside the centre line, the inner face half inside it.
#[must_use]
pub fn measured_outline(centre: &[Point], thickness: f64, measure: Measure) -> Vec<Point> {
    let half = thickness / 2.0;
    match measure {
        Measure::Centre => centre.to_vec(),
        // A positive offset is inward for a counter-clockwise loop, so the outer face is negative.
        Measure::Inner => offset_loop(centre, half),
        Measure::Outer => offset_loop(centre, -half),
    }
}

/// The area of a closed outline in square metres, given the model's millimetres to one unit.
#[must_use]
pub fn square_metres(outline: &[Point], millimetres_per_unit: f64) -> f64 {
    let area_units = signed_area(outline).abs();
    let metres_per_unit = millimetres_per_unit / 1000.0;
    area_units * metres_per_unit * metres_per_unit
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A counter-clockwise rectangle of centre lines, `w` by `h` model units.
    fn centre(w: f64, h: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [w, 0.0, 0.0], [w, h, 0.0], [0.0, h, 0.0]]
    }

    #[test]
    fn an_eight_by_six_metre_centre_line_loop_with_300_mm_walls_measures_52_43_and_48_square_metres() {
        // In a millimetre model: 8000 by 6000 mm of centre line, 300 mm thick.
        let loop_ = centre(8000.0, 6000.0);
        let outer = measured_outline(&loop_, 300.0, Measure::Outer);
        let inner = measured_outline(&loop_, 300.0, Measure::Inner);
        let mid = measured_outline(&loop_, 300.0, Measure::Centre);
        assert!((square_metres(&outer, 1.0) - 52.29).abs() < 1e-9);
        assert!((square_metres(&mid, 1.0) - 48.00).abs() < 1e-9);
        assert!((square_metres(&inner, 1.0) - 43.89).abs() < 1e-9);
    }

    #[test]
    fn the_same_building_in_a_metre_model_measures_the_same_square_metres() {
        // 8 by 6 m of centre line, 0.3 m thick: the millimetres per unit is 1000.
        let loop_ = centre(8.0, 6.0);
        let outer = measured_outline(&loop_, 0.3, Measure::Outer);
        let inner = measured_outline(&loop_, 0.3, Measure::Inner);
        let mid = measured_outline(&loop_, 0.3, Measure::Centre);
        assert!((square_metres(&outer, 1000.0) - 52.29).abs() < 1e-9);
        assert!((square_metres(&mid, 1000.0) - 48.00).abs() < 1e-9);
        assert!((square_metres(&inner, 1000.0) - 43.89).abs() < 1e-9);
    }

    #[test]
    fn a_clockwise_loop_gives_the_same_faces() {
        let mut loop_ = centre(8000.0, 6000.0);
        loop_.reverse();
        let outer = measured_outline(&loop_, 300.0, Measure::Outer);
        assert!((square_metres(&outer, 1.0) - 52.29).abs() < 1e-9);
    }
}
