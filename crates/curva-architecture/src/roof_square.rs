//! Square openings in a pitched roof: a hole cut at a right angle to the slope it lies in, rather
//! than straight down. The cut is kept as its outline on the slope, and applied after the roof's
//! own solids are built, since OPO cannot hold a subtracted solid.

use crate::roof_cut::slope_under;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::{Body, Combine, Curve, KernelError, Point};

/// The glazing of a skylight, in millimetres: how thick its pane is.
pub const GLAZING: f64 = 40.0;

/// The key a skylight is kept under in a roof's inputs, by its place.
#[must_use]
pub fn skylight_key(n: usize) -> String {
    format!("skylight{n}")
}

/// The skylights a roof holds, in their order: each an outline on its slope.
#[must_use]
pub fn skylights_of(object: &OpoObject) -> Vec<Vec<Point>> {
    (0..)
        .map_while(|n| object.inputs.get(&skylight_key(n)).cloned())
        .collect()
}

/// The key a square opening's outline is kept under in a roof's inputs, by its place.
#[must_use]
pub fn key(n: usize) -> String {
    format!("square_cut{n}")
}

/// The square openings a roof holds, in their order: each an outline on its slope.
#[must_use]
pub fn cuts_of(object: &OpoObject) -> Vec<Vec<Point>> {
    (0..)
        .map_while(|n| object.inputs.get(&key(n)).cloned())
        .collect()
}

/// Cuts each square opening out of `bodies`. Its outline lies on the slope, and the cut runs
/// through the roof at a right angle to that slope, as far as ten times the cut's own size.
///
/// # Errors
/// A kernel error when a cut or a difference cannot be made.
pub fn apply(
    mut bodies: Vec<Body>,
    cuts: &[Vec<Point>],
    skylights: &[Vec<Point>],
    unit: f64,
) -> Result<(Vec<Body>, usize), KernelError> {
    let glazing = GLAZING / unit;
    // Each cut and skylight is laid out on the roof as it now stands, from the solids before any cut, so one
    // does not hide another's place. One whose centre has no roof above it is left out, and counted.
    let mut missing = 0;
    let mut laid_cuts = Vec::new();
    for cut in cuts {
        match laid_out(&bodies, cut) {
            Some(found) => laid_cuts.push(found),
            None => missing += 1,
        }
    }
    let mut laid_skylights = Vec::new();
    for cut in skylights {
        match laid_out(&bodies, cut) {
            Some(found) => laid_skylights.push(found),
            None => missing += 1,
        }
    }
    let mut panes = Vec::new();
    for cut in &laid_skylights {
        let Some(centre) = centroid(cut) else {
            continue;
        };
        let Some((normal, _)) = slope_under(&bodies, centre) else {
            continue;
        };
        let curve = Curve::polyline(cut.clone(), true)?;
        let down = [-normal[0], -normal[1], -normal[2]];
        panes.push(Body::extruded(&[curve], down, glazing, true)?);
    }
    for cut in laid_cuts.iter().chain(&laid_skylights) {
        let Some(centre) = centroid(cut) else {
            continue;
        };
        let Some((normal, _)) = slope_under(&bodies, centre) else {
            continue;
        };
        let size = extent(cut);
        let curve = Curve::polyline(cut.clone(), true)?;
        let down = [-normal[0], -normal[1], -normal[2]];
        let prism = Body::extruded(&[curve], down, 10.0 * size, true)?;
        let mut next = Vec::new();
        for body in bodies {
            if let Some(cut_body) = body.combined(&prism, Combine::Difference)? {
                next.push(cut_body);
            }
        }
        bodies = next;
    }
    bodies.extend(panes);
    Ok((bodies, missing))
}

/// The solids a roof is built from, as its rebuild builds them: the same choice of flat or pitched, and
/// the same holes, so a point lifted onto them is on the roof as it stands.
pub fn roof_bodies(object: &OpoObject, unit: f64) -> Result<Vec<Body>, String> {
    let corners = object
        .inputs
        .get(BOUNDARY)
        .ok_or_else(|| "a roof has no outline".to_owned())?;
    let holes: Vec<Vec<Point>> = (0..)
        .map_while(|n| object.inputs.get(&crate::slabs::hole(n)).cloned())
        .collect();
    let built = object.values.clone();
    let bodies = if crate::flat_roofs::is_flat(&built) {
        crate::flat_roofs::solids(corners, &holes, &built, unit)
    } else {
        crate::roofs::solids(corners, &holes, &built, unit)
    };
    bodies.map_err(|e| e.to_string())
}

/// Whether the points lie in one plane, within `tolerance`: the plane through the first three.
#[must_use]
pub fn coplanar(points: &[Point], tolerance: f64) -> bool {
    let [p0, p1, p2] = match points {
        [a, b, c, ..] => [*a, *b, *c],
        _ => return false,
    };
    let n = cross(sub(p1, p0), sub(p2, p0));
    let length = dot(n, n).sqrt();
    if length < 1e-9 {
        return false;
    }
    points
        .iter()
        .all(|p| (dot(sub(*p, p0), n) / length).abs() <= tolerance)
}

/// Whether a plan edge crosses the square in plan: it passes through one of its sides, or it starts
/// inside the square. A ridge, hip or valley crossing the square is refused.
#[must_use]
pub fn crosses_edges(square: &[Point], edges: &[(Point, Point)]) -> bool {
    edges.iter().any(|&(a, b)| {
        square
            .iter()
            .zip(square.iter().cycle().skip(1))
            .any(|(&p, &q)| proper_cross(a, b, p, q))
            || inside(square, a)
            || inside(square, b)
    })
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn orient(p: Point, q: Point, r: Point) -> f64 {
    (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
}

fn proper_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    orient(a, b, c) * orient(a, b, d) < 0.0 && orient(c, d, a) * orient(c, d, b) < 0.0
}

/// Whether a plan point lies inside the closed polygon, by ray casting in plan.
fn inside(poly: &[Point], p: Point) -> bool {
    let mut inside = false;
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// The square with the side `side` pulled by a plan drag: the pointer's plan move, taken along the normal to the
/// side, moves the side by the same distance in plan, so the square's length on the slope grows by that move
/// over the cosine of the slope. `None` as `pulled` gives it.
#[must_use]
pub fn pull_by(cut: &[Point], side: usize, plan_delta: [f64; 2]) -> Option<Vec<Point>> {
    if cut.len() != 4 || side > 3 {
        return None;
    }
    let mid = |a: usize, b: usize| {
        let (p, q) = (cut[a], cut[b]);
        [
            (p[0] + q[0]) / 2.0,
            (p[1] + q[1]) / 2.0,
            (p[2] + q[2]) / 2.0,
        ]
    };
    let across = sub(
        mid(side, (side + 1) % 4),
        mid((side + 2) % 4, (side + 3) % 4),
    );
    let now = length(across);
    let across_plan = (across[0] * across[0] + across[1] * across[1]).sqrt();
    if now < 1e-9 || across_plan < 1e-9 {
        return None;
    }
    let normal = [across[0] / across_plan, across[1] / across_plan];
    let along = plan_delta[0] * normal[0] + plan_delta[1] * normal[1];
    pulled(cut, side, now + along * now / across_plan)
}

/// The square moved by a plan drag, keeping its height on the roof: each corner moves by the same plan distance.
#[must_use]
pub fn shift(cut: &[Point], plan_delta: [f64; 2]) -> Vec<Point> {
    cut.iter()
        .map(|p| [p[0] + plan_delta[0], p[1] + plan_delta[1], p[2]])
        .collect()
}

/// Why a square cut dragged to `square` cannot stand there, judged in plan: over the roof's edge, over a
/// ridge, or into another opening. `None` when it can stand. The outline and the ridges are plan points.
#[must_use]
pub fn stop_reason(
    square: &[Point],
    eaves: &[Point],
    ridges: &[(Point, Point)],
    others: &[Vec<Point>],
) -> Option<&'static str> {
    let eave_edges = ring_edges(eaves);
    if square.iter().any(|&p| !inside(eaves, p)) || crosses_edges(square, &eave_edges) {
        return Some("the roof's edge");
    }
    if crosses_edges(square, ridges) {
        return Some("a ridge");
    }
    for other in others {
        let overlaps = crosses_edges(square, &ring_edges(other))
            || other.iter().any(|&p| inside(square, p))
            || square.iter().any(|&p| inside(other, p));
        if overlaps {
            return Some("another opening");
        }
    }
    None
}

/// The sides of a closed plan ring, each from a corner to the next.
fn ring_edges(ring: &[Point]) -> Vec<(Point, Point)> {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(&a, &b)| (a, b))
        .collect()
}

/// A skylight's width and length along its slope: the lengths of its first two sides.
#[must_use]
pub fn sides(cut: &[Point]) -> Option<(f64, f64)> {
    let [a, b, c, _] = cut else {
        return None;
    };
    Some((length(sub(*b, *a)), length(sub(*c, *b))))
}

/// The skylight with its width and length along the slope set, about its centre and in its plane.
#[must_use]
pub fn resized(cut: &[Point], width: f64, length_along: f64) -> Option<Vec<Point>> {
    let (w0, l0) = sides(cut)?;
    if w0 < 1e-9 || l0 < 1e-9 {
        return None;
    }
    let centre = centroid(cut)?;
    let u = scale(sub(cut[1], cut[0]), 1.0 / w0);
    let v = scale(sub(cut[2], cut[1]), 1.0 / l0);
    Some(
        cut.iter()
            .map(|p| {
                let d = sub(*p, centre);
                let along_u = dot(d, u) * (width / w0);
                let along_v = dot(d, v) * (length_along / l0);
                [
                    centre[0] + u[0] * along_u + v[0] * along_v,
                    centre[1] + u[1] * along_u + v[1] * along_v,
                    centre[2] + u[2] * along_u + v[2] * along_v,
                ]
            })
            .collect(),
    )
}

/// The square with one side pulled to a new length, its opposite side staying where it is. `side` is the
/// edge from corner `side` to the next (0 to 3); the pulled side moves along the axis across it, so the
/// square's length on that axis becomes `to`. `None` for a side that is not a square's, or a length not
/// above zero. The lengths are in the points' own unit.
#[must_use]
pub fn pulled(cut: &[Point], side: usize, to: f64) -> Option<Vec<Point>> {
    if cut.len() != 4 || side > 3 || to <= 0.0 {
        return None;
    }
    let mid = |a: usize, b: usize| {
        let (p, q) = (cut[a], cut[b]);
        [
            (p[0] + q[0]) / 2.0,
            (p[1] + q[1]) / 2.0,
            (p[2] + q[2]) / 2.0,
        ]
    };
    let (pulled_a, pulled_b) = (side, (side + 1) % 4);
    let (opposite_a, opposite_b) = ((side + 2) % 4, (side + 3) % 4);
    let pulled_mid = mid(pulled_a, pulled_b);
    let opposite_mid = mid(opposite_a, opposite_b);
    let across = sub(pulled_mid, opposite_mid);
    let now = length(across);
    if now < 1e-9 {
        return None;
    }
    let step = scale(across, (to - now) / now);
    let mut out = cut.to_vec();
    out[pulled_a] = [0, 1, 2].map(|k| cut[pulled_a][k] + step[k]);
    out[pulled_b] = [0, 1, 2].map(|k| cut[pulled_b][k] + step[k]);
    Some(out)
}

fn length(a: Point) -> f64 {
    dot(a, a).sqrt()
}

fn scale(a: Point, k: f64) -> Point {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// The middle of an outline's corners.
/// The cut laid out on the roof as it now stands: its centre at the plan place it was drawn, on the top face
/// there, and its two edges kept at the lengths they were drawn with, laid along that face. A roof whose
/// slope changed keeps the cut's size: a 1000 square stays 1000 by 1000 on a steeper roof. `None` when no
/// roof lies over its centre.
fn laid_out(bodies: &[Body], cut: &[Point]) -> Option<Vec<Point>> {
    if cut.len() < 4 {
        return None;
    }
    let (sum_x, sum_y) = cut
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p[0], y + p[1]));
    let count = cut.len() as f64;
    let plan = [sum_x / count, sum_y / count, 0.0];
    let (normal, on) = slope_under(bodies, plan)?;
    let length = |v: Point| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let dot = |u: Point, v: Point| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let length_n = length(normal);
    if length_n <= f64::EPSILON {
        return None;
    }
    let n = normal.map(|k| k / length_n);
    // An edge of the drawn square, moved into the face's plane and kept at its drawn length.
    let on_face = |v: Point| {
        let d = dot(v, n);
        let p: Point = std::array::from_fn(|k| v[k] - d * n[k]);
        let l = length(p);
        (l > 1e-12).then(|| p.map(|k| k * length(v) / l))
    };
    let edge_a = on_face(std::array::from_fn(|k| cut[1][k] - cut[0][k]))?;
    let edge_b = on_face(std::array::from_fn(|k| cut[3][k] - cut[0][k]))?;
    let corner = |sa: f64, sb: f64| -> Point {
        std::array::from_fn(|k| on[k] + sa * edge_a[k] / 2.0 + sb * edge_b[k] / 2.0)
    };
    Some(vec![
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ])
}

fn centroid(points: &[Point]) -> Option<Point> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let sum = points.iter().fold([0.0; 3], |acc, p| {
        [acc[0] + p[0], acc[1] + p[1], acc[2] + p[2]]
    });
    Some([sum[0] / n, sum[1] / n, sum[2] / n])
}

/// The largest side-to-side span of an outline, to size the cut by.
fn extent(points: &[Point]) -> f64 {
    let mut span: f64 = 0.0;
    for a in points {
        for b in points {
            span = span.max(
                ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt(),
            );
        }
    }
    span
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roofs;

    /// A shed roof of 8000 by 6000 mm at 30 degrees, built as the roof command builds it.
    fn shed() -> Vec<Body> {
        shed_at(30.0)
    }

    /// The same shed roof at `degrees`.
    fn shed_at(degrees: f64) -> Vec<Body> {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [8000.0, 0.0, 0.0],
            [8000.0, 6000.0, 0.0],
            [0.0, 6000.0, 0.0],
        ];
        roofs::solids(&outline, &[], &roofs::values("shed", degrees), 1.0)
            .expect("a shed roof builds")
    }

    fn volume(bodies: &[Body]) -> f64 {
        bodies.iter().map(|b| b.volume().expect("a volume")).sum()
    }

    /// A 1000 mm square on the slope over (4000, 3000): its sides are 1000 mm up the slope and 1000
    /// mm across it, so in plan it covers 866 mm along the fall.
    fn square_on_slope(bodies: &[Body]) -> Vec<Point> {
        square_at(bodies, [4000.0, 3000.0], 1000.0)
    }

    /// A square of `side` on the slope over the plan point `plan`, its sides `side` up the slope and across it.
    fn square_at(bodies: &[Body], plan: [f64; 2], side: f64) -> Vec<Point> {
        let (normal, centre) = slope_under(bodies, [plan[0], plan[1], 0.0]).expect("a slope");
        let half = side / 2.0;
        let horizontal = (normal[0] * normal[0] + normal[1] * normal[1]).sqrt();
        let across = [-normal[1] / horizontal, normal[0] / horizontal, 0.0];
        let up = [
            normal[1] * across[2] - normal[2] * across[1],
            normal[2] * across[0] - normal[0] * across[2],
            normal[0] * across[1] - normal[1] * across[0],
        ];
        let at = |a: f64, b: f64| -> Point {
            [
                centre[0] + a * up[0] + b * across[0],
                centre[1] + a * up[1] + b * across[1],
                centre[2] + a * up[2] + b * across[2],
            ]
        };
        vec![
            at(-half, -half),
            at(half, -half),
            at(half, half),
            at(-half, half),
        ]
    }

    #[test]
    fn a_1000_mm_square_on_a_30_degree_slope_takes_out_its_slope_area_times_the_roof_thickness() {
        let bodies = shed();
        let before = volume(&bodies);
        // The roof's own thickness, across the slope: its volume over its slope area.
        let slope_area = 8000.0 * 6000.0 / 30f64.to_radians().cos();
        let thickness = before / slope_area;
        let cut = square_on_slope(&bodies);
        let (cut_bodies, _) = apply(bodies, &[cut], &[], 1.0).expect("the cut is made");
        let after = volume(&cut_bodies);
        let removed = before - after;
        // 1000 mm by 1000 mm across the slope, times the thickness: with a 200 mm roof, 0.2 m³.
        let expected = 1000.0 * 1000.0 * thickness;
        assert!(
            (removed - expected).abs() < 0.02 * expected,
            "removed {removed}, expected {expected}"
        );
    }

    #[test]
    fn no_cut_leaves_the_roof_as_it_is() {
        let bodies = shed();
        let before = volume(&bodies);
        let (after_bodies, missing) = apply(bodies, &[], &[], 1.0).expect("nothing to cut");
        assert_eq!(missing, 0);
        let after = volume(&after_bodies);
        assert!((before - after).abs() < 1e-6);
    }

    /// A 1000 mm square cut on a 30 degree roof, then the roof made 45 degrees: the square is still 1000 by
    /// 1000 on the new face, at the same plan centre (4000, 3000), and the cut takes out 1000 x 1000 times
    /// the roof's thickness measured square to the 45 degree slope. Worked by hand: a 8000 by 6000 mm roof
    /// has a slope area of 8000 x 6000 / cos 45, and its volume over that area is its thickness.
    #[test]
    fn a_square_keeps_its_size_and_plan_centre_when_the_roof_is_pitched_steeper() {
        let cut = square_on_slope(&shed());
        let steeper = shed_at(45.0);
        let laid = laid_out(&steeper, &cut).expect("a roof lies over the square's centre");
        let length = |a: Point, b: Point| {
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
        };
        assert!((length(laid[0], laid[1]) - 1000.0).abs() < 1e-3, "one side");
        assert!(
            (length(laid[0], laid[3]) - 1000.0).abs() < 1e-3,
            "the other side"
        );
        let plan_x = laid.iter().map(|p| p[0]).sum::<f64>() / 4.0;
        let plan_y = laid.iter().map(|p| p[1]).sum::<f64>() / 4.0;
        assert!((plan_x - 4000.0).abs() < 1e-3 && (plan_y - 3000.0).abs() < 1e-3);
        let before = volume(&steeper);
        let slope_area = 8000.0 * 6000.0 / 45f64.to_radians().cos();
        let thickness = before / slope_area;
        let (cut_bodies, missing) = apply(steeper, &[cut], &[], 1.0).expect("the cut is made");
        assert_eq!(missing, 0);
        let removed = before - volume(&cut_bodies);
        let expected = 1000.0 * 1000.0 * thickness;
        assert!(
            (removed - expected).abs() < 0.02 * expected,
            "removed {removed}, expected {expected}"
        );
    }

    /// The same cut in a metre model: a 1.0 m square on a 30 degree shed of 8 by 6 m, then the roof made 45
    /// degrees. It is still 1.0 by 1.0 m, and the cut takes out 1.0 m² times the roof's thickness, square to
    /// the 45 degree slope. Worked by hand: the slope area is 8 x 6 / cos 45.
    #[test]
    fn a_square_in_a_metre_model_keeps_its_size_when_pitched_steeper() {
        let metres = |degrees: f64| {
            let outline = vec![
                [0.0, 0.0, 0.0],
                [8.0, 0.0, 0.0],
                [8.0, 6.0, 0.0],
                [0.0, 6.0, 0.0],
            ];
            roofs::solids(&outline, &[], &roofs::values("shed", degrees), 1000.0)
                .expect("a shed roof builds")
        };
        let cut = square_at(&metres(30.0), [4.0, 3.0], 1.0);
        let steeper = metres(45.0);
        let laid = laid_out(&steeper, &cut).expect("a roof lies over the square's centre");
        let length = |a: Point, b: Point| {
            ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt()
        };
        assert!((length(laid[0], laid[1]) - 1.0).abs() < 1e-6, "one side");
        assert!(
            (length(laid[0], laid[3]) - 1.0).abs() < 1e-6,
            "the other side"
        );
        let before = volume(&steeper);
        let thickness = before / (8.0 * 6.0 / 45f64.to_radians().cos());
        let (after_bodies, missing) = apply(steeper, &[cut], &[], 1.0).expect("the cut is made");
        assert_eq!(missing, 0);
        let removed = before - volume(&after_bodies);
        let expected = thickness;
        assert!(
            (removed - expected).abs() < 0.02 * expected,
            "removed {removed}, expected {expected}"
        );
    }

    /// A roof mirrored across x takes its square cut with it, corner for corner: each corner's x is the
    /// negative of the drawn one, and y and z are unchanged.
    #[test]
    fn a_mirrored_roof_takes_its_square_cut_with_it() {
        let cut = square_on_slope(&shed());
        let mut roof = OpoObject::new("roof").with_input(
            BOUNDARY,
            vec![
                [0.0, 0.0, 0.0],
                [8000.0, 0.0, 0.0],
                [8000.0, 6000.0, 0.0],
                [0.0, 6000.0, 0.0],
            ],
        );
        roof.inputs.insert(key(0), cut.clone());
        let mirror = [
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let moved = roof.placed(&mirror);
        let mirrored = &moved.inputs[&key(0)];
        assert_eq!(mirrored.len(), 4);
        for (a, b) in cut.iter().zip(mirrored) {
            assert!((b[0] + a[0]).abs() < 1e-6, "x mirrored");
            assert!((b[1] - a[1]).abs() < 1e-6 && (b[2] - a[2]).abs() < 1e-6);
        }
    }

    /// A 1000 mm square on a 30 degree slope is 866 mm along the fall in plan (1000 times the cosine of 30
    /// degrees) and 1000 mm across it. Its plan footprint is laid out at those two sizes.
    #[test]
    fn a_square_on_a_30_degree_slope_is_866_by_1000_in_plan() {
        let bodies = shed();
        let laid = laid_cuts(&bodies, &[square_on_slope(&bodies)]);
        assert_eq!(laid.len(), 1);
        let extent = |axis: usize| {
            let low = laid[0].iter().map(|p| p[axis]).fold(f64::MAX, f64::min);
            let high = laid[0].iter().map(|p| p[axis]).fold(f64::MIN, f64::max);
            high - low
        };
        let mut plan = [extent(0), extent(1)];
        plan.sort_by(f64::total_cmp);
        assert!((plan[0] - 866.0).abs() < 1.0, "along the fall {}", plan[0]);
        assert!((plan[1] - 1000.0).abs() < 1.0, "across {}", plan[1]);
    }
    #[test]
    fn four_corners_in_one_plane_within_a_millimetre_are_coplanar() {
        let square = [
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [0.0, 1000.0, 0.0],
        ];
        assert!(coplanar(&square, 1.0));
        let bent = [
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [0.0, 1000.0, 2.0],
        ];
        assert!(!coplanar(&bent, 1.0));
    }

    #[test]
    fn a_plan_edge_through_the_square_or_inside_it_crosses_and_one_beside_it_does_not() {
        let square = [
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [0.0, 1000.0, 0.0],
        ];
        let through = [([500.0, -500.0, 0.0], [500.0, 1500.0, 0.0])];
        let inside_it = [([100.0, 100.0, 0.0], [900.0, 900.0, 0.0])];
        let beside = [([2000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0])];
        assert!(crosses_edges(&square, &through));
        assert!(crosses_edges(&square, &inside_it));
        assert!(!crosses_edges(&square, &beside));
    }

    #[test]
    fn a_skylight_takes_out_its_cut_less_the_glazing_that_fills_it() {
        let bodies = shed();
        let before = volume(&bodies);
        let slope_area = 8000.0 * 6000.0 / 30f64.to_radians().cos();
        let thickness = before / slope_area;
        let cut = square_on_slope(&bodies);
        let after = volume(
            &apply(bodies, &[], &[cut], 1.0)
                .expect("the skylight is made")
                .0,
        );
        // A 1000 mm square of roof gone, with 40 mm of glazing back in it: area times (thickness - 40).
        let expected = 1000.0 * 1000.0 * (thickness - GLAZING);
        let removed = before - after;
        assert!(
            (removed - expected).abs() < 0.02 * expected,
            "removed {removed}, expected {expected}"
        );
    }

    #[test]
    fn a_skylight_resized_keeps_its_centre_and_plane_and_reads_back_its_sides() {
        let bodies = shed();
        let cut = square_on_slope(&bodies);
        assert_eq!(
            sides(&cut).map(|(w, l)| (w.round(), l.round())),
            Some((1000.0, 1000.0))
        );
        let resized_cut = resized(&cut, 2000.0, 1000.0).expect("a skylight to resize");
        assert_eq!(
            sides(&resized_cut).map(|(w, l)| (w.round(), l.round())),
            Some((2000.0, 1000.0))
        );
        let before = centroid(&cut).expect("a centre");
        let after = centroid(&resized_cut).expect("a centre");
        assert!(
            (before[0] - after[0]).abs() < 1e-6
                && (before[1] - after[1]).abs() < 1e-6
                && (before[2] - after[2]).abs() < 1e-6
        );
        assert!(coplanar(&resized_cut, 1.0));
    }

    /// Pulling one side of a 1000 mm square on a 30 degree roof to 1500 mm makes it 1500 by 1000 on the
    /// same face, with the side opposite it where it was: its two corners on that side keep their places.
    #[test]
    fn a_pulled_side_grows_the_square_and_the_opposite_side_stays() {
        let bodies = shed();
        let cut = square_on_slope(&bodies);
        let pulled_cut = pulled(&cut, 1, 1500.0).expect("a side pulled");
        let (width, length) = sides(&pulled_cut).expect("four corners");
        assert!((width - 1500.0).abs() < 1e-6, "pulled width {width}");
        assert!((length - 1000.0).abs() < 1e-6, "length kept {length}");
        for k in [0, 3] {
            for axis in 0..3 {
                assert!(
                    (pulled_cut[k][axis] - cut[k][axis]).abs() < 1e-9,
                    "corner {k} kept"
                );
            }
        }
    }

    /// The same pull in a metre model, with the typed length in metres: 1.0 m pulled to 1.5 m.
    #[test]
    fn a_pulled_side_in_a_metre_model_takes_its_length_in_metres() {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [8.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        let bodies = roofs::solids(&outline, &[], &roofs::values("shed", 30.0), 1000.0)
            .expect("a shed roof builds");
        let cut = square_at(&bodies, [4.0, 3.0], 1.0);
        let pulled_cut = pulled(&cut, 1, 1.5).expect("a side pulled");
        let (width, length) = sides(&pulled_cut).expect("four corners");
        assert!((width - 1.5).abs() < 1e-6, "pulled width {width}");
        assert!((length - 1.0).abs() < 1e-6, "length kept {length}");
    }

    /// The 8000 by 6000 mm shed's plan outline, and a ridge across its middle at x = 4000.
    fn shed_plan() -> (Vec<Point>, Vec<(Point, Point)>) {
        let eaves = vec![
            [0.0, 0.0, 0.0],
            [8000.0, 0.0, 0.0],
            [8000.0, 6000.0, 0.0],
            [0.0, 6000.0, 0.0],
        ];
        (eaves, vec![([4000.0, 0.0, 0.0], [4000.0, 6000.0, 0.0])])
    }

    /// A 1000 mm square on the 30 degree shed, centred at (x, y): where it can stand is judged in plan.
    fn plan_square(x: f64, y: f64) -> Vec<Point> {
        square_at(&shed(), [x, y], 1000.0)
    }

    /// A square well inside the roof, clear of the ridge and of any other opening, stands.
    #[test]
    fn a_square_in_the_clear_on_a_30_degree_shed_can_stand() {
        let (eaves, ridges) = shed_plan();
        assert_eq!(
            stop_reason(&plan_square(2000.0, 3000.0), &eaves, &ridges, &[]),
            None
        );
    }

    /// Centred 300 mm in from the eave, a 1000 square runs 200 mm past it: it stops at the roof's edge.
    #[test]
    fn a_square_running_past_the_eave_stops_at_the_roof_edge() {
        let (eaves, ridges) = shed_plan();
        assert_eq!(
            stop_reason(&plan_square(300.0, 3000.0), &eaves, &ridges, &[]),
            Some("the roof's edge")
        );
    }

    /// Centred on the ridge at x = 4000, the square's sides cross it: it stops at the ridge.
    #[test]
    fn a_square_over_the_ridge_stops_at_the_ridge() {
        let (eaves, ridges) = shed_plan();
        assert_eq!(
            stop_reason(&plan_square(4000.0, 3000.0), &eaves, &ridges, &[]),
            Some("a ridge")
        );
    }

    /// A 1000 square at (2000, 3000) overlaps another opening's corner at (2500, 3500): it stops there.
    #[test]
    fn a_square_into_another_opening_stops_at_it() {
        let (eaves, ridges) = shed_plan();
        let other = plan_square(2500.0, 3500.0);
        assert_eq!(
            stop_reason(
                &plan_square(2000.0, 3000.0),
                &eaves,
                &ridges,
                std::slice::from_ref(&other)
            ),
            Some("another opening")
        );
    }

    /// A small square wholly inside a bigger opening overlaps it too, though no sides cross.
    #[test]
    fn a_square_inside_another_opening_stops_at_it() {
        let (eaves, ridges) = shed_plan();
        let big = square_at(&shed(), [2000.0, 3000.0], 2000.0);
        assert_eq!(
            stop_reason(
                &plan_square(2200.0, 3000.0),
                &eaves,
                &ridges,
                std::slice::from_ref(&big)
            ),
            Some("another opening")
        );
    }

    /// The same checks in a metre model: an 8 by 6 m shed, a 1.0 m square centred 4.0 m across it on the
    /// ridge at x = 4.0 m stops at the ridge, and one at 2.0 m stands.
    #[test]
    fn stop_checks_in_a_metre_model_judge_the_same_places() {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [8.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        let bodies = roofs::solids(&outline, &[], &roofs::values("shed", 30.0), 1000.0)
            .expect("a shed roof builds");
        let ridges = vec![([4.0, 0.0, 0.0], [4.0, 6.0, 0.0])];
        let on_ridge = square_at(&bodies, [4.0, 3.0], 1.0);
        let clear = square_at(&bodies, [2.0, 3.0], 1.0);
        assert_eq!(
            stop_reason(&on_ridge, &outline, &ridges, &[]),
            Some("a ridge")
        );
        assert_eq!(stop_reason(&clear, &outline, &ridges, &[]), None);
    }

    /// Dragging a side of a 1000 mm square on the 30 degree shed by 500 mm in plan, along its normal, makes it
    /// 1500 mm across: the same as pulling it to 1500. The plan move of the side is the 500 the pointer moved.
    #[test]
    fn a_plan_drag_of_a_side_by_500_on_a_30_degree_roof_makes_the_square_1500_across() {
        let bodies = shed();
        let cut = square_on_slope(&bodies);
        let across = [
            cut[2][0] + cut[1][0] - cut[0][0] - cut[3][0],
            cut[2][1] + cut[1][1] - cut[0][1] - cut[3][1],
        ];
        let across_plan = (across[0] * across[0] + across[1] * across[1]).sqrt();
        let normal = [across[0] / across_plan, across[1] / across_plan];
        let dragged =
            pull_by(&cut, 1, [500.0 * normal[0], 500.0 * normal[1]]).expect("a side pulled");
        let by_length = pulled(&cut, 1, 1500.0).expect("a side pulled");
        let (width, length) = sides(&dragged).expect("four corners");
        assert!((width - 1500.0).abs() < 1e-3, "width {width}");
        assert!((length - 1000.0).abs() < 1e-3, "length kept {length}");
        for k in 0..4 {
            for axis in 0..3 {
                assert!(
                    (dragged[k][axis] - by_length[k][axis]).abs() < 1e-3,
                    "corner {k} axis {axis}"
                );
            }
        }
    }

    /// The middle grip: a plan drag of (1000, 0) moves each corner 1000 mm in x and leaves each height where it
    /// was, so the square still lies on the roof's face.
    #[test]
    fn the_middle_grip_moves_the_square_in_plan_and_keeps_its_height() {
        let cut = square_on_slope(&shed());
        let moved = shift(&cut, [1000.0, 0.0]);
        for (a, b) in cut.iter().zip(&moved) {
            assert!((b[0] - a[0] - 1000.0).abs() < 1e-9);
            assert!((b[1] - a[1]).abs() < 1e-9 && (b[2] - a[2]).abs() < 1e-9);
        }
    }

    /// The same drag in a metre model: 0.5 m in plan pulls a 1.0 m side to 1.5 m, and the middle grip moves by 1.0 m.
    #[test]
    fn a_plan_drag_in_a_metre_model_takes_its_length_in_metres() {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0],
            [8.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        let bodies = roofs::solids(&outline, &[], &roofs::values("shed", 30.0), 1000.0)
            .expect("a shed roof builds");
        let cut = square_at(&bodies, [4.0, 3.0], 1.0);
        let across = [
            cut[2][0] + cut[1][0] - cut[0][0] - cut[3][0],
            cut[2][1] + cut[1][1] - cut[0][1] - cut[3][1],
        ];
        let across_plan = (across[0] * across[0] + across[1] * across[1]).sqrt();
        let normal = [across[0] / across_plan, across[1] / across_plan];
        let dragged = pull_by(&cut, 1, [0.5 * normal[0], 0.5 * normal[1]]).expect("a side pulled");
        let (width, _) = sides(&dragged).expect("four corners");
        assert!((width - 1.5).abs() < 1e-6, "width {width}");
        assert!((shift(&cut, [1.0, 0.0])[0][0] - cut[0][0] - 1.0).abs() < 1e-9);
    }
}
