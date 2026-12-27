//! Floor areas: a closed centre-line loop of a level's outer walls, offset to its faces, and the
//! areas measured from it (see docs/drafts/floor-area.md). Points are in the model's units.

use crate::outline_join;
use curva_kernel::{Curve, Point};

/// What an area is measured to: the outer face of the walls, their centre line or their inner face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Measure {
    /// Measured to the outside face of the walls.
    Outer,
    /// Measured to the middle of the walls.
    Centre,
    /// Measured to the inside face of the walls.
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
    fn an_eight_by_six_metre_centre_line_loop_with_300_mm_walls_measures_52_43_and_48_square_metres()
     {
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

/// One building's footprint: its outer outline (at the outer faces of its walls) and its area in
/// square metres, with the courtyards inside it taken out.
#[derive(Clone, Debug, PartialEq)]
pub struct Footprint {
    /// The corners of the floor area, in order.
    pub outline: Vec<Point>,
    /// The area in square metres.
    pub area_m2: f64,
}

/// The XY plane the footprints are measured on (a plan).
const PLAN: [Point; 2] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// Even-odd test of a plan point inside a closed curve's sampled outline.
fn inside(points: &[Point], p: Point) -> bool {
    let mut crossed = false;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                crossed = !crossed;
            }
        }
    }
    crossed
}

/// The footprints of a level's walls, from their plan outlines (closed curves, each wall's outline
/// with its corners already joined). The outlines are united exactly into regions (any angle, arcs
/// included). Each building is picked by a point inside one of its walls and gives its region's
/// outer loop as its outline. A courtyard is given by a point inside its opening and a point inside
/// one of its walls (`courtyard_picks`); its opening is the smallest hole that holds the point, and
/// it is taken out of the building whose outline holds it. Rooms (other holes) stay in the gross.
///
/// # Errors
///
/// A message when a pick lies in no outline, or the outlines do not join into loops.
pub fn footprints_from_outlines(
    outlines: &[Curve],
    picks: &[Point],
    courtyard_picks: &[Point],
    courtyards: &[Point],
    millimetres_per_unit: f64,
) -> Result<Vec<Footprint>, String> {
    let all: Vec<Point> = picks.iter().chain(courtyard_picks).copied().collect();
    let lists = match outline_join::regions(outlines, &all, PLAN, false) {
        Ok(lists) => lists,
        Err(outline_join::RegionError::Outside) => {
            return Err("a pick is outside every wall".to_owned());
        }
        Err(outline_join::RegionError::Join) => {
            return Err("the walls' outlines do not join into closed loops".to_owned());
        }
    };
    let err = |e: curva_kernel::KernelError| format!("{e:?}");
    // Each region's outer ring, its area and its holes' rings and areas.
    struct Ring {
        points: Vec<Point>,
        area: f64,
    }
    let mut regions: Vec<(Ring, Vec<Ring>)> = Vec::new();
    for list in &lists {
        let Some((outer, holes)) = list.split_first() else {
            regions.push((
                Ring {
                    points: Vec::new(),
                    area: 0.0,
                },
                Vec::new(),
            ));
            continue;
        };
        let outer_ring = Ring {
            points: outer.sample().map_err(err)?,
            area: outer.area().map_err(err)?.abs(),
        };
        let mut hole_rings = Vec::new();
        for hole in holes {
            hole_rings.push(Ring {
                points: hole.sample().map_err(err)?,
                area: hole.area().map_err(err)?.abs(),
            });
        }
        regions.push((outer_ring, hole_rings));
    }
    // Each courtyard: the smallest hole in any region that holds its point.
    let mut openings: Vec<(usize, f64)> = Vec::new();
    for p in courtyards {
        let mut best: Option<(f64, usize)> = None;
        for (index, (_, holes)) in regions.iter().enumerate() {
            for hole in holes {
                if inside(&hole.points, *p) && best.is_none_or(|(a, _)| hole.area < a) {
                    best = Some((hole.area, index));
                }
            }
        }
        if let Some((area, _)) = best {
            // The building whose outline holds the courtyard point loses its opening.
            let owner = regions
                .iter()
                .position(|(outer, _)| inside(&outer.points, *p));
            if let Some(owner) = owner {
                openings.push((owner, area));
            }
        }
    }
    let scale = (millimetres_per_unit / 1000.0).powi(2);
    let mut out = Vec::new();
    for (index, pick) in picks.iter().enumerate() {
        let _ = pick;
        let (outer, _) = &regions[index];
        let taken: f64 = openings
            .iter()
            .filter(|(owner, _)| *owner == index)
            .map(|(_, area)| area)
            .sum();
        out.push(Footprint {
            outline: outer.points.clone(),
            area_m2: (outer.area - taken) * scale,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod footprint_tests {
    use super::*;

    /// A closed rectangle of plan outline, `x0..x1` by `y0..y1`, turned by `turn` radians about the origin.
    fn rect(x0: f64, y0: f64, x1: f64, y1: f64, turn: f64) -> Curve {
        let (s, c) = turn.sin_cos();
        let pts: Vec<Point> = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
            .iter()
            .map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c, 0.0])
            .collect();
        Curve::polyline(pts, true).expect("a closed rectangle")
    }

    /// The four wall outlines of a house whose centre lines are `w` by `h` at `(x0, y0)`, walls `t` thick.
    fn house_at(x0: f64, y0: f64, w: f64, h: f64, t: f64, turn: f64) -> Vec<Curve> {
        let k = t / 2.0;
        vec![
            rect(x0 - k, y0 - k, x0 + w + k, y0 + k, turn),
            rect(x0 - k, y0 + h - k, x0 + w + k, y0 + h + k, turn),
            rect(x0 - k, y0 - k, x0 + k, y0 + h + k, turn),
            rect(x0 + w - k, y0 - k, x0 + w + k, y0 + h + k, turn),
        ]
    }

    #[test]
    fn a_house_of_eight_by_six_metres_on_centre_lines_is_52_29_square_metres_in_both_units() {
        for (scale, mm_per_unit) in [(1.0, 1.0), (1000.0, 1000.0)] {
            let outlines = house_at(0.0, 0.0, 8000.0 / scale, 6000.0 / scale, 300.0 / scale, 0.0);
            let found = footprints_from_outlines(
                &outlines,
                &[[4000.0 / scale, 0.0, 0.0]],
                &[],
                &[],
                mm_per_unit,
            )
            .expect("a closed house");
            assert_eq!(found.len(), 1);
            assert!(
                (found[0].area_m2 - 52.29).abs() < 1e-6,
                "got {}",
                found[0].area_m2
            );
        }
    }

    #[test]
    fn the_same_house_turned_by_30_degrees_is_still_52_29_square_metres() {
        let turn = std::f64::consts::PI / 6.0;
        let outlines = house_at(0.0, 0.0, 8000.0, 6000.0, 300.0, turn);
        // A point in the bottom wall (4000, 0), turned with the house.
        let pick = [4000.0 * turn.cos(), 4000.0 * turn.sin(), 0.0];
        let found =
            footprints_from_outlines(&outlines, &[pick], &[], &[], 1.0).expect("a turned house");
        assert!(
            (found[0].area_m2 - 52.29).abs() < 1e-6,
            "got {}",
            found[0].area_m2
        );
    }

    #[test]
    fn outer_walls_of_300_and_200_mixed_give_8_3_by_6_2_square_metres() {
        // Left and right walls 300 thick, bottom and top 200 thick: outer faces at x -150 and 8150,
        // y -100 and 6100: 8.3 by 6.2 = 51.46 m².
        let outlines = vec![
            rect(-150.0, -100.0, 8150.0, 100.0, 0.0),
            rect(-150.0, 5900.0, 8150.0, 6100.0, 0.0),
            rect(-150.0, -100.0, 150.0, 6100.0, 0.0),
            rect(7850.0, -100.0, 8150.0, 6100.0, 0.0),
        ];
        let found = footprints_from_outlines(&outlines, &[[4000.0, 0.0, 0.0]], &[], &[], 1.0)
            .expect("mixed walls");
        assert!(
            (found[0].area_m2 - 51.46).abs() < 1e-6,
            "got {}",
            found[0].area_m2
        );
    }

    #[test]
    fn a_courtyard_is_taken_out_and_the_rooms_are_not() {
        let mut outlines = house_at(0.0, 0.0, 8000.0, 6000.0, 300.0, 0.0);
        // A courtyard of centre lines 4000 by 2000 at (2000, 2000): its opening is 3.7 by 1.7 m.
        outlines.extend(house_at(2000.0, 2000.0, 4000.0, 2000.0, 300.0, 0.0));
        let found = footprints_from_outlines(
            &outlines,
            &[[4000.0, 0.0, 0.0]],
            &[[4000.0, 2000.0, 0.0]],
            &[[4000.0, 3000.0, 0.0]],
            1.0,
        )
        .expect("a courtyard");
        // 52.29 less the courtyard's inner faces, 3.7 by 1.7 = 6.29 m²: 46.00 m².
        assert!(
            (found[0].area_m2 - 46.00).abs() < 1e-6,
            "got {}",
            found[0].area_m2
        );
    }

    #[test]
    fn an_arc_wall_gives_its_exact_circle_area() {
        // A round building: its outer face is a circle of radius 2150 mm.
        let outline = Curve::circle([0.0, 0.0, 0.0], 2150.0).expect("a circle");
        let found = footprints_from_outlines(&[outline], &[[0.0, 0.0, 0.0]], &[], &[], 1.0)
            .expect("a round wall");
        let exact = std::f64::consts::PI * 2.15 * 2.15;
        assert!(
            (found[0].area_m2 - exact).abs() < 1e-3,
            "got {} want {exact}",
            found[0].area_m2
        );
    }
}

/// A point standing for a wall outline, found without the user: the average of its corners, or its
/// first corner when that average lies outside the outline (a ring, say).
fn stand_in(outline: &Curve) -> Option<Point> {
    let points = outline.sample().ok()?;
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let mean = [
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
        0.0,
    ];
    if inside(&points, mean) {
        Some(mean)
    } else {
        Some([points[0][0], points[0][1], 0.0])
    }
}

/// Every building of a level without the user picking one: the outer loop of each region of the
/// walls' union that is not inside another, with the courtyards taken out of the building around them.
///
/// # Errors
///
/// As `footprints_from_outlines`.
pub fn all_footprints(
    outlines: &[Curve],
    courtyards: &[Point],
    millimetres_per_unit: f64,
) -> Result<Vec<Footprint>, String> {
    let picks: Vec<Point> = outlines.iter().filter_map(stand_in).collect();
    let found = footprints_from_outlines(outlines, &picks, &[], courtyards, millimetres_per_unit)?;
    // Each region once: the same outline from two walls is one building.
    let mut unique: Vec<Footprint> = Vec::new();
    for f in found {
        if !unique.iter().any(|u| u.outline == f.outline) {
            unique.push(f);
        }
    }
    // A region inside another's outline is a room or a courtyard's walls, not a building.
    let outers: Vec<Vec<Point>> = unique.iter().map(|f| f.outline.clone()).collect();
    Ok(unique
        .into_iter()
        .enumerate()
        .filter(|(i, f)| {
            !outers.iter().enumerate().any(|(j, other)| {
                j != *i && other.len() >= 3 && f.outline.iter().all(|p| inside(other, *p))
            })
        })
        .map(|(_, f)| f)
        .collect())
}

/// The building a user picked: the one whose outer loop holds `at`, rooms included.
///
/// # Errors
///
/// A message when `at` is in no building.
pub fn footprint_at(
    outlines: &[Curve],
    at: Point,
    courtyards: &[Point],
    millimetres_per_unit: f64,
) -> Result<Footprint, String> {
    all_footprints(outlines, courtyards, millimetres_per_unit)?
        .into_iter()
        .find(|f| inside(&f.outline, at))
        .ok_or_else(|| "the point is in no building".to_owned())
}

#[cfg(test)]
mod building_tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Curve {
        Curve::polyline(
            vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
            true,
        )
        .expect("a closed rectangle")
    }

    fn house(x0: f64, y0: f64, w: f64, h: f64, t: f64) -> Vec<Curve> {
        let k = t / 2.0;
        vec![
            rect(x0 - k, y0 - k, x0 + w + k, y0 + k),
            rect(x0 - k, y0 + h - k, x0 + w + k, y0 + h + k),
            rect(x0 - k, y0 - k, x0 + k, y0 + h + k),
            rect(x0 + w - k, y0 - k, x0 + w + k, y0 + h + k),
        ]
    }

    #[test]
    fn two_separate_buildings_give_two_areas_without_a_pick() {
        for (scale, mm_per_unit) in [(1.0, 1.0), (1000.0, 1000.0)] {
            let mut outlines = house(0.0, 0.0, 4000.0 / scale, 3000.0 / scale, 300.0 / scale);
            outlines.extend(house(
                10000.0 / scale,
                0.0,
                4000.0 / scale,
                3000.0 / scale,
                300.0 / scale,
            ));
            let found = all_footprints(&outlines, &[], mm_per_unit).expect("two houses");
            assert_eq!(found.len(), 2, "two buildings");
            // Each house is 4.3 by 3.3 = 14.19 m².
            assert!(
                found.iter().all(|f| (f.area_m2 - 14.19).abs() < 1e-6),
                "got {:?}",
                found.iter().map(|f| f.area_m2).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn a_picked_building_counts_its_rooms_wherever_the_point_is_inside_it() {
        let outlines = house(0.0, 0.0, 8000.0, 6000.0, 300.0);
        // A point in a room, away from every wall.
        let found =
            footprint_at(&outlines, [4000.0, 3000.0, 0.0], &[], 1.0).expect("a point in the house");
        assert!(
            (found.area_m2 - 52.29).abs() < 1e-6,
            "got {}",
            found.area_m2
        );
    }
}

/// Where a ray from `p` along the unit `d` first meets a segment `a`-`b`, beyond the start: the
/// distance along the ray, or `None` when it misses or runs parallel.
fn ray_hit(p: Point, d: [f64; 2], a: Point, b: Point) -> Option<f64> {
    let e = [b[0] - a[0], b[1] - a[1]];
    let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
    let den = cross(d, e);
    if den.abs() < 1e-12 {
        return None;
    }
    let ap = [a[0] - p[0], a[1] - p[1]];
    let t = cross(ap, e) / den;
    let s = cross(ap, d) / den;
    (t > 1e-6 && (-1e-9..=1.0 + 1e-9).contains(&s)).then_some(t)
}

/// The outline a measure gives for a building whose outer loop is `outer`, its walls the plan
/// outlines `outlines`. Outer face: the loop itself. Centre line and inner face: each outer edge is
/// moved inward by half, or all, of its wall's thickness (found by a ray through the walls from the
/// edge), so walls of different thickness come out right. Corners are where the moved edges meet, so
/// the loop must be square to the axes for these two measures for now.
///
/// # Errors
///
/// A message when an outer edge is not square to the axes, or the loop is too short.
pub fn measure_outline(
    outlines: &[Curve],
    outer: &[Point],
    measure: Measure,
) -> Result<Vec<Point>, String> {
    measure_with(outlines, outer, measure, 1.0)
}

/// A courtyard's opening measured to its own walls: at Centre its edges move out by half the walls'
/// thickness, and at Inner by all of it, away from the opening.
///
/// # Errors
///
/// As [`measure_outline`].
pub fn measure_hole(
    outlines: &[Curve],
    hole: &[Point],
    measure: Measure,
) -> Result<Vec<Point>, String> {
    measure_with(outlines, hole, measure, -1.0)
}

/// The loop measured with its inside on the `side` of each edge: 1 for a building (inward), -1 for an
/// opening (outward).
fn measure_with(
    outlines: &[Curve],
    outer: &[Point],
    measure: Measure,
    side: f64,
) -> Result<Vec<Point>, String> {
    if measure == Measure::Outer {
        return Ok(outer.to_vec());
    }
    if outer.len() < 4 {
        return Err("the outline has too few corners to measure".to_owned());
    }
    // Counter-clockwise, so the inside is on the left of each edge.
    let mut pts = outer.to_vec();
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    // The walls' edges, as segments.
    let mut segments: Vec<(Point, Point)> = Vec::new();
    for curve in outlines {
        if let Ok(ring) = curve.sample() {
            for i in 0..ring.len() {
                segments.push((ring[i], ring[(i + 1) % ring.len()]));
            }
        }
    }
    let n = pts.len();
    // Each edge: its midpoint, its direction and its inward unit normal, moved by its offset.
    let mut moved: Vec<(Point, Point, [f64; 2], bool)> = Vec::new();
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-9 {
            continue;
        }
        let d = [dx / len, dy / len];
        let normal = [-d[1] * side, d[0] * side];
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.0];
        // The wall's thickness here: the first wall edge the ray meets from the outer face.
        let thickness = segments
            .iter()
            .filter_map(|(s, e)| ray_hit(mid, normal, *s, *e))
            .fold(f64::INFINITY, f64::min);
        if !thickness.is_finite() {
            return Err("a wall's thickness could not be found from its outer face".to_owned());
        }
        let offset = match measure {
            Measure::Centre => thickness / 2.0,
            _ => thickness,
        };
        let q = [
            mid[0] + normal[0] * offset,
            mid[1] + normal[1] * offset,
            0.0,
        ];
        let horizontal = dy.abs() < 1e-9;
        let vertical = dx.abs() < 1e-9;
        if !horizontal && !vertical {
            return Err(
                "an outer edge is not square to the axes; centre and inner measures are not measured yet"
                    .to_owned(),
            );
        }
        moved.push((q, a, d, horizontal));
    }
    // Each corner: where the moved edge before it meets the one after it.
    let m = moved.len();
    let mut out = Vec::new();
    for i in 0..m {
        let (qa, _, _, ha) = moved[i];
        let (qb, v, _, hb) = moved[(i + 1) % m];
        match (ha, hb) {
            // Square corner: one point, at the moved lines' crossing.
            (true, false) => out.push([qb[0], qa[1], 0.0]),
            (false, true) => out.push([qa[0], qb[1], 0.0]),
            // Two collinear edges with different offsets: a step, one point on each moved line.
            (true, true) => {
                out.push([v[0], qa[1], 0.0]);
                out.push([v[0], qb[1], 0.0]);
            }
            (false, false) => {
                out.push([qa[0], v[1], 0.0]);
                out.push([qb[0], v[1], 0.0]);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod measure_tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64, unit: f64) -> Curve {
        Curve::polyline(
            vec![
                [x0 / unit, y0 / unit, 0.0],
                [x1 / unit, y0 / unit, 0.0],
                [x1 / unit, y1 / unit, 0.0],
                [x0 / unit, y1 / unit, 0.0],
            ],
            true,
        )
        .expect("a closed rectangle")
    }

    /// The walls of a house whose centre lines are 8000 by 6000 mm: left and right `side` thick,
    /// bottom and top `end` thick, mm; outer faces meeting at the corners.
    fn house(side: f64, end: f64, unit: f64) -> Vec<Curve> {
        let (hs, he) = (side / 2.0, end / 2.0);
        vec![
            rect(-hs, -he, 8000.0 + hs, he, unit),
            rect(-hs, 6000.0 - he, 8000.0 + hs, 6000.0 + he, unit),
            rect(-hs, -he, hs, 6000.0 + he, unit),
            rect(8000.0 - hs, -he, 8000.0 + hs, 6000.0 + he, unit),
        ]
    }

    fn measured(outlines: &[Curve], measure: Measure, mm_per_unit: f64) -> f64 {
        let found = all_footprints(outlines, &[], mm_per_unit).expect("the house");
        let outline = measure_outline(outlines, &found[0].outline, measure).expect("a measure");
        square_metres(&outline, mm_per_unit)
    }

    #[test]
    fn centre_and_inner_of_walls_of_300_and_200_mixed_are_48_and_44_66_square_metres() {
        // Left and right 300, bottom and top 200: the centre lines give 8.0 by 6.0 = 48.00 m²; the
        // inner faces at x 150 and 7850, y 100 and 5900 give 7.7 by 5.8 = 44.66 m².
        for (unit, mm_per_unit) in [(1.0, 1.0), (1000.0, 1000.0)] {
            let outlines = house(300.0 / mm_per_unit * unit, 200.0 / mm_per_unit * unit, unit);
            assert!((measured(&outlines, Measure::Centre, mm_per_unit) - 48.00).abs() < 1e-6);
            assert!((measured(&outlines, Measure::Inner, mm_per_unit) - 44.66).abs() < 1e-6);
            assert!((measured(&outlines, Measure::Outer, mm_per_unit) - 51.46).abs() < 1e-6);
        }
    }

    #[test]
    fn centre_and_inner_of_a_uniform_300_house_are_48_and_43_89_square_metres() {
        // Outer faces 8.3 by 6.3 = 52.29 m²; centre 48.00; inner 7.7 by 5.7 = 43.89 m².
        for (unit, mm_per_unit) in [(1.0, 1.0), (1000.0, 1000.0)] {
            let outlines = house(300.0 / mm_per_unit * unit, 300.0 / mm_per_unit * unit, unit);
            assert!((measured(&outlines, Measure::Centre, mm_per_unit) - 48.00).abs() < 1e-6);
            assert!((measured(&outlines, Measure::Inner, mm_per_unit) - 43.89).abs() < 1e-6);
        }
    }
}

/// The free ends of a level's walls: each end not joined to another wall. A free end keeps the
/// outside from closing only when it is on the outline; an inner wall that ends in a room is normal.
#[must_use]
pub fn free_ends(lines: &[crate::rooms::WallLine]) -> Vec<Point> {
    let key = |p: Point| ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64);
    let mut count: std::collections::BTreeMap<(i64, i64), (Point, usize)> = Default::default();
    for l in lines {
        for p in [l.start, l.end] {
            count.entry(key(p)).or_insert((p, 0)).1 += 1;
        }
    }
    count
        .values()
        .filter(|(_, n)| *n == 1)
        .map(|(p, _)| *p)
        .collect()
}

/// The message for free ends: each gap named by its place.
#[must_use]
pub fn gap_message(ends: &[Point]) -> String {
    let places: Vec<String> = ends
        .iter()
        .map(|p| format!("({:.0}, {:.0})", p[0], p[1]))
        .collect();
    format!("the walls do not close: a gap at {}", places.join(", "))
}

/// The plan outline of each wall segment on a level, in world coordinates, from `rooms::level_walls`:
/// the band between the segment's left and right reach. Where two segments meet at a point, their
/// outer faces meet in a mitre, at any angle. A free end is square; a T join lies inside the wall it meets.
/// Never an error: the free ends are named by `free_ends` when nothing encloses.
pub fn wall_outlines(lines: &[crate::rooms::WallLine]) -> Result<Vec<Curve>, String> {
    let unit = |a: Point, b: Point| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = (dx * dx + dy * dy).sqrt().max(f64::MIN_POSITIVE);
        [dx / len, dy / len]
    };
    let dirs: Vec<[f64; 2]> = lines.iter().map(|l| unit(l.start, l.end)).collect();
    // Each end: the left and right offset points, from the segment's own normal.
    let normal = |d: [f64; 2]| [-d[1], d[0]];
    let mut corners: Vec<[Point; 4]> = lines
        .iter()
        .zip(&dirs)
        .map(|(l, d)| {
            let n = normal(*d);
            let at = |p: Point, k: f64| [p[0] + n[0] * k, p[1] + n[1] * k, 0.0];
            // [start left, end left, end right, start right]
            [
                at(l.start, l.left),
                at(l.end, l.left),
                at(l.end, -l.right),
                at(l.start, -l.right),
            ]
        })
        .collect();
    // Joins: each end point shared by exactly two segments gets a mitre on each side.
    let key = |p: Point| ((p[0] * 1e6).round() as i64, (p[1] * 1e6).round() as i64);
    let mut ends: std::collections::BTreeMap<(i64, i64), Vec<(usize, bool)>> = Default::default();
    for (i, l) in lines.iter().enumerate() {
        ends.entry(key(l.start)).or_default().push((i, false));
        ends.entry(key(l.end)).or_default().push((i, true));
    }
    // Where two offset lines cross: from the point `p` on line `a` and `q` on line `b`, along their directions.
    let cross_at = |p: Point, da: [f64; 2], q: Point, db: [f64; 2]| -> Option<Point> {
        let den = da[0] * db[1] - da[1] * db[0];
        if den.abs() < 1e-12 {
            return None;
        }
        let t = ((q[0] - p[0]) * db[1] - (q[1] - p[1]) * db[0]) / den;
        Some([p[0] + da[0] * t, p[1] + da[1] * t, 0.0])
    };
    for group in ends.values() {
        let [(i, ie), (j, je)] = group.as_slice() else {
            continue;
        };
        for (side_index, side) in [(0usize, 1.0), (1, -1.0)] {
            // The left corner at an end sits at index 1 (end) or 0 (start); the right at 2 or 3.
            let pick = |end: bool, left: bool| match (end, left) {
                (false, true) => 0,
                (true, true) => 1,
                (true, false) => 2,
                (false, false) => 3,
            };
            let _ = side;
            let (ci, cj) = (pick(*ie, side_index == 0), pick(*je, side_index == 0));
            let p_i = corners[*i][ci];
            let p_j = corners[*j][cj];
            if let Some(m) = cross_at(p_i, dirs[*i], p_j, dirs[*j]) {
                corners[*i][ci] = m;
                corners[*j][cj] = m;
            }
        }
    }
    let quads: Vec<Vec<Point>> = corners.iter().map(|c| c.to_vec()).collect();
    quads
        .into_iter()
        .map(|quad| Curve::polyline(quad, true).map_err(|e| format!("{e:?}")))
        .collect()
}

#[cfg(test)]
mod wall_outline_tests {
    use super::*;
    use crate::rooms::WallLine;

    #[test]
    fn a_wall_from_5000_3000_to_9000_3000_lies_there_and_not_at_the_origin() {
        let line = WallLine {
            start: [5000.0, 3000.0, 0.0],
            end: [9000.0, 3000.0, 0.0],
            left: 150.0,
            right: 150.0,
        };
        let outlines = wall_outlines(&[line]).expect("a single wall with free ends");
        assert_eq!(outlines.len(), 1);
        let ring = outlines[0].sample().expect("a sampled outline");
        assert!(
            ring.iter()
                .all(|p| p[0] >= 5000.0 - 1e-6 && p[0] <= 9000.0 + 1e-6),
            "x lies along the wall"
        );
        assert!(
            ring.iter()
                .all(|p| p[1] >= 2850.0 - 1e-6 && p[1] <= 3150.0 + 1e-6),
            "y lies across the wall"
        );
    }

    #[test]
    fn a_closed_square_of_four_walls_mitres_its_corners_into_14_19_square_metres() {
        // Centre lines 4000 by 3000, 300 thick: the mitred outer faces make 4.3 by 3.3 = 14.19 m².
        let w = |start: Point, end: Point| WallLine {
            start,
            end,
            left: 150.0,
            right: 150.0,
        };
        let lines = vec![
            w([0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]),
            w([4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]),
            w([4000.0, 3000.0, 0.0], [0.0, 3000.0, 0.0]),
            w([0.0, 3000.0, 0.0], [0.0, 0.0, 0.0]),
        ];
        let outlines = wall_outlines(&lines).expect("a closed square");
        let found = all_footprints(&outlines, &[], 1.0).expect("one building");
        assert_eq!(found.len(), 1);
        assert!(
            (found[0].area_m2 - 14.19).abs() < 1e-6,
            "got {}",
            found[0].area_m2
        );
    }

    #[test]
    fn an_open_l_names_its_free_ends_and_a_free_inner_wall_in_a_house_is_not_a_gap() {
        let a = WallLine {
            start: [0.0, 0.0, 0.0],
            end: [4000.0, 0.0, 0.0],
            left: 150.0,
            right: 150.0,
        };
        let b = WallLine {
            start: [4000.0, 0.0, 0.0],
            end: [4000.0, 3000.0, 0.0],
            left: 150.0,
            right: 150.0,
        };
        let msg = gap_message(&free_ends(&[a, b]));
        assert!(
            msg.contains("(0, 0)") && msg.contains("(4000, 3000)"),
            "got {msg}"
        );
        // A closed house of four walls, with an inner wall that ends free in a room: 52.29 m².
        let w = |start: Point, end: Point| WallLine {
            start,
            end,
            left: 150.0,
            right: 150.0,
        };
        let mut lines = vec![
            w([0.0, 0.0, 0.0], [8000.0, 0.0, 0.0]),
            w([8000.0, 0.0, 0.0], [8000.0, 6000.0, 0.0]),
            w([8000.0, 6000.0, 0.0], [0.0, 6000.0, 0.0]),
            w([0.0, 6000.0, 0.0], [0.0, 0.0, 0.0]),
        ];
        lines.push(w([4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]));
        let outlines = wall_outlines(&lines).expect("the outlines");
        let found = all_footprints(&outlines, &[], 1.0).expect("the house");
        assert_eq!(found.len(), 1);
        assert!(
            (found[0].area_m2 - 52.29).abs() < 1e-6,
            "got {}",
            found[0].area_m2
        );
        assert_eq!(free_ends(&lines).len(), 1, "the inner wall's end is free");
    }
}

/// A point surely inside a closed outline: across the middle of the outline, the middle of its
/// widest chord, tried at three heights. An L or a U can have its centre outside, so this is the
/// place for a label.
#[must_use]
pub fn interior_point(outline: &[Point]) -> Option<Point> {
    let (lo, hi) = outline
        .iter()
        .fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
    let mut best: Option<(f64, Point)> = None;
    for fraction in [0.5, 0.35, 0.65] {
        let y = lo[1] + (hi[1] - lo[1]) * fraction;
        let mut xs: Vec<f64> = Vec::new();
        for (i, a) in outline.iter().enumerate() {
            let b = outline[(i + 1) % outline.len()];
            if (a[1] > y) != (b[1] > y) {
                xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
        xs.sort_by(f64::total_cmp);
        for &[low, high] in xs.as_chunks::<2>().0 {
            let width = high - low;
            if best.is_none_or(|(w, _)| width > w) {
                best = Some((width, [(low + high) / 2.0, y, 0.0]));
            }
        }
    }
    best.map(|(_, p)| p).filter(|p| inside(outline, *p))
}

#[cfg(test)]
mod interior_tests {
    use super::*;

    #[test]
    fn a_label_point_on_an_l_is_inside_it_though_its_centre_is_not() {
        // An L: 8000 by 6000 with the top right 4000 by 3000 cut away, in millimetres and in metres.
        for unit in [1.0, 1000.0] {
            let outline: Vec<Point> = [
                [0.0, 0.0],
                [8000.0, 0.0],
                [8000.0, 3000.0],
                [4000.0, 3000.0],
                [4000.0, 6000.0],
                [0.0, 6000.0],
            ]
            .iter()
            .map(|p| [p[0] / unit, p[1] / unit, 0.0])
            .collect();
            let centre = [4000.0 / unit, 3000.0 / unit, 0.0];
            assert!(
                !inside(&outline, centre),
                "the centre of an L lies in its notch"
            );
            let at = interior_point(&outline).expect("a point inside the L");
            assert!(inside(&outline, at));
        }
    }
}

// Following the walls: a floor area keeps what it was made from, and a change to its walls remakes
// it, so the outline and its label agree with the table.

/// The OPO type of a wall, as the wall command keeps it.
pub const WALL_TYPE: &str = "IfcWall";
/// The user text a floor area keeps: its record of walls and face, its pick, its courtyards, its
/// area and its level. Its label keeps the pick of the building it names.
pub const RECORD_KEY: &str = "follows_walls";
/// The pick key of a floor area: a point inside its building.
pub const PICK_KEY: &str = "floor_area.pick";
/// The courtyard key: the points inside each courtyard's opening.
pub const COURTYARDS_KEY: &str = "floor_area.courtyards";
/// The area key: the area in square metres, to two places.
pub const AREA_KEY: &str = "floor_area.area";
/// The level key: the id of the floor area's level, or nothing.
pub const LEVEL_KEY: &str = "floor_area.level";
/// The label key: the pick of the floor area the label belongs to.
pub const LABEL_KEY: &str = "floor_area.label";

/// One building's floor area, worked out from the walls of a level.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    /// The outline, measured to the face chosen.
    pub outline: Vec<Point>,
    /// The area in square metres, with the courtyards taken out.
    pub area: f64,
    /// Where the area text goes: a point inside the outline.
    pub label_at: Point,
    /// A point inside the building: it names the building when the walls change.
    pub pick: Point,
    /// The points inside each courtyard's opening.
    pub courtyards: Vec<Point>,
    /// The walls and the face the outline is worked out from.
    pub record: crate::follows_walls::FollowsWalls,
    /// The level the walls are on.
    pub level: Option<u64>,
}

impl Draft {
    /// The user text the outline keeps.
    #[must_use]
    pub fn outline_text(&self) -> Vec<(String, String)> {
        vec![
            (
                RECORD_KEY.to_owned(),
                serde_json::to_string(&self.record).unwrap_or_default(),
            ),
            (
                PICK_KEY.to_owned(),
                serde_json::to_string(&self.pick).unwrap_or_default(),
            ),
            (
                COURTYARDS_KEY.to_owned(),
                serde_json::to_string(&self.courtyards).unwrap_or_default(),
            ),
            (AREA_KEY.to_owned(), format!("{:.2}", self.area)),
            (LEVEL_KEY.to_owned(), level_key(self.level)),
        ]
    }

    /// The user text the label keeps: the pick of the building it names.
    #[must_use]
    pub fn label_text(&self) -> Vec<(String, String)> {
        vec![(
            LABEL_KEY.to_owned(),
            serde_json::to_string(&self.pick).unwrap_or_default(),
        )]
    }
}

/// The level key a floor area keeps: its level's id, or nothing when it has none.
#[must_use]
pub fn level_key(level: Option<u64>) -> String {
    level.map(|id| id.to_string()).unwrap_or_default()
}

/// The opening of the courtyard at `at`: the smallest hole, of any region of the walls, that holds the
/// point, as its ring. None when no wall encloses it.
///
/// # Errors
///
/// A message when the walls do not join into loops.
pub fn courtyard_hole(outlines: &[Curve], at: Point) -> Result<Option<Vec<Point>>, String> {
    let picks: Vec<Point> = outlines.iter().filter_map(stand_in).collect();
    let lists = outline_join::regions(outlines, &picks, PLAN, false)
        .map_err(|_| "the walls' outlines do not join into closed loops".to_owned())?;
    let mut best: Option<(f64, Vec<Point>)> = None;
    for list in &lists {
        for hole in list.iter().skip(1) {
            let ring = hole.sample().map_err(|e| format!("{e:?}"))?;
            if !inside(&ring, at) {
                continue;
            }
            let area = hole.area().map_err(|e| format!("{e:?}"))?.abs();
            if best.as_ref().is_none_or(|(smallest, _)| area < *smallest) {
                best = Some((area, ring));
            }
        }
    }
    Ok(best.map(|(_, ring)| ring))
}

/// The outline and area of the building whose outer loop holds `pick`, measured to `measure` with the
/// courtyards taken out. The courtyards are out of the outer face already, and the measured loop loses
/// the same amount.
///
/// # Errors
///
/// A message when no building holds the pick, or the walls do not join.
pub fn outline_of(
    outlines: &[Curve],
    pick: Point,
    courtyards: &[Point],
    measure: Measure,
    mm: f64,
) -> Result<(Vec<Point>, f64), String> {
    let footprint = all_footprints(outlines, courtyards, mm)?
        .into_iter()
        .find(|footprint| inside(&footprint.outline, pick))
        .ok_or_else(|| "no building at the pick".to_owned())?;
    let measured = measure_outline(outlines, &footprint.outline, measure)?;
    // Each courtyard of this building comes out at the same measure as the building: its opening
    // measured to its own walls.
    let mut taken = 0.0;
    for at in courtyards
        .iter()
        .filter(|at| inside(&footprint.outline, **at))
    {
        if let Some(hole) = courtyard_hole(outlines, *at)? {
            let opening = measure_hole(outlines, &hole, measure)?;
            taken += square_metres(&opening, mm);
        }
    }
    let area = square_metres(&measured, mm) - taken;
    Ok((measured, area))
}

/// The floor areas of a level, one per building: each outline measured to `measure` with the
/// courtyards taken out. A pick gives the one building holding it.
///
/// # Errors
///
/// The gap in the walls, by its place, when nothing on the level closes into a building; or why a
/// pick finds no building.
pub fn drafts(
    doc: &crate::Document,
    level: Option<u64>,
    measure: Measure,
    pick: Option<Point>,
    courtyards: &[Point],
) -> Result<Vec<Draft>, String> {
    let mm = doc.state().unit.millimetres();
    let lines = crate::rooms::level_walls(doc, level);
    let outlines = wall_outlines(&lines)?;
    let picks: Vec<Point> = match pick {
        Some(at) => vec![at],
        None => {
            let found = all_footprints(&outlines, courtyards, mm)?;
            if found.is_empty() {
                let ends = free_ends(&lines);
                if !ends.is_empty() {
                    return Err(gap_message(&ends));
                }
            }
            found
                .iter()
                .filter_map(|footprint| interior_point(&footprint.outline))
                .collect()
        }
    };
    let walls: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter(|object| {
            matches!(&object.shape, crate::Shape::Opo(opo)
                if opo.opo_type == WALL_TYPE && opo.level.as_ref().map(|on| on.id) == level)
        })
        .map(|object| object.id)
        .collect();
    let record = crate::follows_walls::FollowsWalls {
        walls,
        measure,
        offset: 0.0,
    };
    let mut made = Vec::new();
    for at in picks {
        let (outline, area) = outline_of(&outlines, at, courtyards, measure, mm)?;
        let label_at = interior_point(&outline).unwrap_or(at);
        made.push(Draft {
            outline,
            area,
            label_at,
            pick: at,
            courtyards: courtyards.to_vec(),
            record: record.clone(),
            level,
        });
    }
    Ok(made)
}

/// The area of the buildings on a level, in square metres, as the areas table gives it: the floor
/// areas on the level when it has any, else the outer face of its walls. None where the walls do not
/// close.
#[must_use]
pub fn level_area(doc: &crate::Document, level: Option<u64>) -> Option<f64> {
    let key = level_key(level);
    let floor: Vec<f64> = doc
        .state()
        .objects
        .iter()
        .filter(|object| object.user_text.get(LEVEL_KEY) == Some(&key))
        .filter_map(|object| object.user_text.get(AREA_KEY)?.parse().ok())
        .collect();
    if !floor.is_empty() {
        return Some(floor.iter().sum());
    }
    let mm = doc.state().unit.millimetres();
    let lines = crate::rooms::level_walls(doc, level);
    let Ok(outlines) = wall_outlines(&lines) else {
        return None;
    };
    match all_footprints(&outlines, &[], mm) {
        Ok(found) if !found.is_empty() => {
            Some(found.iter().map(|footprint| footprint.area_m2).sum())
        }
        _ => free_ends(&lines).is_empty().then_some(0.0),
    }
}

impl crate::Document {
    /// Brings every floor area up to date with its walls: its outline and its label are worked out
    /// again from its record, so a wall that moves moves the area.
    pub(crate) fn refresh_floor_areas(&mut self) {
        let mm = self.state.unit.millimetres();
        let mut updates: Vec<(usize, Vec<Point>, f64, Point, Point)> = Vec::new();
        for (index, object) in self.state.objects.iter().enumerate() {
            let Some(record) = object.user_text.get(RECORD_KEY).and_then(|text| {
                serde_json::from_str::<crate::follows_walls::FollowsWalls>(text).ok()
            }) else {
                continue;
            };
            let Some(pick) = object
                .user_text
                .get(PICK_KEY)
                .and_then(|text| serde_json::from_str::<Point>(text).ok())
            else {
                continue;
            };
            let courtyards: Vec<Point> = object
                .user_text
                .get(COURTYARDS_KEY)
                .and_then(|text| serde_json::from_str(text).ok())
                .unwrap_or_default();
            let lines: Vec<crate::rooms::WallLine> = record
                .walls
                .iter()
                .filter_map(|id| self.state.objects.iter().find(|other| other.id == *id))
                .filter_map(|other| match &other.shape {
                    crate::Shape::Opo(opo) => Some(opo),
                    _ => None,
                })
                .flat_map(|opo| crate::rooms::wall_lines(opo, mm))
                .collect();
            let Ok(outlines) = wall_outlines(&lines) else {
                continue;
            };
            let Ok((outline, area)) = outline_of(&outlines, pick, &courtyards, record.measure, mm)
            else {
                continue;
            };
            let label_at = interior_point(&outline).unwrap_or(pick);
            updates.push((index, outline, area, label_at, pick));
        }
        for (index, outline, area, label_at, pick) in updates {
            let Ok(curve) = curva_kernel::Curve::polyline(outline, true) else {
                continue;
            };
            let unchanged = match &self.state.objects[index].shape {
                crate::Shape::Curve(old) => {
                    matches!((old.sample(), curve.sample()), (Ok(a), Ok(b)) if a == b)
                }
                _ => false,
            };
            if unchanged {
                continue;
            }
            let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
            object.shape = crate::Shape::Curve(curve);
            object
                .user_text
                .insert(AREA_KEY.to_owned(), format!("{area:.2}"));
            let pick_text = serde_json::to_string(&pick).unwrap_or_default();
            let label = self
                .state
                .objects
                .iter()
                .position(|other| other.user_text.get(LABEL_KEY) == Some(&pick_text));
            if let Some(at) = label {
                let object = std::sync::Arc::make_mut(&mut self.state.objects[at]);
                if let crate::Shape::Annotation(crate::annotation::Annotation::Text(text)) =
                    &mut object.shape
                {
                    text.content = format!("{area:.2} m²");
                    text.origin = label_at;
                }
            }
        }
    }
}

#[cfg(test)]
mod follow_tests {
    use super::*;
    use crate::opo::{OpoObject, PATH};

    /// A 300 mm wall on the centre line from `a` to `b`, on the level.
    fn wall(doc: &mut crate::Document, a: [f64; 2], b: [f64; 2], level: u64) -> u64 {
        let mut opo = OpoObject::new(WALL_TYPE);
        opo.values
            .insert("unconnected_height".to_owned(), serde_json::json!(3.0));
        opo.values.insert(
            "layers".to_owned(),
            serde_json::json!([{ "thickness": 0.3 }]),
        );
        opo.inputs
            .insert(PATH.to_owned(), vec![[a[0], a[1], 0.0], [b[0], b[1], 0.0]]);
        let id = doc.add_opo(opo);
        assert!(doc.put_on_level(id, Some(level)));
        id
    }

    /// The four walls of a rectangle from (x0, y0), w by h in millimetres, on the level.
    fn rectangle(
        doc: &mut crate::Document,
        x0: f64,
        y0: f64,
        w: f64,
        h: f64,
        level: u64,
    ) -> Vec<u64> {
        let c = [[x0, y0], [x0 + w, y0], [x0 + w, y0 + h], [x0, y0 + h]];
        (0..4)
            .map(|i| wall(doc, c[i], c[(i + 1) % 4], level))
            .collect()
    }

    /// Adds a floor area the way the command does: its outline and its user text.
    fn add_floor_area(doc: &mut crate::Document, draft: &Draft) -> u64 {
        let curve =
            curva_kernel::Curve::polyline(draft.outline.clone(), true).expect("a closed outline");
        let id = doc.add_shape(crate::Shape::Curve(curve));
        for (key, value) in draft.outline_text() {
            doc.set_user_text(&[id], &key, &value);
        }
        id
    }

    fn area_of(doc: &crate::Document, id: u64) -> f64 {
        doc.state()
            .objects
            .iter()
            .find(|object| object.id == id)
            .and_then(|object| object.user_text.get(AREA_KEY))
            .and_then(|text| text.parse().ok())
            .expect("a floor area")
    }

    #[test]
    fn a_courtyard_is_46_00_in_the_draft_and_in_the_table() {
        let mut doc = crate::Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        rectangle(&mut doc, 0.0, 0.0, 8000.0, 6000.0, ground);
        rectangle(&mut doc, 2000.0, 2000.0, 4000.0, 2000.0, ground);
        let courtyard = drafts(
            &doc,
            Some(ground),
            Measure::Outer,
            None,
            &[[4000.0, 3000.0, 0.0]],
        )
        .expect("the courtyard house");
        assert!(
            (courtyard[0].area - 46.00).abs() < 1e-6,
            "got {}",
            courtyard[0].area
        );
        add_floor_area(&mut doc, &courtyard[0]);
        let table = level_area(&doc, Some(ground)).expect("the walls close");
        assert!((table - 46.00).abs() < 1e-6, "got {table}");
    }

    #[test]
    fn moving_a_wall_moves_the_area_and_undo_brings_it_back() {
        let mut doc = crate::Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let walls = rectangle(&mut doc, 0.0, 0.0, 8000.0, 6000.0, ground);
        let draft =
            drafts(&doc, Some(ground), Measure::Outer, None, &[]).expect("the house")[0].clone();
        let id = add_floor_area(&mut doc, &draft);
        assert!((area_of(&doc, id) - 52.29).abs() < 1e-6);
        // The east wall moves 500 mm out: the outer face is 8800 by 6300, 55.44 m².
        doc.edit_opo(walls[1], |opo| {
            opo.inputs.insert(
                PATH.to_owned(),
                vec![[8500.0, 0.0, 0.0], [8500.0, 6000.0, 0.0]],
            );
        });
        assert!(
            (area_of(&doc, id) - 55.44).abs() < 1e-6,
            "got {}",
            area_of(&doc, id)
        );
        let table = level_area(&doc, Some(ground)).expect("the walls close");
        assert!((table - 55.44).abs() < 1e-6, "got {table}");
        assert!(doc.undo());
        assert!(
            (area_of(&doc, id) - 52.29).abs() < 1e-6,
            "got {}",
            area_of(&doc, id)
        );
    }
}

#[cfg(test)]
mod courtyard_measure_tests {
    use super::*;
    use crate::opo::{OpoObject, PATH};

    fn wall(doc: &mut crate::Document, a: [f64; 2], b: [f64; 2], level: u64) -> u64 {
        let mut opo = OpoObject::new(WALL_TYPE);
        opo.values
            .insert("unconnected_height".to_owned(), serde_json::json!(3.0));
        opo.values.insert(
            "layers".to_owned(),
            serde_json::json!([{ "thickness": 0.3 }]),
        );
        opo.inputs
            .insert(PATH.to_owned(), vec![[a[0], a[1], 0.0], [b[0], b[1], 0.0]]);
        let id = doc.add_opo(opo);
        assert!(doc.put_on_level(id, Some(level)));
        id
    }

    fn rectangle(doc: &mut crate::Document, x0: f64, y0: f64, w: f64, h: f64, level: u64) {
        let c = [[x0, y0], [x0 + w, y0], [x0 + w, y0 + h], [x0, y0 + h]];
        for i in 0..4 {
            wall(doc, c[i], c[(i + 1) % 4], level);
        }
    }

    #[test]
    fn a_courtyard_comes_out_at_the_same_measure_as_its_building() {
        let mut doc = crate::Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        rectangle(&mut doc, 0.0, 0.0, 8000.0, 6000.0, ground);
        // The courtyard: centre lines 4000 by 2000 at (2000, 2000), its opening 3.7 by 1.7 m.
        rectangle(&mut doc, 2000.0, 2000.0, 4000.0, 2000.0, ground);
        let at = [[4000.0, 3000.0, 0.0]];
        // The house at Centre is 48.00 m² and its courtyard at Centre is 4.0 by 2.0 = 8.00 m²: 40.00.
        let centre = drafts(&doc, Some(ground), Measure::Centre, None, &at).expect("centre");
        assert!(
            (centre[0].area - 40.00).abs() < 1e-6,
            "got {}",
            centre[0].area
        );
        // The house at Inner is 43.89 m² and its courtyard at Inner is 4.3 by 2.3 = 9.89 m²: 34.00.
        let inner = drafts(&doc, Some(ground), Measure::Inner, None, &at).expect("inner");
        assert!(
            (inner[0].area - 34.00).abs() < 1e-6,
            "got {}",
            inner[0].area
        );
    }
}
