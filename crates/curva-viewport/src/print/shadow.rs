//! Crisp shadows on a plan, first version (spec `live-plans.md` §11). An object's shadow on the
//! ground is its footprint at its top, projected along the sun onto the ground, joined with its
//! footprint at the ground by their convex hull. That is exact for a convex footprint, such as a
//! box, a wall piece or a slab; a concave footprint gets its hull, which is a little larger than its
//! true shadow. A full projection in the kernel would replace `shadow_on_ground` and keep its shape.

/// The shadow of an object with `footprint` (its outline on the ground, as points in millimetres),
/// standing from height `ground` to `top`, cast by a sun in direction `sun` (from the ground toward
/// the sun, z up). Returns the shadow's outline on the ground, or `None` when the sun is not above
/// the ground or there is no outline to cast.
#[must_use]
pub fn shadow_on_ground(
    footprint: &[[f64; 2]],
    ground: f64,
    top: f64,
    sun: [f64; 3],
) -> Option<Vec<[f64; 2]>> {
    if footprint.len() < 3 || sun[2] <= 0.0 || !sun[2].is_finite() {
        return None;
    }
    // A point at the top casts its shadow along -sun, down to the ground: the offset is the height
    // over the sun's height, times the sun's horizontal direction, reversed.
    let drop = (top - ground).max(0.0) / sun[2];
    let offset = [-sun[0] * drop, -sun[1] * drop];
    let mut points: Vec<[f64; 2]> = footprint.to_vec();
    points.extend(
        footprint
            .iter()
            .map(|p| [p[0] + offset[0], p[1] + offset[1]]),
    );
    let hull = convex_hull(&points);
    (hull.len() >= 3).then_some(hull)
}

/// The convex hull of `points`, counter-clockwise, without repeated corners (Andrew's monotone chain).
#[must_use]
pub fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted: Vec<[f64; 2]> = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(sorted.len() * 2);
    for pass in [
        sorted.iter().collect::<Vec<_>>(),
        sorted.iter().rev().collect(),
    ] {
        let start = hull.len();
        for &point in pass {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        hull.pop();
    }
    hull
}

/// The z of the cross product of `o`→`a` and `o`→`b`: positive when `b` is left of the line.
fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of a polygon by the shoelace formula.
    fn area(polygon: &[[f64; 2]]) -> f64 {
        let n = polygon.len();
        let twice: f64 = (0..n)
            .map(|i| {
                let (a, b) = (polygon[i], polygon[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        twice.abs() / 2.0
    }

    fn square(side: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]]
    }

    #[test]
    fn a_box_casts_the_shadow_its_height_and_the_sun_give() {
        // A 10 mm square three high, the sun at 45 degrees from +x: the shadow runs 3 mm to -x.
        let shadow = shadow_on_ground(&square(10.0), 0.0, 3.0, [1.0, 0.0, 1.0]).expect("a shadow");
        assert!(
            (area(&shadow) - 130.0).abs() < 1e-9,
            "area {}",
            area(&shadow)
        );
    }

    #[test]
    fn no_sun_above_the_ground_casts_no_shadow() {
        assert!(shadow_on_ground(&square(10.0), 0.0, 3.0, [1.0, 0.0, 0.0]).is_none());
        assert!(shadow_on_ground(&square(10.0), 0.0, 3.0, [1.0, 0.0, -1.0]).is_none());
    }

    #[test]
    fn a_flat_object_casts_its_own_outline() {
        let shadow = shadow_on_ground(&square(10.0), 2.0, 2.0, [0.3, 0.2, 1.0]).expect("a shadow");
        assert!((area(&shadow) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn the_hull_of_a_square_and_its_corner_is_the_square() {
        let hull = convex_hull(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5]]);
        assert_eq!(hull.len(), 4);
        assert!((area(&hull) - 1.0).abs() < 1e-9);
    }
}
