//! Joins closed flat outlines that touch or overlap in one plane into one outline. It finds the
//! regions the way `CurveBoolean` does: each curve is cut where the others cross it, and a piece is
//! kept when its two sides differ in whether a region holds them. A shared edge that two regions
//! both bound has a region on each side, so it is dropped and no line is left between them.

use curva_kernel::{Curve, KernelError, Point, crossings, dot, join_all, sub};

/// Why regions could not be found.
#[derive(Debug)]
pub enum RegionError {
    /// No pick lies inside any curve.
    Outside,
    /// The engine could not cut or join the outlines.
    Join(KernelError),
}

/// A point in the plane's own coordinates, `[x, y]`.
#[must_use]
pub fn flat(p: Point, origin: Point, x: Point, y: Point) -> [f64; 2] {
    let d = sub(p, origin);
    [dot(d, x), dot(d, y)]
}

/// Whether `p` is inside the closed ring, by counting crossings to its right.
fn inside(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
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

/// A curve's sample in the plane's coordinates, empty when it cannot be sampled.
fn ring_of(curve: &Curve, origin: Point, x: Point, y: Point) -> Vec<[f64; 2]> {
    curve
        .sample()
        .map(|points| points.iter().map(|p| flat(*p, origin, x, y)).collect())
        .unwrap_or_default()
}

/// Whether `p` lies in the solid whose loops are `group`: inside an odd number of them, so a
/// hole in the group is not inside it.
fn in_group(p: [f64; 2], group: &[Vec<[f64; 2]>]) -> bool {
    group.iter().filter(|ring| inside(p, ring)).count() % 2 == 1
}

/// The outlines of the regions of closed flat `curves` that hold the `picks`, on the plane of
/// directions `[x, y]`: all picked regions together when `combine`, else one list per pick.
/// Each list is closed curves, an outer outline and its holes.
///
/// # Errors
///
/// [`RegionError::Outside`] when no pick is inside any curve, and [`RegionError::Join`] when the
/// outlines cannot be cut or joined.
// CUSTOM KERNEL OPERATION: curve-boolean-regions
pub fn regions(
    curves: &[Curve],
    picks: &[Point],
    [x, y]: [Point; 2],
    combine: bool,
) -> Result<Vec<Vec<Curve>>, RegionError> {
    let Some(&origin) = picks.first() else {
        return Ok(Vec::new());
    };
    // Each curve is its own group: a click is inside a curve or it is not.
    let groups: Vec<Vec<Curve>> = curves.iter().map(|c| vec![c.clone()]).collect();
    let rings: Vec<Vec<Vec<[f64; 2]>>> = groups
        .iter()
        .map(|g| g.iter().map(|c| ring_of(c, origin, x, y)).collect())
        .collect();
    let signature =
        |p: [f64; 2]| -> Vec<bool> { rings.iter().map(|group| in_group(p, group)).collect() };
    let wanted: Vec<Vec<bool>> = picks
        .iter()
        .map(|p| signature(flat(*p, origin, x, y)))
        .filter(|s| s.iter().any(|inside| *inside))
        .collect();
    if wanted.is_empty() {
        return Err(RegionError::Outside);
    }
    let picked: Vec<Vec<Vec<bool>>> = if combine {
        vec![wanted.clone()]
    } else {
        wanted.iter().map(|w| vec![w.clone()]).collect()
    };
    let mut found = Vec::new();
    for region in picked {
        let held = |s: &[bool]| region.iter().any(|w| w.as_slice() == s);
        found.push(join_held(&groups, origin, [x, y], &held).map_err(RegionError::Join)?);
    }
    Ok(found)
}

/// The one outline that the solids, each given by its closed loops in `groups`, make together:
/// where they touch or overlap they join, and a shared edge leaves no line. Solids apart stay
/// apart, one outline each.
///
/// # Errors
///
/// When the outlines cannot be cut or joined; the caller then keeps them separate.
pub fn union_outline(
    groups: &[Vec<Curve>],
    origin: Point,
    [x, y]: [Point; 2],
) -> Result<Vec<Curve>, KernelError> {
    join_held(groups, origin, [x, y], &|s: &[bool]| s.iter().any(|b| *b))
}

/// The edges of the cut pieces whose two sides differ in whether `held` holds them, joined.
fn join_held(
    groups: &[Vec<Curve>],
    origin: Point,
    [x, y]: [Point; 2],
    held: &dyn Fn(&[bool]) -> bool,
) -> Result<Vec<Curve>, KernelError> {
    let rings: Vec<Vec<Vec<[f64; 2]>>> = groups
        .iter()
        .map(|g| g.iter().map(|c| ring_of(c, origin, x, y)).collect())
        .collect();
    let signature =
        |p: [f64; 2]| -> Vec<bool> { rings.iter().map(|group| in_group(p, group)).collect() };
    let size = rings
        .iter()
        .flatten()
        .flatten()
        .fold(0.0_f64, |m, p| m.max(p[0].abs()).max(p[1].abs()))
        .max(1.0);
    let nudge = size * 1e-5;
    let curves: Vec<&Curve> = groups.iter().flatten().collect();
    let mut pieces = Vec::new();
    for (i, curve) in curves.iter().enumerate() {
        let own = curve.sample().unwrap_or_default();
        let mut cuts = Vec::new();
        for (j, other) in curves.iter().enumerate() {
            if i != j {
                cuts.extend(crossings(curve, other).unwrap_or_default());
                // Where the other lies along this one without crossing it, as a shared edge does:
                // its corners on this curve cut it there.
                if let Ok(points) = other.sample() {
                    cuts.extend(points.into_iter().filter(|p| on_polyline(*p, &own, nudge)));
                }
            }
        }
        pieces.extend(
            curve
                .cut_at(&cuts)
                .unwrap_or_else(|_| vec![(*curve).clone()]),
        );
    }
    let edges: Vec<Curve> = pieces
        .iter()
        .filter(|piece| {
            let Ok(points) = piece.sample() else {
                return false;
            };
            let middle = points.len() / 2;
            let (a, b) = (
                points[middle.saturating_sub(1)],
                points[(middle + 1).min(points.len() - 1)],
            );
            let m = points[middle];
            let along = flat(sub(b, a), [0.0; 3], x, y);
            let n = (along[0].hypot(along[1])).max(1e-12);
            let side = [-along[1] / n * nudge, along[0] / n * nudge];
            let at = flat(m, origin, x, y);
            held(&signature([at[0] + side[0], at[1] + side[1]]))
                != held(&signature([at[0] - side[0], at[1] - side[1]]))
        })
        .cloned()
        .collect();
    join_all(&edges)
}

/// Whether `p` lies within `tol` of the closed polyline through `points`.
fn on_polyline(p: Point, points: &[Point], tol: f64) -> bool {
    (0..points.len()).any(|index| {
        let (a, b) = (points[index], points[(index + 1) % points.len()]);
        let ab = sub(b, a);
        let len2 = dot(ab, ab);
        let t = if len2 > 0.0 {
            (dot(sub(p, a), ab) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let closest: Point = std::array::from_fn(|k| a[k] + ab[k] * t);
        let d = sub(p, closest);
        dot(d, d) <= tol * tol
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed square in the plane z = 0, from `(x0, y0)` to `(x1, y1)`.
    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Curve {
        Curve::polyline(
            vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
            true,
        )
        .expect("a square")
    }

    const ORIGIN: Point = [0.0, 0.0, 0.0];
    const X: Point = [1.0, 0.0, 0.0];
    const Y: Point = [0.0, 1.0, 0.0];

    fn union_of(squares: Vec<Curve>) -> Vec<Curve> {
        let groups: Vec<Vec<Curve>> = squares.into_iter().map(|c| vec![c]).collect();
        union_outline(&groups, ORIGIN, [X, Y]).expect("the squares join")
    }

    #[test]
    fn two_overlapping_squares_make_one_outline() {
        let joined = union_of(vec![square(0.0, 0.0, 4.0, 4.0), square(2.0, 2.0, 6.0, 6.0)]);
        assert_eq!(joined.len(), 1, "overlapping squares are one outline");
    }

    // The hard case: two squares that only share an edge. The shared edge has a region on each
    // side, so it is dropped and the outline runs round both squares.
    #[test]
    fn two_squares_sharing_an_edge_make_one_outline() {
        let joined = union_of(vec![square(0.0, 0.0, 4.0, 4.0), square(4.0, 0.0, 8.0, 4.0)]);
        assert_eq!(joined.len(), 1, "touching squares are one outline");
    }

    #[test]
    fn two_squares_apart_stay_two_outlines() {
        let joined = union_of(vec![
            square(0.0, 0.0, 4.0, 4.0),
            square(10.0, 0.0, 14.0, 4.0),
        ]);
        assert_eq!(joined.len(), 2, "squares apart stay apart");
    }

    #[test]
    fn a_hole_in_one_solid_stays_a_hole() {
        let groups = vec![vec![square(0.0, 0.0, 8.0, 8.0), square(2.0, 2.0, 6.0, 6.0)]];
        let joined = union_outline(&groups, ORIGIN, [X, Y]).expect("the solid joins");
        assert_eq!(joined.len(), 2, "the outer outline and its hole");
    }
}
