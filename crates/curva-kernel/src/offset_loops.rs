//! Rhino's `Trim` for an open curve (#514, measured in Rhino 8): where the offset of an open curve
//! crosses itself, the loop between the two crossings is taken away, and the copy runs on from the
//! first crossing to the second. Rhino trims a closed curve that crosses itself depending on where
//! it starts; Curva does not do that yet, so a closed curve is returned as it is.

use crate::offset::too_far;
use crate::offset_parts::MEETS;
use crate::{Curve, KernelError, Point, dot, gap, sub};

/// How far along a segment a crossing may be from its ends and still count, as a fraction of it.
const INSIDE: f64 = 1e-9;

impl Curve {
    /// The curve with the loop taken away at each place an open curve crosses itself, as Rhino's
    /// `Trim` takes them away. A curve that does not cross itself, and a closed curve, is returned
    /// as it is.
    pub fn without_loops(&self) -> Result<Self, KernelError> {
        if self.is_closed()? {
            return Ok(self.clone());
        }
        let path = self.sample()?;
        let Some((first, rest)) = path.split_first() else {
            return Ok(self.clone());
        };
        let mut out = vec![*first];
        let mut cut = false;
        for &to in rest {
            let mut from = *out.last().unwrap_or(first);
            while let Some((at, meets)) = first_crossing(&out, from, to) {
                out.truncate(at + 1);
                out.push(meets);
                cut = true;
                from = meets;
            }
            out.push(to);
        }
        if !cut {
            return Ok(self.clone());
        }
        out.dedup_by(|a, b| gap(*a, *b) <= MEETS);
        if out.len() < 2 {
            return Err(too_far());
        }
        if out.len() == 2 {
            Curve::line(out[0], out[1])
        } else {
            Curve::polyline(out, false)
        }
    }
}

/// The first place the segment from `from` to `to` crosses a segment of `out` other than the one
/// it starts from: the index of that segment, and the crossing.
fn first_crossing(out: &[Point], from: Point, to: Point) -> Option<(usize, Point)> {
    let mut first: Option<(f64, usize, Point)> = None;
    for at in 0..out.len().saturating_sub(2) {
        let Some((along, meets)) = crossing((out[at], out[at + 1]), (from, to)) else {
            continue;
        };
        if first.is_none_or(|(best, _, _)| along < best) {
            first = Some((along, at, meets));
        }
    }
    first.map(|(_, at, meets)| (at, meets))
}

/// Where segment `a` crosses segment `b`, strictly inside both: the place along `b`, and the point.
fn crossing(a: (Point, Point), b: (Point, Point)) -> Option<(f64, Point)> {
    let (u, v, w) = (sub(a.1, a.0), sub(b.1, b.0), sub(a.0, b.0));
    let (uu, uv, vv) = (dot(u, u), dot(u, v), dot(v, v));
    let (uw, vw) = (dot(u, w), dot(v, w));
    let denom = uu * vv - uv * uv;
    if denom <= 1e-12 * uu * vv {
        return None;
    }
    let along_a = (uv * vw - vv * uw) / denom;
    let along_b = (uu * vw - uv * uw) / denom;
    let inside = |t: f64| t > INSIDE && t < 1.0 - INSIDE;
    if !inside(along_a) || !inside(along_b) {
        return None;
    }
    let p: Point = std::array::from_fn(|k| a.0[k] + along_a * u[k]);
    let q: Point = std::array::from_fn(|k| b.0[k] + along_b * v[k]);
    (gap(p, q) <= MEETS).then_some((along_b, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OffsetCorner;

    const UP: Point = [0.0, 0.0, 1.0];

    /// The bow of Rhino 8's measurements (#514): an open curve that crosses itself at (5, 5).
    fn bow() -> Curve {
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        Curve::polyline(points, false).unwrap()
    }

    fn assert_path(curve: &Curve, want: &[[f64; 3]]) {
        let got = curve.sample().unwrap();
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!(gap(*g, *w) < 1e-6, "{got:?}");
        }
    }

    /// Rhino 8 (#514): the bow offset 2 to the right of (5, 3) has a loop at its far corner, which
    /// Trim takes away, leaving 18.1421.
    #[test]
    fn the_loop_of_an_offset_that_crosses_itself_is_taken_away() {
        let raw = bow()
            .offset_pieces(UP, 2.0, -1.0, OffsetCorner::Sharp)
            .unwrap()
            .remove(0);
        assert_eq!(raw.sample().unwrap().len(), 4);
        let trimmed = raw.without_loops().unwrap();
        assert_eq!(trimmed.sample().unwrap().len(), 3);
        let want = 10.0 * 2f64.sqrt() + 4.0;
        let got = trimmed.length().unwrap();
        assert!((got - want).abs() < 1e-5, "{got}");
    }

    /// The loop the bow makes with itself, at (5, 5), is taken away: the two arms meet there.
    #[test]
    fn a_loop_the_curve_makes_with_itself_is_taken_away() {
        let trimmed = bow().without_loops().unwrap();
        assert_path(
            &trimmed,
            &[[0.0, 0.0, 0.0], [5.0, 5.0, 0.0], [0.0, 10.0, 0.0]],
        );
    }

    /// An open curve that does not cross itself is returned as it was, kind and all.
    #[test]
    fn a_curve_that_does_not_cross_itself_is_as_it_was() {
        let arc = Curve::arc(
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .unwrap();
        assert!(matches!(arc.without_loops().unwrap(), Curve::Arc { .. }));
        let zigzag = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 5.0, 0.0],
                [0.0, 5.0, 0.0],
            ],
            false,
        )
        .unwrap();
        let kept = zigzag.without_loops().unwrap();
        assert!(matches!(kept, Curve::Polyline { closed: false, .. }));
        assert_path(&kept, &zigzag.sample().unwrap());
    }

    /// A closed curve is not trimmed, however it crosses itself (Rhino trims it by its start).
    #[test]
    fn a_closed_curve_is_not_trimmed() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [10.0, 0.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let bowtie = Curve::polyline(points, true).unwrap();
        let kept = bowtie.without_loops().unwrap();
        assert!(matches!(kept, Curve::Polyline { closed: true, .. }));
        assert_path(&kept, &bowtie.sample().unwrap());
    }
}
