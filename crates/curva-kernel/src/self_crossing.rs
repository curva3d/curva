//! Whether a curve crosses itself, as Rhino 8's SelSelfIntersectingCrv finds such curves (#851,
//! measured 5 December 2026): where it crosses or touches itself, or passes within the model's
//! tolerance of itself, but not where its parts join, nor at a closed curve's seam. The curve's
//! straight and curved parts are tried against each other, as an offset's are. A smooth part that
//! turns far enough to loop back on itself is first cut into pieces that each turn less than half
//! a turn: a piece that turns less cannot cross itself, as a loop turns at least half a turn
//! besides the corner where it closes.

use crate::offset_crossings::parts_cross;
use crate::offset_parts::singles;
use crate::{Curve, KernelError, Point, dot, sub, unit};
use std::f64::consts::PI;

/// How far a piece may turn. Below half a turn, with room for the pieces either side of a closed
/// curve's seam, which become one.
const TURN: f64 = PI / 3.0;

/// The point on `part` halfway along the chord from `a` to `b`. Cuts fall between the points
/// sampled, so that none falls where the part crosses itself at a point it passes through.
fn between(part: &Curve, a: Point, b: Point) -> Result<Point, KernelError> {
    part.closest_point(std::array::from_fn(|k| (a[k] + b[k]) / 2.0))
}

/// `part` cut into pieces each turning less than [`TURN`], or round a single sharp corner. A
/// straight part, an arc or a circle is one such piece already.
fn pieces(part: Curve) -> Result<Vec<Curve>, KernelError> {
    if matches!(
        part,
        Curve::Point { .. } | Curve::Line { .. } | Curve::Circle { .. } | Curve::Arc { .. }
    ) {
        return Ok(vec![part]);
    }
    let path = part.sample()?;
    let mut cuts = Vec::new();
    let mut turned = 0.0;
    for corner in path.windows(3) {
        let (Some(into), Some(out)) = (
            unit(sub(corner[1], corner[0])),
            unit(sub(corner[2], corner[1])),
        ) else {
            continue;
        };
        let turn = dot(into, out).clamp(-1.0, 1.0).acos();
        // A corner that would take the piece past the limit starts a piece of its own.
        if turned > 0.0 && turned + turn >= TURN {
            cuts.push(between(&part, corner[0], corner[1])?);
            turned = 0.0;
        }
        turned += turn;
        if turned >= TURN {
            cuts.push(between(&part, corner[1], corner[2])?);
            turned = 0.0;
        }
    }
    if cuts.is_empty() {
        return Ok(vec![part]);
    }
    part.cut_at(&cuts)
}

impl Curve {
    /// Whether the curve crosses, touches or passes within `tolerance` of itself anywhere but
    /// where its parts join, as Rhino 8's SelSelfIntersectingCrv finds (#851): a figure of eight
    /// does; a closed curve does not at its seam.
    pub fn crosses_itself(&self, tolerance: f64) -> Result<bool, KernelError> {
        if matches!(self, Self::Point { .. }) {
            return Ok(false);
        }
        let mut parts = Vec::new();
        for single in singles(self)? {
            parts.extend(pieces(single)?);
        }
        parts_cross(parts, tolerance)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Curve, Point};

    /// The tolerance of Rhino's metres template, as measured.
    const TOLERANCE: f64 = 0.001;

    /// Rhino 8's figure of eight, an interpolated curve through these points (#851).
    fn eight() -> Curve {
        let points = [
            [25.0, 10.0],
            [26.0, 11.0],
            [27.0, 10.0],
            [28.0, 9.0],
            [29.0, 10.0],
            [28.0, 11.0],
            [27.0, 10.0],
            [26.0, 9.0],
            [25.0, 10.0],
        ];
        Curve::interpolated(points.iter().map(|[x, y]| [*x, *y, 0.0]).collect(), false).unwrap()
    }

    fn open(points: &[Point]) -> Curve {
        Curve::polyline(points.to_vec(), false).unwrap()
    }

    fn crosses(curve: &Curve) -> bool {
        curve.crosses_itself(TOLERANCE).unwrap()
    }

    #[test]
    fn a_smooth_figure_of_eight_crosses_itself_as_in_rhino() {
        assert!(crosses(&eight()));
    }

    /// Rhino 8's answers of 5 December 2026 at a tolerance of 0.001 (#851): polylines crossing
    /// themselves, open or closed; passing 0.0005 above themselves, or ending 0.0005 short of
    /// themselves, which is within the tolerance; 0.002 off, which is not; and a corner landing on
    /// an earlier side.
    #[test]
    fn polylines_cross_themselves_within_the_tolerance_as_in_rhino() {
        for (name, points, rhino) in [
            (
                "bow",
                vec![
                    [0.0, 30.0, 0.0],
                    [2.0, 32.0, 0.0],
                    [2.0, 30.0, 0.0],
                    [0.0, 32.0, 0.0],
                ],
                true,
            ),
            (
                "bow_closed",
                vec![
                    [4.0, 30.0, 0.0],
                    [6.0, 32.0, 0.0],
                    [6.0, 30.0, 0.0],
                    [4.0, 32.0, 0.0],
                    [4.0, 30.0, 0.0],
                ],
                true,
            ),
            (
                "near_in",
                vec![
                    [8.0, 30.0, 0.0],
                    [10.0, 32.0, 0.0],
                    [10.0, 30.0, 0.0005],
                    [8.0, 32.0, 0.0005],
                ],
                true,
            ),
            (
                "near_out",
                vec![
                    [12.0, 30.0, 0.0],
                    [14.0, 32.0, 0.0],
                    [14.0, 30.0, 0.002],
                    [12.0, 32.0, 0.002],
                ],
                false,
            ),
            (
                "touch",
                vec![
                    [16.0, 30.0, 0.0],
                    [18.0, 30.0, 0.0],
                    [18.0, 31.0, 0.0],
                    [17.0, 31.0, 0.0],
                    [17.0, 30.0, 0.0],
                ],
                true,
            ),
            (
                "gap_out",
                vec![
                    [20.0, 30.0, 0.0],
                    [22.0, 30.0, 0.0],
                    [22.0, 31.0, 0.0],
                    [21.0, 31.0, 0.0],
                    [21.0, 30.002, 0.0],
                ],
                false,
            ),
            (
                "gap_in",
                vec![
                    [24.0, 30.0, 0.0],
                    [26.0, 30.0, 0.0],
                    [26.0, 31.0, 0.0],
                    [25.0, 31.0, 0.0],
                    [25.0, 30.0005, 0.0],
                ],
                true,
            ),
        ] {
            assert_eq!(crosses(&open(&points)), rhino, "{name}");
        }
    }

    #[test]
    fn closed_curves_do_not_cross_themselves_at_their_seams() {
        let corners = [
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [2.0, 2.0, 0.0],
            [0.0, 2.0, 0.0],
        ];
        assert!(!crosses(&Curve::polyline(corners.to_vec(), true).unwrap()));
        assert!(!crosses(&Curve::circle([13.0, 11.0, 0.0], 1.0).unwrap()));
        assert!(!crosses(
            &Curve::interpolated(corners.to_vec(), true).unwrap()
        ));
    }

    /// Smooth curves that turn a long way without crossing: a wave, and a spiral of two turns.
    #[test]
    fn curves_turning_far_without_crossing_do_not() {
        let wave = Curve::interpolated(
            (0..12)
                .map(|i| [f64::from(i), if i % 2 == 0 { 0.0 } else { 1.0 }, 0.0])
                .collect(),
            false,
        )
        .unwrap();
        assert!(!crosses(&wave));
        let spiral = Curve::interpolated(
            (0..33)
                .map(|i| {
                    let angle = f64::from(i) * std::f64::consts::PI / 8.0;
                    let radius = 1.0 + f64::from(i) * 0.1;
                    [radius * angle.cos(), radius * angle.sin(), 0.0]
                })
                .collect(),
            false,
        )
        .unwrap();
        assert!(!crosses(&spiral));
    }
}
