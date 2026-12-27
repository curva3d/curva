//! Splits closed flat curves into the regions they bound, and joins the outlines of the regions that
//! are picked. Shared by `CurveBoolean` and by the slab commands that add or subtract an area.

use curva_kernel::{Curve, Point, crossings, dot, join_all, sub};

/// Why no region outline could be made.
#[derive(Debug)]
pub enum RegionError {
    /// No pick lies inside any of the curves.
    Outside,
    /// The boundary pieces could not be joined back into outlines.
    Join,
}

/// A point in the plane's own coordinates.
fn flat(p: Point, origin: Point, x: Point, y: Point) -> [f64; 2] {
    let d = sub(p, origin);
    [dot(d, x), dot(d, y)]
}

/// Even-odd test of a plane point against a ring.
pub fn inside_ring(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut crossed = false;
    for (index, a) in ring.iter().enumerate() {
        let b = ring[(index + 1) % ring.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                crossed = !crossed;
            }
        }
    }
    crossed
}

/// The outlines of the regions of closed flat `curves` that hold the `picks`, on the plane of
/// directions `[x, y]`: all picked regions together when `combine`, else one list per pick.
/// Each list is closed curves, an outer outline and its holes.
///
/// # Errors
///
/// `Outside` when no pick is inside any curve; `Join` when the outlines cannot be joined.
pub fn regions(
    curves: &[Curve],
    picks: &[Point],
    [x, y]: [Point; 2],
    combine: bool,
) -> Result<Vec<Vec<Curve>>, RegionError> {
    let Some(&origin) = picks.first() else {
        return Ok(Vec::new());
    };
    let rings: Vec<Vec<[f64; 2]>> = curves
        .iter()
        .map(|c| {
            c.sample()
                .map(|points| points.iter().map(|p| flat(*p, origin, x, y)).collect())
                .unwrap_or_default()
        })
        .collect();
    let signature =
        |p: [f64; 2]| -> Vec<bool> { rings.iter().map(|r| inside_ring(p, r)).collect() };
    // The picks inside some curve, each with the membership it has in every curve.
    let inside: Vec<([f64; 2], Vec<bool>)> = picks
        .iter()
        .map(|p| (flat(*p, origin, x, y), signature(flat(*p, origin, x, y))))
        .filter(|(_, s)| s.iter().any(|inside| *inside))
        .collect();
    if inside.is_empty() {
        return Err(RegionError::Outside);
    }
    let wanted: Vec<Vec<bool>> = inside.iter().map(|(_, s)| s.clone()).collect();
    let pieces = cut_where_crossing(curves);
    let size = rings
        .iter()
        .flatten()
        .fold(0.0_f64, |m, p| m.max(p[0].abs()).max(p[1].abs()))
        .max(1.0);
    let nudge = size * 1e-5;
    let groups: Vec<Vec<Vec<bool>>> = if combine {
        vec![wanted.clone()]
    } else {
        wanted.iter().map(|w| vec![w.clone()]).collect()
    };
    let mut found = Vec::new();
    for (index, region) in groups.into_iter().enumerate() {
        let held = |p: [f64; 2]| region.contains(&signature(p));
        let edges: Vec<Curve> = pieces
            .iter()
            .filter(|piece| is_edge(piece, &held, (origin, x, y), nudge))
            .cloned()
            .collect();
        let joined = join_all(&edges).map_err(|_| RegionError::Join)?;
        // Picked apart, two regions can hold the same membership: keep the outlines that hold
        // this pick, and the holes inside them.
        found.push(if combine {
            joined
        } else {
            keep_around(joined, inside[index].0, (origin, x, y))
        });
    }
    Ok(found)
}

/// Every curve cut where the others cross it, as its pieces.
fn cut_where_crossing(curves: &[Curve]) -> Vec<Curve> {
    let mut pieces = Vec::new();
    for (i, curve) in curves.iter().enumerate() {
        let mut cuts = Vec::new();
        for (j, other) in curves.iter().enumerate() {
            if i != j {
                cuts.extend(crossings(curve, other).unwrap_or_default());
            }
        }
        pieces.extend(curve.cut_at(&cuts).unwrap_or_else(|_| vec![curve.clone()]));
    }
    pieces
}

/// Whether a piece separates a held region from the outside: the membership either side of its
/// middle differs.
fn is_edge(
    piece: &Curve,
    held: &dyn Fn([f64; 2]) -> bool,
    (origin, x, y): (Point, Point, Point),
    nudge: f64,
) -> bool {
    let Ok(points) = piece.sample() else {
        return false;
    };
    // The middle of the piece's middle segment, so that a piece of two points is tested at its
    // own middle, not at an end where both sides meet.
    let k = (points.len() - 1) / 2;
    let (a, b) = (points[k], points[k + 1]);
    let m = [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        (a[2] + b[2]) / 2.0,
    ];
    let along = flat(sub(b, a), [0.0; 3], x, y);
    let n = (along[0].hypot(along[1])).max(1e-12);
    let side = [-along[1] / n * nudge, along[0] / n * nudge];
    let at = flat(m, origin, x, y);
    held([at[0] + side[0], at[1] + side[1]]) != held([at[0] - side[0], at[1] - side[1]])
}

/// The outline of the face that holds the flat point `at`, with the holes in it: of the outlines
/// that hold `at`, the smallest, and the outlines whose smallest enclosing outline is that one.
fn keep_around(
    joined: Vec<Curve>,
    at: [f64; 2],
    (origin, x, y): (Point, Point, Point),
) -> Vec<Curve> {
    let rings: Vec<Vec<[f64; 2]>> = joined
        .iter()
        .map(|c| {
            c.sample()
                .unwrap_or_default()
                .iter()
                .map(|p| flat(*p, origin, x, y))
                .collect()
        })
        .collect();
    let area = |ring: &[[f64; 2]]| {
        let (lo, hi) = ring
            .iter()
            .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| {
                (
                    [lo[0].min(p[0]), lo[1].min(p[1])],
                    [hi[0].max(p[0]), hi[1].max(p[1])],
                )
            });
        (hi[0] - lo[0]) * (hi[1] - lo[1])
    };
    // The smallest outline holding `point`, other than `skip`.
    let smallest_around = |point: [f64; 2], skip: usize| {
        (0..rings.len())
            .filter(|&j| j != skip && !rings[j].is_empty() && inside_ring(point, &rings[j]))
            .min_by(|&a, &b| area(&rings[a]).total_cmp(&area(&rings[b])))
    };
    let Some(outer) = smallest_around(at, usize::MAX) else {
        return Vec::new();
    };
    joined
        .into_iter()
        .enumerate()
        .filter(|&(i, _)| {
            i == outer || (!rings[i].is_empty() && smallest_around(rings[i][0], i) == Some(outer))
        })
        .map(|(_, c)| c)
        .collect()
}

/// Points that lie in every face the curves make, one on each side of every piece of every curve
/// (the pieces cut where the curves cross), a distance `nudge` off the piece. Every face has a piece
/// on its edge, so these reach them all; the caller keeps the ones it wants.
#[must_use]
pub fn face_picks(curves: &[Curve], nudge: f64) -> Vec<Point> {
    let mut picks = Vec::new();
    for (i, curve) in curves.iter().enumerate() {
        let mut cuts = Vec::new();
        for (j, other) in curves.iter().enumerate() {
            if i != j {
                cuts.extend(crossings(curve, other).unwrap_or_default());
            }
        }
        for piece in curve.cut_at(&cuts).unwrap_or_else(|_| vec![curve.clone()]) {
            let Ok(points) = piece.sample() else {
                continue;
            };
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = dx.hypot(dy);
                if length < 1e-12 {
                    continue;
                }
                let (ox, oy) = (-dy / length * nudge, dx / length * nudge);
                let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
                picks.push([m[0] + ox, m[1] + oy, m[2]]);
                picks.push([m[0] - ox, m[1] - oy, m[2]]);
            }
        }
    }
    picks
}

#[cfg(test)]
mod tests {
    use super::{RegionError, regions};
    use curva_kernel::{Curve, Point};

    const X: Point = [1.0, 0.0, 0.0];
    const Y: Point = [0.0, 1.0, 0.0];

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Curve {
        Curve::polyline(
            vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
            true,
        )
        .expect("a square")
    }

    fn pick(x: f64, y: f64) -> Point {
        [x, y, 0.0]
    }

    #[test]
    fn a_curve_apart_from_the_pick_is_not_in_its_region() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        let b = square(20.0, 0.0, 30.0, 10.0);
        let found = regions(&[a, b], &[pick(5.0, 5.0)], [X, Y], true).expect("a region");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].len(), 1);
    }

    #[test]
    fn touching_curves_make_their_own_regions_only() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        let b = square(10.0, 0.0, 20.0, 10.0);
        let found = regions(&[a, b], &[pick(5.0, 5.0)], [X, Y], true).expect("a region");
        assert_eq!(found[0].len(), 1);
    }

    #[test]
    fn crossing_curves_make_their_overlap_as_one_outline() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        let b = square(5.0, 5.0, 15.0, 15.0);
        let found = regions(&[a, b], &[pick(7.0, 7.0)], [X, Y], true).expect("a region");
        assert_eq!(found[0].len(), 1);
    }

    #[test]
    fn a_curve_inside_another_leaves_a_region_with_a_hole() {
        let outer = square(0.0, 0.0, 10.0, 10.0);
        let inner = square(3.0, 3.0, 7.0, 7.0);
        let found = regions(&[outer, inner], &[pick(1.0, 1.0)], [X, Y], true).expect("a region");
        assert_eq!(found[0].len(), 2, "an outer outline and its hole");
    }

    #[test]
    fn a_strip_across_a_square_cuts_it_in_two_when_picked_apart() {
        let outer = square(0.0, 0.0, 10.0, 10.0);
        let strip = square(4.0, -1.0, 6.0, 11.0);
        let found = regions(
            &[outer, strip],
            &[pick(2.0, 5.0), pick(8.0, 5.0)],
            [X, Y],
            false,
        )
        .expect("two regions");
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|one| one.len() == 1));
    }

    #[test]
    fn a_pick_outside_every_curve_is_an_error_and_nothing_is_used_up() {
        let a = square(0.0, 0.0, 10.0, 10.0);
        assert!(matches!(
            regions(&[a], &[pick(50.0, 50.0)], [X, Y], true),
            Err(RegionError::Outside)
        ));
    }
}
