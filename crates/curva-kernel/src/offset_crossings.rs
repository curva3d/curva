//! Offsets that cross themselves (#885, measured in Rhino 8): every part is offset whole, cut where it
//! meets the others, and what lies in another part's band or in a filled corner is taken away. What is
//! left is one curve for each piece, such as two rooms for a plan with a narrow corridor.

use crate::cut::{CROSSING_TOLERANCE, meetings};
use crate::offset::too_far;
use crate::offset_parts::{MEETS, OffsetCorner, Part, ends, filling, part_of, singles, together};
use crate::{Curve, KernelError, Point, cross, crossings, dot, gap, sub, unit};

/// How near two pieces' ends are to be one point, as crossings are only found so exactly.
const JOINS: f64 = 10.0 * MEETS;

/// A filled outside corner: the area from the original corner to its filling, as a flat outline.
struct Wedge {
    corner: Point,
    outline: Vec<[f64; 2]>,
}

/// What an offset's pieces are tried against.
struct Bands {
    sides: Vec<Curve>,
    wedges: Vec<Wedge>,
    /// The ends of an open curve, past which nothing is taken away.
    open_ends: Vec<Point>,
    distance: f64,
    flat: [Point; 2],
}

impl Bands {
    fn flat(&self, p: Point) -> [f64; 2] {
        self.flat.map(|axis| dot(p, axis))
    }

    /// Whether an offset's point is inside a part's band or a filled corner, and so not on the
    /// outline of them all.
    fn cover(&self, p: Point) -> Result<bool, KernelError> {
        for side in &self.sides {
            let near = side.closest_point(p)?;
            // Round a filled corner it is the filling that counts, as a chamfer runs nearer.
            let passed = self.wedges.iter().map(|w| &w.corner).chain(&self.open_ends);
            let mut passed = passed.filter(|c| gap(**c, near) <= JOINS);
            if gap(near, p) < self.distance - JOINS && passed.next().is_none() {
                return Ok(true);
            }
        }
        let at = self.flat(p);
        Ok(self.wedges.iter().any(|w| inside(&w.outline, at)))
    }
}

/// Whether a corner's flat outline, which starts at the corner, holds `p`. On its filling it does
/// not; on the two sides next to the corner it does, as a part's band lies past them.
fn inside(outline: &[[f64; 2]], p: [f64; 2]) -> bool {
    let (mut odd, mut beside) = (false, false);
    for (index, b) in outline.iter().enumerate() {
        let a = outline[(index + outline.len() - 1) % outline.len()];
        let along = [b[0] - a[0], b[1] - a[1]];
        let from = [p[0] - a[0], p[1] - a[1]];
        let length = along[0].hypot(along[1]);
        if length <= f64::EPSILON {
            continue;
        }
        let t = ((from[0] * along[0] + from[1] * along[1]) / (length * length)).clamp(0.0, 1.0);
        if (from[0] - along[0] * t).hypot(from[1] - along[1] * t) <= JOINS {
            if index > 1 {
                return false;
            }
            beside = true;
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / along[1] * along[0] {
            odd = !odd;
        }
    }
    odd || beside
}

/// The lowest and highest corners of the box round a curve's sampled points.
fn bounds(curve: &Curve) -> Result<(Point, Point), KernelError> {
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in curve.sample()? {
        low = std::array::from_fn(|k| low[k].min(p[k]));
        high = std::array::from_fn(|k| high[k].max(p[k]));
    }
    Ok((low, high))
}

/// Whether the straight and curved parts of `curve` cross each other anywhere but at the corners
/// they share.
pub(crate) fn crosses_itself(curve: &Curve) -> Result<bool, KernelError> {
    parts_cross(singles(curve)?, CROSSING_TOLERANCE)
}

/// Whether any two of `parts` cross, touch or pass within `within` of each other anywhere but at
/// the ends they share. Two parts that meet end to end must cross outright, as near the end they
/// share they are always that close.
pub(crate) fn parts_cross(parts: Vec<Curve>, within: f64) -> Result<bool, KernelError> {
    let margin = within.max(JOINS);
    let mut parts = parts
        .into_iter()
        .map(|part| Ok((bounds(&part)?, ends(&part)?, part)))
        .collect::<Result<Vec<_>, KernelError>>()?;
    // In order along X, each part is only tried against those starting before it ends.
    parts.sort_by(|a, b| a.0.0[0].total_cmp(&b.0.0[0]));
    for (index, (bounds, at, part)) in parts.iter().enumerate() {
        for (other_bounds, other_at, other) in &parts[index + 1..] {
            if other_bounds.0[0] > bounds.1[0] + margin {
                break;
            }
            if (1..3).any(|k| {
                other_bounds.0[k] > bounds.1[k] + margin || bounds.0[k] > other_bounds.1[k] + margin
            }) {
                continue;
            }
            let shared = |p: Point| {
                at.iter().any(|a| gap(*a, p) <= JOINS)
                    && other_at.iter().any(|a| gap(*a, p) <= JOINS)
            };
            let joined = at
                .iter()
                .any(|a| other_at.iter().any(|b| gap(*a, *b) <= JOINS));
            let near = if joined { CROSSING_TOLERANCE } else { within };
            if meetings(part, other, near)?.into_iter().any(|p| !shared(p)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// `curve` offset `amount` to its left without the parts that cross, one curve for each piece
/// left. Refused when nothing is, or when an open curve's offset no longer runs from end to end.
pub(crate) fn offset_uncrossed(
    curve: &Curve,
    normal: Point,
    amount: f64,
    corner: OffsetCorner,
) -> Result<Vec<Curve>, KernelError> {
    let sides = singles(curve)?;
    // An arc smaller than the distance leaves nothing of its own.
    let parts: Vec<Option<Part>> = sides
        .iter()
        .map(|side| part_of(side, normal, amount).ok())
        .collect();
    let (first, last) = (ends(&sides[0])?[0], ends(&sides[sides.len() - 1])?[1]);
    let closed = gap(first, last) <= MEETS;
    let x = unit(sub(ends(&sides[0])?[1], first))
        .or_else(|| unit(cross(normal, [1.0, 0.0, 0.0])))
        .ok_or_else(too_far)?;
    let mut bands = Bands {
        sides,
        wedges: Vec::new(),
        open_ends: if closed {
            Vec::new()
        } else {
            vec![first, last]
        },
        distance: amount.abs(),
        flat: [x, cross(normal, x)],
    };
    let mut raw: Vec<Curve> = parts.iter().flatten().map(|p| p.curve.clone()).collect();
    for index in 0..if closed { parts.len() } else { parts.len() - 1 } {
        let (Some(a), Some(b)) = (&parts[index], &parts[(index + 1) % parts.len()]) else {
            continue;
        };
        let turn = dot(cross(a.along[1], b.along[0]), normal);
        if turn * amount >= 0.0 || gap(ends(&a.curve)?[1], ends(&b.curve)?[0]) <= MEETS {
            continue;
        }
        let filled = filling(a, b, normal, amount, corner)?;
        let mut outline = vec![bands.flat(a.corners[1])];
        for piece in &filled {
            outline.extend(piece.sample()?.into_iter().map(|p| bands.flat(p)));
        }
        bands.wedges.push(Wedge {
            corner: a.corners[1],
            outline,
        });
        raw.extend(filled);
    }
    let begin_and_end = match (parts.first(), parts.last()) {
        (Some(Some(a)), Some(Some(b))) if !closed => Some((ends(&a.curve)?[0], ends(&b.curve)?[1])),
        _ => None,
    };
    let chains = chained(outline_pieces(&raw, &bands)?)?;
    let mut made = Vec::new();
    for chain in chains {
        let (from, to) = (ends(&chain[0])?[0], ends(&chain[chain.len() - 1])?[1]);
        let round = gap(from, to) <= JOINS;
        let whole =
            begin_and_end.is_some_and(|(a, b)| gap(a, from) <= JOINS && gap(b, to) <= JOINS);
        if !round && !whole {
            return Err(too_far());
        }
        made.push(if round {
            together(from_a_corner(chain)?, true)?
        } else {
            together(chain, false)?
        });
    }
    if made.is_empty() {
        return Err(too_far());
    }
    Ok(made)
}

/// The raw offset's curves cut where they meet, without what the bands cover. Of pieces lying on
/// each other one stays, or neither when they run opposite ways and shut a gap.
fn outline_pieces(raw: &[Curve], bands: &Bands) -> Result<Vec<Curve>, KernelError> {
    let mut kept: Vec<(Point, Curve)> = Vec::new();
    for (index, curve) in raw.iter().enumerate() {
        let own = ends(curve)?;
        let mut cuts: Vec<Point> = Vec::new();
        for (other_index, other) in raw.iter().enumerate() {
            if other_index == index {
                continue;
            }
            let mut meets = crossings(curve, other)?;
            // Where curves lie on each other, their ends are what cuts.
            for end in ends(other)? {
                if gap(curve.closest_point(end)?, end) <= MEETS {
                    meets.push(end);
                }
            }
            for p in meets {
                if own.iter().chain(&cuts).all(|q| gap(*q, p) > JOINS) {
                    cuts.push(p);
                }
            }
        }
        for piece in curve.cut_at(&cuts)? {
            let [from, to] = ends(&piece)?;
            let path = piece.sample()?;
            let middle = match path.as_slice() {
                [a, b] => std::array::from_fn(|k| (a[k] + b[k]) / 2.0),
                longer => longer[longer.len() / 2],
            };
            if piece.length()? <= JOINS || bands.cover(piece.closest_point(middle)?)? {
                continue;
            }
            let same = kept.iter().position(|(m, _)| gap(*m, middle) <= JOINS);
            match same {
                None => kept.push((middle, piece)),
                Some(at) if gap(ends(&kept[at].1)?[0], from) > JOINS && gap(from, to) > JOINS => {
                    kept.swap_remove(at);
                }
                Some(_) => {}
            }
        }
    }
    Ok(kept.into_iter().map(|(_, piece)| piece).collect())
}

/// Pieces put one after another, each chain from where nothing leads to it.
fn chained(pieces: Vec<Curve>) -> Result<Vec<Vec<Curve>>, KernelError> {
    let mut left = pieces
        .into_iter()
        .map(|piece| Ok((ends(&piece)?, piece)))
        .collect::<Result<Vec<_>, KernelError>>()?;
    let mut chains = Vec::new();
    while !left.is_empty() {
        let begins = |at: usize| left.iter().all(|(e, _)| gap(e[1], left[at].0[0]) > JOINS);
        let start = (0..left.len()).find(|at| begins(*at)).unwrap_or(0);
        let ([_, mut to], piece) = left.remove(start);
        let mut chain = vec![piece];
        while let Some(next) = left.iter().position(|(e, _)| gap(e[0], to) <= JOINS) {
            let (e, piece) = left.remove(next);
            to = e[1];
            chain.push(piece);
        }
        chains.push(chain);
    }
    Ok(chains)
}

/// A closed chain turned to start at a corner, so no straight side is left in two.
fn from_a_corner(mut chain: Vec<Curve>) -> Result<Vec<Curve>, KernelError> {
    let way = |piece: &Curve| -> Result<Option<Point>, KernelError> {
        let [from, to] = ends(piece)?;
        Ok(match piece {
            Curve::Line { .. } => unit(sub(to, from)),
            _ => None,
        })
    };
    for index in 0..chain.len() {
        let before = way(&chain[(index + chain.len() - 1) % chain.len()])?;
        let straight = match (before, way(&chain[index])?) {
            (Some(a), Some(b)) => dot(a, b) > 1.0 - 1e-12,
            _ => false,
        };
        if !straight {
            chain.rotate_left(index);
            break;
        }
    }
    Ok(chain)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Point = [0.0, 0.0, 1.0];
    const CORNERS: [OffsetCorner; 4] = [
        OffsetCorner::Sharp,
        OffsetCorner::Round,
        OffsetCorner::Smooth,
        OffsetCorner::Chamfer,
    ];

    fn polyline(points: &[[f64; 2]], closed: bool) -> Curve {
        Curve::polyline(points.iter().map(|p| [p[0], p[1], 0.0]).collect(), closed).unwrap()
    }

    /// Two 6 by 6 rooms joined by a neck 1 wide.
    fn dumbbell() -> Curve {
        let points = [
            [0.0, 0.0],
            [6.0, 0.0],
            [6.0, 2.5],
            [10.0, 2.5],
            [10.0, 0.0],
            [16.0, 0.0],
            [16.0, 6.0],
            [10.0, 6.0],
            [10.0, 3.5],
            [6.0, 3.5],
            [6.0, 6.0],
            [0.0, 6.0],
        ];
        polyline(&points, true)
    }

    /// The lengths of an offset's pieces, with each of Rhino's corners in turn.
    fn check(curve: &Curve, side: f64, distance: f64, pieces: usize, rhino: [f64; 4]) {
        for (corner, want) in CORNERS.into_iter().zip(rhino) {
            let made = curve.offset_pieces(UP, distance, side, corner).unwrap();
            assert_eq!(made.len(), pieces, "{corner:?}");
            for piece in &made {
                let got = piece.length().unwrap();
                assert!(
                    (got - want).abs() < 1e-4,
                    "{corner:?} gives {got}, Rhino {want}"
                );
                assert_eq!(piece.is_closed().unwrap(), curve.is_closed().unwrap());
            }
        }
    }

    #[test]
    fn a_neck_narrower_than_the_offset_leaves_two_curves() {
        check(
            &dumbbell(),
            1.0,
            1.0,
            2,
            [16.0, 16.0472, 16.01518, 16.41421],
        );
        let made = dumbbell().offset_pieces(UP, 1.0, 1.0, OffsetCorner::Sharp);
        for piece in made.unwrap() {
            assert!(
                matches!(&piece, Curve::Polyline { points, closed: true } if points.len() == 4)
            );
        }
    }

    #[test]
    fn a_gap_the_offset_fills_goes() {
        check(
            &dumbbell(),
            -1.0,
            3.0,
            1,
            [68.0, 63.60629, 64.04263, 64.28427],
        );
        let notch = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 6.0],
            [5.5, 6.0],
            [5.5, 3.0],
            [4.5, 3.0],
            [4.5, 6.0],
            [0.0, 6.0],
        ];
        let notch = polyline(&notch, true);
        check(&notch, -1.0, 1.0, 1, [40.0, 38.33038, 38.58661, 38.07107]);
        check(&notch, 1.0, 1.0, 1, [30.0, 29.14159, 29.28572, 28.82843]);
    }

    #[test]
    fn an_open_curve_keeps_its_ends() {
        let bump = [
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 3.0],
            [5.0, 3.0],
            [5.0, 0.0],
            [10.0, 0.0],
        ];
        let bump = polyline(&bump, false);
        check(&bump, -1.0, 1.0, 1, [10.0, 10.0472, 10.01518, 10.41421]);
        check(&bump, 1.0, 1.0, 1, [16.0, 15.14159, 15.28572, 14.82843]);
        let straight = bump.offset_pieces(UP, 1.0, -1.0, OffsetCorner::Sharp);
        assert!(matches!(straight.unwrap()[0], Curve::Line { .. }));
    }

    #[test]
    fn an_arc_smaller_than_the_distance_goes_with_its_gap() {
        let line = |a: [f64; 2], b: [f64; 2]| Curve::line([a[0], a[1], 0.0], [b[0], b[1], 0.0]);
        let (x, y) = ([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let slot = Curve::compound(vec![
            line([0.0, 0.0], [4.0, 0.0]).unwrap(),
            line([4.0, 0.0], [4.0, 3.0]).unwrap(),
            Curve::Arc {
                centre: [4.8, 3.0, 0.0],
                radius: 0.8,
                x,
                y,
                sweep: std::f64::consts::PI,
            },
            line([5.6, 3.0], [5.6, 0.0]).unwrap(),
            line([5.6, 0.0], [10.0, 0.0]).unwrap(),
        ])
        .unwrap();
        check(&slot, -1.0, 1.0, 1, [10.0, 10.25459, 10.14571, 10.66274]);
        check(&slot, 1.0, 1.0, 1, [16.05487; 4]);
    }

    #[test]
    fn nothing_left_is_refused() {
        let rectangle = polyline(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]], true);
        let l = [
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [4.0, 10.0],
            [0.0, 10.0],
        ];
        for corner in CORNERS {
            assert!(rectangle.offset_pieces(UP, 4.0, 1.0, corner).is_err());
        }
        let l = polyline(&l, true).offset_pieces(UP, 2.5, 1.0, OffsetCorner::Sharp);
        assert!(l.is_err());
    }
}
