//! Offsetting polylines and joined curves part by part, with Rhino's corner styles (#849, measured):
//! each part is offset on its own, outside corners are filled as [`OffsetCorner`] says, and inside
//! corners are trimmed where the parts cross.

use crate::offset::{offset_smooth, plus, too_far};
use crate::offset_crossings::{crosses_itself, offset_uncrossed};
use crate::{Curve, KernelError, Point, Spline, cross, crossings, dot, gap, sub, unit};
use serde::{Deserialize, Serialize};

/// How an offset fills the corners on its outside, as Rhino's `Corner`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OffsetCorner {
    /// The sides carried straight on until they meet.
    #[default]
    Sharp,
    /// An arc round the original corner.
    Round,
    /// A cubic that leaves both sides smoothly.
    Smooth,
    /// A straight line across.
    Chamfer,
}

/// How far apart two parts' ends may be and still meet, in millimetres.
pub(crate) const MEETS: f64 = 1e-6;

/// One part of the curve, offset, and which way the original part runs at its ends.
pub(crate) struct Part {
    pub(crate) curve: Curve,
    /// The original part's ends, where the corners are.
    pub(crate) corners: [Point; 2],
    /// The directions at those ends, of length 1.
    pub(crate) along: [Point; 2],
}

pub(crate) fn ends(curve: &Curve) -> Result<[Point; 2], KernelError> {
    let path = curve.sample()?;
    match (path.first(), path.last()) {
        (Some(a), Some(b)) => Ok([*a, *b]),
        _ => Err(too_far()),
    }
}

/// One part moved `amount` to its left, seen from `normal`.
pub(crate) fn part_of(original: &Curve, normal: Point, amount: f64) -> Result<Part, KernelError> {
    let spline = Spline::of(original)?;
    let (from, to) = spline.domain();
    let along = [
        unit(spline.derivative(from)).ok_or_else(too_far)?,
        unit(spline.derivative(to)).ok_or_else(too_far)?,
    ];
    let curve = match original {
        Curve::Line { start, end } => {
            let left = cross(normal, along[0]);
            Curve::line(plus(*start, left, amount), plus(*end, left, amount))?
        }
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        } => {
            // Turning left its centre is on the left, so a move to the left makes it smaller.
            let turn = dot(cross(*x, *y), normal).signum();
            let radius = radius - turn * amount;
            if radius <= MEETS {
                return Err(too_far());
            }
            Curve::Arc {
                centre: *centre,
                radius,
                x: *x,
                y: *y,
                sweep: *sweep,
            }
        }
        other => offset_smooth(&other.sample()?, false, normal, amount)?,
    };
    Ok(Part {
        curve,
        corners: ends(original)?,
        along,
    })
}

/// What goes between two offset parts at an outside corner: the lines `Sharp` carries on, or the
/// one piece of the other styles.
pub(crate) fn filling(
    a: &Part,
    b: &Part,
    normal: Point,
    amount: f64,
    style: OffsetCorner,
) -> Result<Vec<Curve>, KernelError> {
    let (from, to) = (ends(&a.curve)?[1], ends(&b.curve)?[0]);
    let (into, out) = (a.along[1], b.along[0]);
    let corner = a.corners[1];
    Ok(match style {
        OffsetCorner::Sharp => {
            let (la, lb) = (cross(normal, into), cross(normal, out));
            let turn = 1.0 + dot(la, lb);
            if turn < 1e-9 {
                return Err(too_far());
            }
            let mitre = std::array::from_fn(|i| (la[i] + lb[i]) / turn);
            let tip = plus(corner, mitre, amount);
            vec![Curve::line(from, tip)?, Curve::line(tip, to)?]
        }
        OffsetCorner::Round => {
            let x = unit(sub(from, corner)).ok_or_else(too_far)?;
            vec![Curve::arc(corner, from, to, x, into)?]
        }
        OffsetCorner::Smooth => {
            // Rhino's handles, from turns of 45, 90 and 135 degrees.
            let handle = gap(from, to) * (3.0 - dot(into, out)) / 6.0;
            let points = vec![from, plus(from, into, handle), plus(to, out, -handle), to];
            vec![Curve::control_point(points, 3, false)?]
        }
        OffsetCorner::Chamfer => vec![Curve::line(from, to)?],
    })
}

/// Two offset parts trimmed back to where they cross, at an inside corner.
fn trim(a: &mut Part, b: &mut Part) -> Result<(), KernelError> {
    let corner = a.corners[1];
    let hit = crossings(&a.curve, &b.curve)?
        .into_iter()
        .min_by(|p, q| gap(*p, corner).total_cmp(&gap(*q, corner)))
        .ok_or_else(too_far)?;
    let keep = |curve: &Curve, first: bool| -> Result<Curve, KernelError> {
        let [start, end] = ends(curve)?;
        if gap(hit, if first { end } else { start }) <= MEETS {
            return Ok(curve.clone());
        }
        let mut pieces = curve.cut_at(&[hit])?;
        if pieces.len() < 2 {
            return Err(too_far());
        }
        Ok(if first {
            pieces.swap_remove(0)
        } else {
            pieces.swap_remove(pieces.len() - 1)
        })
    };
    a.curve = keep(&a.curve, true)?;
    b.curve = keep(&b.curve, false)?;
    Ok(())
}

/// The curves one after another as one: a polyline when they are all lines, straight runs made one
/// line.
pub(crate) fn together(parts: Vec<Curve>, closed: bool) -> Result<Curve, KernelError> {
    let mut merged: Vec<Curve> = Vec::new();
    for part in parts {
        if let (Some(Curve::Line { start, end }), Curve::Line { start: a, end: b }) =
            (merged.last(), &part)
            && let (Some(one), Some(two)) = (unit(sub(*end, *start)), unit(sub(*b, *a)))
            && dot(one, two) > 1.0 - 1e-12
        {
            let whole = Curve::line(*start, *b)?;
            merged.pop();
            merged.push(whole);
        } else {
            merged.push(part);
        }
    }
    let corners: Option<Vec<[Point; 2]>> = merged
        .iter()
        .map(|c| match c {
            Curve::Line { start, end } => Some([*start, *end]),
            _ => None,
        })
        .collect();
    if let Some(lines) = corners {
        let mut points: Vec<Point> = lines.iter().map(|l| l[0]).collect();
        if !closed {
            points.push(lines[lines.len() - 1][1]);
        }
        return match points.as_slice() {
            [a, b] if !closed => Curve::line(*a, *b),
            _ => Curve::polyline(points, closed),
        };
    }
    if merged.len() == 1 {
        return Ok(merged.remove(0));
    }
    Curve::compound(merged)
}

/// The single parts of a polyline or joined curve.
pub(crate) fn singles(curve: &Curve) -> Result<Vec<Curve>, KernelError> {
    Ok(match curve {
        Curve::Polyline { .. } => curve
            .sample()?
            .windows(2)
            .map(|p| Curve::line(p[0], p[1]))
            .collect::<Result<_, _>>()?,
        Curve::Compound { segments } => segments
            .iter()
            .map(singles)
            .collect::<Result<Vec<_>, _>>()?
            .concat(),
        single => vec![single.clone()],
    })
}

impl Curve {
    /// A copy `distance` away on the plane facing along the unit vector `normal`: to the left
    /// when `side` is 1, to the right when it is -1 (see [`Self::side_of_point`]), its outside
    /// corners filled as `corner` says. Parts that would cross are taken away as Rhino does, which
    /// may leave several curves (#885).
    pub fn offset_pieces(
        &self,
        normal: Point,
        distance: f64,
        side: f64,
        corner: OffsetCorner,
    ) -> Result<Vec<Self>, KernelError> {
        let plain = self.offset_with(normal, distance, side, corner);
        let many = matches!(self, Self::Polyline { .. } | Self::Compound { .. });
        if !many || !distance.is_finite() || distance <= 0.0 {
            return plain.map(|one| vec![one]);
        }
        if let Ok(one) = &plain
            && !crosses_itself(one)?
        {
            return plain.map(|one| vec![one]);
        }
        offset_uncrossed(self, normal, side.signum() * distance, corner)
    }

    /// As [`Self::offset_pieces`], all in one, with any parts that cross each other left in.
    pub fn offset_with(
        &self,
        normal: Point,
        distance: f64,
        side: f64,
        corner: OffsetCorner,
    ) -> Result<Self, KernelError> {
        let mitred = matches!(self, Self::Polyline { .. }) && corner == OffsetCorner::Sharp;
        if mitred || !matches!(self, Self::Polyline { .. } | Self::Compound { .. }) {
            return self.offset_on_side(normal, distance, side);
        }
        if !distance.is_finite() || distance <= 0.0 {
            return Err(KernelError(
                "the distance must be more than zero".to_owned(),
            ));
        }
        self.offset_parts(normal, side.signum() * distance, corner)
    }

    /// A polyline or joined curve offset part by part, `amount` to its left.
    pub(crate) fn offset_parts(
        &self,
        normal: Point,
        amount: f64,
        corner: OffsetCorner,
    ) -> Result<Self, KernelError> {
        let mut parts = singles(self)?
            .iter()
            .map(|c| part_of(c, normal, amount))
            .collect::<Result<Vec<_>, _>>()?;
        let count = parts.len();
        let closed = gap(parts[0].corners[0], parts[count - 1].corners[1]) <= MEETS;
        let mut fillings: Vec<Vec<Curve>> = vec![Vec::new(); count];
        for index in 0..if closed { count } else { count - 1 } {
            let next = (index + 1) % count;
            if gap(ends(&parts[index].curve)?[1], ends(&parts[next].curve)?[0]) <= MEETS {
                continue;
            }
            let turn = dot(cross(parts[index].along[1], parts[next].along[0]), normal);
            if turn * amount < 0.0 {
                fillings[index] = filling(&parts[index], &parts[next], normal, amount, corner)?;
            } else {
                let mut one = parts.remove(index);
                // The next part, now that one is out of the list.
                let at = if next > index { index } else { next };
                let result = parts
                    .get_mut(at)
                    .ok_or_else(too_far)
                    .and_then(|two| trim(&mut one, two));
                parts.insert(index, one);
                result?;
            }
        }
        let all = parts
            .into_iter()
            .zip(fillings)
            .flat_map(|(part, filling)| std::iter::once(part.curve).chain(filling))
            .collect();
        together(all, closed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: Point = [0.0, 0.0, 1.0];

    fn line(a: [f64; 2], b: [f64; 2]) -> Curve {
        Curve::line([a[0], a[1], 0.0], [b[0], b[1], 0.0]).unwrap()
    }

    fn polyline(points: &[[f64; 2]], closed: bool) -> Curve {
        Curve::polyline(points.iter().map(|p| [p[0], p[1], 0.0]).collect(), closed).unwrap()
    }

    fn near(curve: &Curve, want: f64) {
        let got = curve.length().unwrap();
        assert!((got - want).abs() < 1e-5, "{got} against {want}");
    }

    const CORNERS: [OffsetCorner; 4] = [
        OffsetCorner::Sharp,
        OffsetCorner::Round,
        OffsetCorner::Smooth,
        OffsetCorner::Chamfer,
    ];

    #[test]
    fn a_rectangles_outside_corners_are_rhinos() {
        // Rhino 8, 10 by 6 offset outwards by 2 (#849); inwards every corner stays sharp.
        let rectangle = polyline(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]], true);
        for (corner, want) in CORNERS
            .into_iter()
            .zip([48.0, 44.566_371, 45.142_863, 43.313_708])
        {
            let made = rectangle.offset_with(UP, 2.0, -1.0, corner).unwrap();
            near(&made, want);
            assert!(made.is_closed().unwrap(), "{corner:?}");
            let inside = rectangle.offset_with(UP, 2.0, 1.0, corner).unwrap();
            near(&inside, 16.0);
            assert!(matches!(inside, Curve::Polyline { closed: true, .. }));
        }
    }

    #[test]
    fn a_smooth_corner_has_rhinos_handles() {
        // Rhino 8 (#849): turns of 90, 45 and 135 degrees, offset by 2.
        for (end, want) in [
            ([10.0, 6.0], 3.285_716),
            ([15.0, 5.0], 1.577_518),
            ([5.0, 5.0], 5.158_302),
        ] {
            let bent = polyline(&[[0.0, 0.0], [10.0, 0.0], end], false);
            let made = bent
                .offset_with(UP, 2.0, -1.0, OffsetCorner::Smooth)
                .unwrap();
            let Curve::Compound { segments } = made else {
                panic!("{made:?}");
            };
            assert_eq!(segments.len(), 3);
            near(&segments[1], want);
        }
    }

    #[test]
    fn joined_curves_offset_part_by_part() {
        // Rhino 8 (#849): a line, a quarter arc leaving it smoothly, then a line turning back at a
        // right angle, offset by 1 to each side.
        let (x, y) = ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
        let arc =
            |r: f64, end: Point| Curve::arc([10.0, r, 0.0], [10.0, 0.0, 0.0], end, x, y).unwrap();
        let joined = Curve::compound(vec![
            line([0.0, 0.0], [10.0, 0.0]),
            arc(4.0, [14.0, 4.0, 0.0]),
            line([14.0, 4.0], [0.0, 4.0]),
        ])
        .unwrap();
        let out = |corner| joined.offset_with(UP, 1.0, -1.0, corner).unwrap();
        near(&out(OffsetCorner::Sharp), 33.853_982);
        near(&out(OffsetCorner::Round), 33.424_778);
        let inside = joined.offset_with(UP, 1.0, 1.0, OffsetCorner::Sharp);
        near(&inside.unwrap(), 26.521_305);
        // A line into a half circle: two parts that still meet.
        let hook = Curve::compound(vec![
            line([0.0, 0.0], [10.0, 0.0]),
            arc(5.0, [10.0, 10.0, 0.0]),
        ])
        .unwrap();
        near(
            &hook
                .offset_with(UP, 1.0, -1.0, OffsetCorner::Sharp)
                .unwrap(),
            28.849_556,
        );
    }

    #[test]
    fn an_arc_that_would_vanish_is_refused() {
        let (x, y) = ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
        let joined = Curve::compound(vec![
            line([0.0, 0.0], [10.0, 0.0]),
            Curve::arc([10.0, 2.0, 0.0], [10.0, 0.0, 0.0], [12.0, 2.0, 0.0], x, y).unwrap(),
        ])
        .unwrap();
        assert!(
            joined
                .offset_with(UP, 3.0, 1.0, OffsetCorner::Round)
                .is_err()
        );
    }
}
