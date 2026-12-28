//! Crisp shadows on a plan, first version (spec `live-plans.md` §11). An object's shadow on the
//! ground is the region its outline sweeps as it goes down along the sun: its footprint, its
//! footprint moved along the sun to the ground, and for each edge the four-sided area between the
//! edge and its moved copy. Their union is taken with Curva's own 2D union (`union_loops`). That is
//! exact for any upright shape, holes included, so an L-shaped house or a slab with a courtyard gets
//! no shadow across its inner corner. A full kernel projection would replace `shadow_on_ground` and
//! keep its shape.

use curva_document::outline_join::{inside_ring, union_loops};
use curva_kernel::{Curve, Point};

/// How finely the outer ring's bounding box is searched for a point inside it.
const GRID: usize = 16;

/// The shadow of an object with `rings` (its outline on the ground: the outer ring first, then any
/// holes; each ring in millimetres, not repeating its first point), standing from height `ground`
/// to `top`, cast by a sun in direction `sun` (from the ground toward the sun, z up). Returns the
/// shadow's loops on the ground, outer loops and holes alike; they fill even-odd. `None` when the
/// sun is not above the ground, there is no outer ring, or the union cannot be made.
#[must_use]
pub fn shadow_on_ground(
    rings: &[Vec<[f64; 2]>],
    ground: f64,
    top: f64,
    sun: [f64; 3],
) -> Option<Vec<Vec<[f64; 2]>>> {
    if sun[2] <= 0.0 || !sun[2].is_finite() {
        return None;
    }
    let outer = rings.first().filter(|ring| ring.len() >= 3)?;
    // A point at the top casts its shadow along -sun, down to the ground: the offset is the height
    // over the sun's height, times the sun's horizontal direction, reversed.
    let drop = (top - ground).max(0.0) / sun[2];
    let offset = [-sun[0] * drop, -sun[1] * drop];
    let mut pieces: Vec<Vec<[f64; 2]>> = Vec::new();
    for ring in rings.iter().filter(|ring| ring.len() >= 3) {
        pieces.push(ring.clone());
        pieces.push(ring.iter().map(|p| moved(*p, offset)).collect());
        for (a, b) in edges(ring) {
            pieces.push(vec![a, b, moved(b, offset), moved(a, offset)]);
        }
    }
    let pick = inside_point(outer)?;
    union_of(&pieces, ground, pick)
}

fn moved(p: [f64; 2], offset: [f64; 2]) -> [f64; 2] {
    [p[0] + offset[0], p[1] + offset[1]]
}

/// The edges of a closed ring, each from a point to the next, the last back to the first.
fn edges(ring: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    (0..ring.len()).map(move |i| (ring[i], ring[(i + 1) % ring.len()]))
}

/// A point inside `ring`, found on a grid over its bounding box.
fn inside_point(ring: &[[f64; 2]]) -> Option<[f64; 2]> {
    let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in ring {
        for axis in 0..2 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    let fraction = |k: usize| (k as f64 + 0.5) / GRID as f64;
    (0..GRID)
        .flat_map(|i| (0..GRID).map(move |j| (i, j)))
        .map(|(i, j)| {
            [
                low[0] + (high[0] - low[0]) * fraction(i),
                low[1] + (high[1] - low[1]) * fraction(j),
            ]
        })
        .find(|p| inside_ring(*p, ring))
}

/// The union of the flat `pieces` on the ground: their loops, as points on the ground.
fn union_of(pieces: &[Vec<[f64; 2]>], ground: f64, pick: [f64; 2]) -> Option<Vec<Vec<[f64; 2]>>> {
    let curves: Vec<Curve> = pieces
        .iter()
        .filter_map(|piece| {
            let points: Vec<Point> = piece.iter().map(|p| [p[0], p[1], ground]).collect();
            Curve::polyline(points, true).ok()
        })
        .collect();
    let picks = [[pick[0], pick[1], ground]];
    let loops = union_loops(&curves, &picks, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]).ok()?;
    let mut out = Vec::with_capacity(loops.len());
    for curve in &loops {
        let mut points: Vec<[f64; 2]> = curve.sample().ok()?.iter().map(|p| [p[0], p[1]]).collect();
        if points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        out.push(points);
    }
    Some(out)
}

/// The union of flat closed polygons on the ground, as loops (outer loops and holes, filling
/// even-odd), with the same union as [`shadow_on_ground`]. `None` when there is no polygon or the
/// union cannot be made.
#[must_use]
pub fn union_polygons(pieces: &[Vec<[f64; 2]>]) -> Option<Vec<Vec<[f64; 2]>>> {
    let pick = pieces
        .iter()
        .find(|piece| piece.len() >= 3)
        .and_then(|piece| inside_point(piece))?;
    union_of(pieces, 0.0, pick)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of a loop by the shoelace formula, unsigned.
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

    /// The loops' areas, smallest first.
    fn areas(loops: &[Vec<[f64; 2]>]) -> Vec<f64> {
        let mut all: Vec<f64> = loops.iter().map(|l| area(l)).collect();
        all.sort_by(f64::total_cmp);
        all
    }

    fn square(side: f64) -> Vec<[f64; 2]> {
        vec![[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]]
    }

    /// An L in millimetres: 20 by 10 along the bottom, with a 10 by 10 wing up on the left.
    fn l_shape() -> Vec<[f64; 2]> {
        vec![
            [0.0, 0.0],
            [20.0, 0.0],
            [20.0, 10.0],
            [10.0, 10.0],
            [10.0, 20.0],
            [0.0, 20.0],
        ]
    }

    #[test]
    fn a_box_casts_the_shadow_its_height_and_the_sun_give() {
        // A 10 mm square three high, the sun at 45 degrees from +x: the shadow runs 3 mm to -x,
        // so the swept area is 100 plus 3 by 10: 130, one loop.
        let loops = shadow_on_ground(&[square(10.0)], 0.0, 3.0, [1.0, 0.0, 1.0]).expect("a shadow");
        assert_eq!(loops.len(), 1);
        assert!(
            (areas(&loops)[0] - 130.0).abs() < 1e-6,
            "{:?}",
            areas(&loops)
        );
    }

    #[test]
    fn an_l_shape_gets_no_shadow_across_its_inner_corner() {
        // The L is 300. Sweeping it 3 mm to -x adds 3 by its height of 20: 360, one loop. A convex
        // hull of the same points would be larger, with a shadow across the inside corner.
        let loops = shadow_on_ground(&[l_shape()], 0.0, 3.0, [1.0, 0.0, 1.0]).expect("a shadow");
        assert_eq!(loops.len(), 1, "{loops:?}");
        assert!(
            (areas(&loops)[0] - 360.0).abs() < 1e-6,
            "{:?}",
            areas(&loops)
        );
    }

    #[test]
    fn a_slab_with_a_hole_keeps_its_hole() {
        // A 20 mm square with a 4 mm square hole in it, the sun as above. The outer edge sweeps to a
        // 23 by 20 rectangle, 460. The hole moves 3 mm to -x, so only its strip from x 5 to 6 stays
        // open: 4. Two loops.
        let hole = vec![[5.0, 5.0], [5.0, 9.0], [9.0, 9.0], [9.0, 5.0]];
        let loops =
            shadow_on_ground(&[square(20.0), hole], 0.0, 3.0, [1.0, 0.0, 1.0]).expect("a shadow");
        let found = areas(&loops);
        assert_eq!(found.len(), 2, "{loops:?}");
        assert!((found[0] - 4.0).abs() < 1e-6, "{found:?}");
        assert!((found[1] - 460.0).abs() < 1e-6, "{found:?}");
    }

    #[test]
    fn no_sun_above_the_ground_casts_no_shadow() {
        assert!(shadow_on_ground(&[square(10.0)], 0.0, 3.0, [1.0, 0.0, 0.0]).is_none());
        assert!(shadow_on_ground(&[square(10.0)], 0.0, 3.0, [1.0, 0.0, -1.0]).is_none());
    }

    #[test]
    fn a_flat_object_casts_its_own_outline() {
        // Zero height: nothing moves, so the shadow is the outline itself, 100.
        let loops = shadow_on_ground(&[square(10.0)], 2.0, 2.0, [0.3, 0.2, 1.0]).expect("a shadow");
        assert!(
            (areas(&loops)[0] - 100.0).abs() < 1e-6,
            "{:?}",
            areas(&loops)
        );
    }
}
