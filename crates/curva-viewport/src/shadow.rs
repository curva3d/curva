//! Crisp shadows for a plan (spec `live-plans.md` §11). A solid's shadow on a floor is the union of the
//! projections of its triangles along the sun, for the part of the solid between the floor and the cut.
//! `solid_shadow_rings` gives those rings, counter-clockwise, for one non-zero path; overlaps fill once.
//! This module is the geometry only: it draws and keeps nothing. The lit-triangle rings and the outline
//! of their union are tested helpers, kept for a clean DXF edge later.

#[cfg(test)]
use std::collections::HashMap;

use curva_kernel::Point;

/// A point's exact key, for matching the corners of triangles that share a mesh vertex. `+ 0.0`
/// turns a negative zero into a positive one, so the two match.
#[cfg(test)]
type Key = [u64; 2];

#[cfg(test)]
fn key(p: [f64; 2]) -> Key {
    [(p[0] + 0.0).to_bits(), (p[1] + 0.0).to_bits()]
}

/// The direction the light travels for a sun at `compass` degrees clockwise from north (north is +y,
/// east +x) and `height` degrees above the horizon. Its z is negative for any sun above the horizon.
#[must_use]
pub fn sun_travel(compass: f64, height: f64) -> Point {
    let (c, h) = (compass.to_radians(), height.to_radians());
    [-h.cos() * c.sin(), -h.cos() * c.cos(), -h.sin()]
}

/// The outline of the union of rings: every edge that two rings traverse in opposite directions
/// cancels, since the shared edge of two lit triangles lies inside the shadow. What is left is the
/// boundary, as closed loops. Each ring must be counter-clockwise, as `shadow_rings` makes them.
#[must_use]
#[cfg(test)]
pub fn shadow_outline(rings: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
    let mut open: HashMap<(Key, Key), ([f64; 2], [f64; 2])> = HashMap::new();
    for ring in rings {
        let n = ring.len();
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if open.remove(&(key(b), key(a))).is_none() {
                open.insert((key(a), key(b)), (a, b));
            }
        }
    }
    let edges: Vec<([f64; 2], [f64; 2])> = open.into_values().collect();
    let mut by_start: HashMap<Key, Vec<usize>> = HashMap::new();
    for (i, (a, _)) in edges.iter().enumerate() {
        by_start.entry(key(*a)).or_default().push(i);
    }
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    for start in 0..edges.len() {
        if used[start] {
            continue;
        }
        let first = key(edges[start].0);
        let mut current = start;
        let mut outline = Vec::new();
        loop {
            used[current] = true;
            outline.push(edges[current].0);
            let end = key(edges[current].1);
            if end == first {
                break;
            }
            let next = by_start
                .get(&end)
                .and_then(|options| options.iter().copied().find(|&j| !used[j]));
            match next {
                Some(j) => current = j,
                None => break,
            }
        }
        loops.push(outline);
    }
    loops
}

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

/// The shadow of one triangle on the floor: its three corners projected. `None` when the triangle
/// faces away from the sun (its normal does not point against the light), or a corner casts none.
/// The triangle's corners must be wound so that the normal points out of the solid.
#[must_use]
#[cfg(test)]
pub fn triangle_shadow(tri: [Point; 3], sun: Point, floor: f64) -> Option<[[f64; 2]; 3]> {
    if dot(normal(tri), sun) >= 0.0 {
        return None;
    }
    Some([
        shadow_point(tri[0], sun, floor)?,
        shadow_point(tri[1], sun, floor)?,
        shadow_point(tri[2], sun, floor)?,
    ])
}

/// The shadow of a solid as closed rings for one path: each lit triangle's shadow, turned
/// counter-clockwise, so that overlapping rings add up under the non-zero fill rule and are not
/// cancelled. Degenerate triangles (no area) are left out.
#[must_use]
#[cfg(test)]
pub fn shadow_rings(tris: &[[Point; 3]], sun: Point, floor: f64) -> Vec<Vec<[f64; 2]>> {
    shadow_triangles(tris, sun, floor)
        .into_iter()
        .filter_map(|tri| {
            let mut ring = tri.to_vec();
            let twice = signed_twice_area(&ring);
            if twice == 0.0 {
                return None;
            }
            if twice < 0.0 {
                ring.reverse();
            }
            Some(ring)
        })
        .collect()
}

/// Keeps the part of a polygon where `side` is zero or more: Sutherland-Hodgman against one plane.
fn clip_half(poly: &[Point], side: impl Fn(Point) -> f64) -> Vec<Point> {
    let mut out = Vec::new();
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (da, db) = (side(a), side(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push([
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
    }
    out
}

/// The part of a triangle between the heights `low` and `high`, as triangles (none, one or two).
#[must_use]
pub fn clip_to_slab(tri: [Point; 3], low: f64, high: f64) -> Vec<[Point; 3]> {
    let upper = clip_half(&tri, |p| high - p[2]);
    let poly = clip_half(&upper, |p| p[2] - low);
    (1..poly.len().saturating_sub(1))
        .map(|i| [poly[0], poly[i], poly[i + 1]])
        .collect()
}

/// The shadow of a solid cut at height `cut`, on the floor at `floor`, as closed rings for one path.
/// Only the part of the solid between the floor and the cut casts (a roof above the cut does not). Every
/// clipped triangle is used, lit or not: the faces the sun does not reach are needed to fill the
/// shadow, and each ring is turned counter-clockwise so that they add under the non-zero rule.
#[must_use]
pub fn solid_shadow_rings(
    tris: &[[Point; 3]],
    sun: Point,
    floor: f64,
    cut: f64,
) -> Vec<Vec<[f64; 2]>> {
    tris.iter()
        .flat_map(|tri| clip_to_slab(*tri, floor, cut))
        .filter_map(|piece| {
            let corners = [
                shadow_point(piece[0], sun, floor)?,
                shadow_point(piece[1], sun, floor)?,
                shadow_point(piece[2], sun, floor)?,
            ];
            let mut ring = corners.to_vec();
            let twice = signed_twice_area(&ring);
            if twice == 0.0 {
                return None;
            }
            if twice < 0.0 {
                ring.reverse();
            }
            Some(ring)
        })
        .collect()
}

/// Twice the signed area of a closed ring: positive when counter-clockwise.
fn signed_twice_area(ring: &[[f64; 2]]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

/// The shadows of a solid's triangles on the floor. Their union is the solid's shadow; the triangles
/// are returned as they are, and they may overlap.
#[must_use]
#[cfg(test)]
pub fn shadow_triangles(tris: &[[Point; 3]], sun: Point, floor: f64) -> Vec<[[f64; 2]; 3]> {
    tris.iter()
        .filter_map(|tri| triangle_shadow(*tri, sun, floor))
        .collect()
}

#[cfg(test)]
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[cfg(test)]
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
fn normal(tri: [Point; 3]) -> Point {
    cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of a triangle on the floor.
    fn area(t: [[f64; 2]; 3]) -> f64 {
        let (a, b, c) = (t[0], t[1], t[2]);
        ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
    }

    /// Whether a floor point lies inside (or on) a triangle, by the sign of its three edge tests.
    fn inside(p: [f64; 2], t: [[f64; 2]; 3]) -> bool {
        let side = |a: [f64; 2], b: [f64; 2]| {
            (p[0] - b[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (p[1] - b[1])
        };
        let (d1, d2, d3) = (side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0]));
        let negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
        let positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
        !(negative && positive)
    }

    fn shaded(p: [f64; 2], shadows: &[[[f64; 2]; 3]]) -> bool {
        shadows.iter().any(|t| inside(p, *t))
    }

    /// The twelve triangles of a box, each wound so its normal points out of the box.
    fn boxed(lo: Point, hi: Point) -> Vec<[Point; 3]> {
        let corner = |bits: u8| {
            [
                if bits & 1 == 0 { lo[0] } else { hi[0] },
                if bits & 2 == 0 { lo[1] } else { hi[1] },
                if bits & 4 == 0 { lo[2] } else { hi[2] },
            ]
        };
        let middle = [
            (lo[0] + hi[0]) / 2.0,
            (lo[1] + hi[1]) / 2.0,
            (lo[2] + hi[2]) / 2.0,
        ];
        let faces: [[u8; 4]; 6] = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        let mut tris = Vec::new();
        for [a, b, c, d] in faces {
            for mut tri in [
                [corner(a), corner(b), corner(c)],
                [corner(a), corner(c), corner(d)],
            ] {
                let centre =
                    [0, 1, 2].map(|i| (tri[0][i] + tri[1][i] + tri[2][i]) / 3.0 - middle[i]);
                if dot(normal(tri), centre) < 0.0 {
                    tri.swap(1, 2);
                }
                tris.push(tri);
            }
        }
        tris
    }

    /// A box 2 wide, 3 deep, from 5 to 7 high: with the sun straight down, only its top face is lit, and
    /// its shadow is that top, 6 square units.
    #[test]
    fn a_box_under_a_vertical_sun_casts_its_top_face() {
        let shadows = shadow_triangles(
            &boxed([0.0, 0.0, 5.0], [2.0, 3.0, 7.0]),
            [0.0, 0.0, -1.0],
            0.0,
        );
        assert_eq!(shadows.len(), 2, "{shadows:?}");
        let total: f64 = shadows.iter().map(|t| area(*t)).sum();
        assert!((total - 6.0).abs() < 1e-9, "{total}");
    }

    /// A point 2 high, with the sun going one across for each one down, casts its shadow 2 across.
    #[test]
    fn a_slanted_sun_moves_the_shadow_along_it() {
        assert_eq!(
            shadow_point([1.0, 0.0, 2.0], [1.0, 0.0, -1.0], 0.0),
            Some([3.0, 0.0])
        );
    }

    /// A sun that does not travel down casts nothing, and so does a point under the floor.
    #[test]
    fn no_downward_sun_or_point_under_the_floor_casts_a_shadow() {
        assert_eq!(shadow_point([0.0, 0.0, 2.0], [1.0, 0.0, 0.0], 0.0), None);
        assert_eq!(shadow_point([0.0, 0.0, -2.0], [0.0, 0.0, -1.0], 0.0), None);
    }

    /// An L-shaped wall, two boxes, under a slanted sun: the notch of the L is not in its shadow. A
    /// convex hull of the whole wall would cover the notch, so this checks the faces are used instead.
    #[test]
    fn an_l_shaped_wall_leaves_its_notch_in_the_light() {
        let mut wall = boxed([0.0, 0.0, 0.0], [4.0, 1.0, 3.0]);
        wall.extend(boxed([0.0, 1.0, 0.0], [1.0, 4.0, 3.0]));
        let shadows = shadow_triangles(&wall, [0.2, 0.0, -1.0], 0.0);
        assert!(
            shaded([2.0, 0.5], &shadows),
            "the long arm casts its shadow"
        );
        assert!(
            shaded([0.5, 3.0], &shadows),
            "the short arm casts its shadow"
        );
        assert!(!shaded([2.5, 3.0], &shadows), "the notch is in the light");
    }

    /// A wall of two piers with a gap between them, under a slanted sun: light falls through the gap to
    /// the floor, so the gap's floor is not in shadow, while the floor behind each pier is.
    #[test]
    fn light_falls_through_the_opening_of_a_wall() {
        let mut wall = boxed([0.0, 0.0, 0.0], [1.0, 1.0, 3.0]);
        wall.extend(boxed([3.0, 0.0, 0.0], [4.0, 1.0, 3.0]));
        let shadows = shadow_triangles(&wall, [0.2, 0.0, -1.0], 0.0);
        assert!(
            shaded([0.5, 0.5], &shadows),
            "behind the left pier is shadowed"
        );
        assert!(
            shaded([3.8, 0.5], &shadows),
            "behind the right pier is shadowed"
        );
        assert!(
            !shaded([2.3, 0.5], &shadows),
            "the light goes through the gap"
        );
    }

    /// A box under a slanted sun has four lit triangles (the top and the side that faces the sun), and
    /// each of their rings comes out counter-clockwise, so they add rather than cancel.
    #[test]
    fn every_lit_ring_is_counter_clockwise() {
        let rings = shadow_rings(
            &boxed([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
            [0.2, 0.0, -1.0],
            0.0,
        );
        assert_eq!(rings.len(), 4, "{rings:?}");
        for ring in &rings {
            assert!(signed_twice_area(ring) > 0.0, "{ring:?}");
        }
    }

    /// The top and the sun-facing side of a unit box meet along one edge, which cancels: their outline is
    /// one loop around the union, of area 1 (the top) plus 0.2 (the side), which is 1.2.
    #[test]
    fn the_outline_of_a_box_is_one_loop_around_its_lit_union() {
        let rings = shadow_rings(
            &boxed([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]),
            [0.2, 0.0, -1.0],
            0.0,
        );
        let loops = shadow_outline(&rings);
        assert_eq!(loops.len(), 1, "{loops:?}");
        let area: f64 = loops.iter().map(|l| signed_twice_area(l) / 2.0).sum();
        assert!((area - 1.2).abs() < 1e-9, "{area}");
    }

    /// A sun overhead travels straight down; a sun in the east (compass 90) travels west, and one in the
    /// north (compass 0) travels south. Each is unit length.
    #[test]
    fn the_sun_travels_away_from_where_it_is() {
        let overhead = sun_travel(0.0, 90.0);
        assert!(overhead[0].abs() < 1e-9 && overhead[1].abs() < 1e-9);
        assert!((overhead[2] + 1.0).abs() < 1e-9);
        let east = sun_travel(90.0, 45.0);
        assert!(east[0] < 0.0 && east[2] < 0.0, "{east:?}");
        let north = sun_travel(0.0, 45.0);
        assert!(north[1] < 0.0 && north[2] < 0.0, "{north:?}");
        for travel in [overhead, east, north] {
            let length = (travel[0].powi(2) + travel[1].powi(2) + travel[2].powi(2)).sqrt();
            assert!((length - 1.0).abs() < 1e-9);
        }
    }

    /// A 4 m wall, 0.2 thick and 3 high, cut at 1.2: its shadow is that of a 1.2 m wall. With the sun
    /// leaning 0.2 along y per unit of height, the shadow reaches 0.2 x 1.2 = 0.24 past the wall (y 0.44),
    /// not the 0.6 of the full 3 m wall (y 0.8).
    #[test]
    fn a_wall_cut_at_one_point_two_casts_the_shadow_of_a_one_point_two_wall() {
        let wall = boxed([0.0, 0.0, 0.0], [4.0, 0.2, 3.0]);
        let rings = solid_shadow_rings(&wall, [0.0, 0.2, -1.0], 0.0, 1.2);
        let tris: Vec<[[f64; 2]; 3]> = rings.iter().map(|r| [r[0], r[1], r[2]]).collect();
        assert!(shaded([2.0, 0.43], &tris), "inside the 1.2 m shadow");
        assert!(
            !shaded([2.0, 0.46], &tris),
            "past it: the wall above the cut casts nothing"
        );
        assert!(
            !shaded([2.0, 0.7], &tris),
            "the full 3 m wall would reach here"
        );
    }

    /// A slab above the cut casts no shadow at all: only what lies between the floor and the cut does.
    #[test]
    fn a_slab_above_the_cut_casts_no_shadow() {
        let slab = boxed([0.0, 0.0, 2.0], [4.0, 4.0, 2.2]);
        assert!(solid_shadow_rings(&slab, [0.0, 0.2, -1.0], 0.0, 1.2).is_empty());
    }
}
