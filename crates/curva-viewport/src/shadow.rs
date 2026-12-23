//! Crisp shadows for a plan (spec `live-plans.md` §11): each object's shadow is the shape its points
//! cast along the view's sun onto a floor. This module is the geometry only: a point's shadow on a
//! floor, and an object's shadow as the convex hull of those points. It draws nothing and keeps nothing.
//! Objects that are not convex still need their shadows joined, which is the next step.

use curva_kernel::Point;

/// Where a point casts its shadow on the floor at height `floor`, along `sun`: the direction the light
/// travels. `None` when the point lies below the floor, or the sun does not travel down to it.
#[must_use]
pub fn shadow_point(point: Point, sun: Point, floor: f64) -> Option<[f64; 2]> {
    if sun[2] >= 0.0 {
        return None;
    }
    let along = (floor - point[2]) / sun[2];
    if along < 0.0 {
        return None;
    }
    Some([point[0] + sun[0] * along, point[1] + sun[1] * along])
}

/// The shadow of an object's points on the floor at `floor`: the convex hull of each point's shadow,
/// counter-clockwise, with no point repeated. Empty when no point casts one.
#[must_use]
pub fn object_shadow(points: &[Point], sun: Point, floor: f64) -> Vec<[f64; 2]> {
    let mut cast: Vec<[f64; 2]> = points
        .iter()
        .filter_map(|p| shadow_point(*p, sun, floor))
        .collect();
    convex_hull(&mut cast)
}

/// The convex hull of 2D points, counter-clockwise (monotone chain). Fewer than three distinct
/// points give those points back, sorted.
fn convex_hull(points: &mut Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points.clone();
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for &p in points.iter() {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of a closed polygon, by the shoelace formula.
    fn area(shape: &[[f64; 2]]) -> f64 {
        let n = shape.len();
        (0..n)
            .map(|i| {
                let (a, b) = (shape[i], shape[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0
    }

    /// A box 2 wide, 3 deep, from 5 to 7 high: with the sun straight down, its shadow on the floor at
    /// zero is its footprint, 6 square units.
    #[test]
    fn a_box_under_a_vertical_sun_casts_its_footprint() {
        let corners: Vec<Point> = (0..8)
            .map(|bits: u8| {
                [
                    if bits & 1 == 0 { 0.0 } else { 2.0 },
                    if bits & 2 == 0 { 0.0 } else { 3.0 },
                    if bits & 4 == 0 { 5.0 } else { 7.0 },
                ]
            })
            .collect();
        let shadow = object_shadow(&corners, [0.0, 0.0, -1.0], 0.0);
        assert_eq!(shadow.len(), 4, "{shadow:?}");
        assert!((area(&shadow) - 6.0).abs() < 1e-9);
    }

    /// A point 2 high, with the sun going one across for each one down, casts its shadow 2 across.
    #[test]
    fn a_slanted_sun_moves_the_shadow_along_it() {
        let shadow = shadow_point([1.0, 0.0, 2.0], [1.0, 0.0, -1.0], 0.0);
        assert_eq!(shadow, Some([3.0, 0.0]));
    }

    /// A sun that does not travel down casts nothing, and so does a point under the floor.
    #[test]
    fn no_downward_sun_or_point_under_the_floor_casts_a_shadow() {
        assert_eq!(shadow_point([0.0, 0.0, 2.0], [1.0, 0.0, 0.0], 0.0), None);
        assert_eq!(shadow_point([0.0, 0.0, -2.0], [0.0, 0.0, -1.0], 0.0), None);
    }
}
