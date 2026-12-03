//! Rebuilding a closed curve as Rhino's Rebuild does (#870, measured): a smooth periodic curve on
//! even knots, through the old one at each control point's own place along its length.

use crate::rebuild::{along_length, solve};
use crate::{Curve, KernelError, Point, Spline};

impl Curve {
    /// The closed curve rebuilt with `count` control points of `degree`, smooth all the way
    /// round, starting where the old one does.
    pub(crate) fn rebuilt_closed(&self, count: usize, degree: usize) -> Result<Curve, KernelError> {
        let old = Spline::of(self)?.clamped()?;
        let at_share = along_length(&old, count);
        // One basis function on even knots, over 0 to degree + 1, its middle at half of that.
        let knots: Vec<f64> = (0..=degree + 1).map(|k| k as f64).collect();
        let middle = (degree + 1) as f64 / 2.0;
        let weight = |away: i64| {
            // Nothing outside its own range; `basis` itself holds on past the last knot.
            let at = middle + away as f64;
            if at <= 0.0 || at >= (degree + 1) as f64 {
                0.0
            } else {
                crate::interp::basis(&knots, 0, degree, at)
            }
        };
        let reach = degree as i64;
        let round = |index: i64| index.rem_euclid(count as i64) as usize;
        let mut rows = vec![vec![0.0; count]; count];
        let mut wanted: Vec<Point> = Vec::with_capacity(count);
        for (index, row) in rows.iter_mut().enumerate() {
            for away in -reach..=reach {
                row[round(index as i64 + away)] += weight(away);
            }
            // The curve starts at parameter `degree`, where the first basis functions have begun.
            let share = (index as f64 + middle - degree as f64) / count as f64;
            wanted.push(at_share(share.rem_euclid(1.0)));
        }
        let columns: Vec<Vec<f64>> = (0..3)
            .map(|c| solve(rows.clone(), wanted.iter().map(|w| w[c]).collect()))
            .collect::<Result<_, _>>()?;
        let points = (0..count)
            .map(|i| [columns[0][i], columns[1][i], columns[2][i]])
            .collect();
        Curve::control_point(points, degree, true)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Curve, gap};

    fn rectangle() -> Curve {
        let corners = vec![
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        Curve::polyline(corners, true).unwrap()
    }

    #[test]
    fn closed_curves_rebuild_periodic_as_in_rhino() {
        // Rhino 8, -Rebuild, 3 December 2026 (#870): points, degree and the length it gives.
        let circle = || Curve::circle([0.0; 3], 5.0).unwrap();
        let ellipse = Curve::ellipse([0.0; 3], [4.0, 0.0, 0.0], [0.0, 2.0, 0.0]).unwrap();
        for (curve, count, degree, want, start) in [
            (circle(), 8, 3, 31.396_907, [5.0, 0.0, 0.0]),
            (circle(), 12, 2, 31.407_154, [5.0, 0.0, 0.0]),
            (circle(), 8, 5, 31.415_596, [5.0, 0.0, 0.0]),
            (circle(), 6, 1, 30.0, [5.0, 0.0, 0.0]),
            (ellipse, 8, 3, 19.282_847, [4.0, 0.0, 0.0]),
            (rectangle(), 8, 3, 30.543_648, [0.0; 3]),
        ] {
            let made = curve.rebuilt(count, degree, false).unwrap();
            let got = made.length().unwrap();
            assert!(
                (got - want).abs() < 1e-3,
                "{count} {degree}: {got} for {want}"
            );
            assert!(made.is_closed().unwrap());
            if degree > 2 {
                let at = made.sample().unwrap()[0];
                assert!(gap(at, start) < 1e-3, "{count} {degree}: {at:?}");
            }
        }
    }

    #[test]
    fn open_curves_of_every_kind_rebuild_as_in_rhino() {
        // Rhino 8, -Rebuild with PreserveEndTangents=No (#870).
        let (x, y) = ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]);
        let quarter = Curve::arc([10.0, 4.0, 0.0], [10.0, 0.0, 0.0], [14.0, 4.0, 0.0], x, y);
        let line = Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap();
        let bend = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 6.0, 0.0]];
        let arc = Curve::arc(
            [0.0; 3],
            [5.0, 0.0, 0.0],
            [0.0, 5.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        );
        for (curve, count, want) in [
            (Curve::polyline(bend, false).unwrap(), 6, 15.654_717),
            (
                Curve::compound(vec![line.clone(), quarter.unwrap()]).unwrap(),
                6,
                16.283_668,
            ),
            (arc.clone().unwrap(), 6, 7.853_534),
            (arc.unwrap(), 10, 7.853_96),
        ] {
            let made = curve.rebuilt(count, 3, false).unwrap();
            let got = made.length().unwrap();
            assert!((got - want).abs() < 1e-3, "{count}: {got} for {want}");
        }
        let points = line.rebuilt(5, 2, false).unwrap().control_points().unwrap();
        for (got, want) in points.iter().zip([0.0, 1.66667, 5.0, 8.33333, 10.0]) {
            assert!((got[0] - want).abs() < 1e-4, "{points:?}");
        }
    }
}
