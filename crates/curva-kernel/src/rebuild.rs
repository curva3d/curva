//! Rebuilding a curve as Rhino's Rebuild does (#716, measured): a new curve of a chosen degree and
//! number of control points, on uniform knots, fitted to the old one by least squares, its ends
//! where the old one's are and leaving along the old one's end tangents.

use crate::{Curve, KernelError, Point, Spline, unit};

fn bad(why: &str) -> KernelError {
    KernelError(why.to_owned())
}

/// How many places along the old curve the new one is fitted to, for each new control point.
const SAMPLES_PER_POINT: usize = 400;

impl Curve {
    /// The curve with the inner knot `u` taken out, as Rhino's RemoveKnot does it (#736): one control
    /// point fewer, the ends kept, the others fitted to the old curve by least squares over the
    /// same parameters.
    pub fn without_knot(&self, u: f64) -> Result<Curve, KernelError> {
        let old = Spline::of(self)?.clamped()?;
        let degree = old.degree;
        let mut knots = old.knots.clone();
        let at = knots
            .iter()
            .position(|k| (*k - u).abs() < 1e-12)
            .ok_or_else(|| bad("the curve has no such knot"))?;
        knots.remove(at);
        let count = old.points.len() - 1;
        if count < degree + 1 {
            return Err(bad("the curve has too few control points to lose a knot"));
        }
        let (s0, s1) = old.domain();
        let (start, end) = (old.point(s0), old.point(s1));
        let inner = count - 2;
        let mut normal = vec![vec![0.0; inner]; inner];
        let mut right = vec![[0.0; 3]; inner];
        // The old curve hit at each free control point's own place (its Greville abscissa).
        for i in 1..count - 1 {
            let t = knots[i + 1..=i + degree].iter().sum::<f64>() / degree as f64;
            let target = old.point(t);
            let n: Vec<f64> = (0..count)
                .map(|i| crate::interp::basis(&knots, i, degree, t))
                .collect();
            let want: Point =
                std::array::from_fn(|c| target[c] - n[0] * start[c] - n[count - 1] * end[c]);
            for a in 0..inner {
                if n[a + 1] == 0.0 {
                    continue;
                }
                for c in 0..3 {
                    right[a][c] += n[a + 1] * want[c];
                }
                for b in 0..inner {
                    normal[a][b] += n[a + 1] * n[b + 1];
                }
            }
        }
        let mut points = vec![start];
        let columns: Vec<Vec<f64>> = (0..3)
            .map(|c| solve(normal.clone(), right.iter().map(|r| r[c]).collect()))
            .collect::<Result<_, _>>()?;
        points.extend((0..inner).map(|i| [columns[0][i], columns[1][i], columns[2][i]]));
        points.push(end);
        Curve::nurbs(degree, knots, points, Vec::new())
    }

    /// The curve rebuilt with `count` control points of `degree`, as Rhino rebuilds it; a closed
    /// one smooth all the way round (#870). An open one
    /// (#716, #858, measured): uniform knots, the same ends, and through the old curve at each
    /// inner control point's own place along its length. With `keep_tangents` (Rhino's
    /// `PreserveEndTangents`) the second and second-last points are then moved square onto the
    /// old curve's end tangents; the others stay. The degree needs at least one point more than
    /// itself.
    pub fn rebuilt(
        &self,
        count: usize,
        degree: usize,
        keep_tangents: bool,
    ) -> Result<Curve, KernelError> {
        let degree = degree.max(1);
        if count <= degree {
            return Err(bad(
                "a rebuilt curve needs more control points than its degree",
            ));
        }
        if !matches!(self, Curve::Point { .. }) && self.is_closed()? {
            return self.rebuilt_closed(count, degree);
        }
        let old = Spline::of(self)?.clamped()?;
        let (s0, s1) = old.domain();
        let spans = count - degree;
        // Uniform knots over 0..spans, clamped at both ends, as Rhino lists them.
        let mut knots = vec![0.0; degree + 1];
        knots.extend((1..spans).map(|k| k as f64));
        knots.extend(vec![spans as f64; degree + 1]);
        let (start, end) = (old.point(s0), old.point(s1));
        let mut rows = Vec::with_capacity(count - 2);
        let mut wanted = Vec::with_capacity(count - 2);
        for (u, target) in points_to_fit(&old, &knots, count, degree) {
            let n: Vec<f64> = (0..count)
                .map(|i| crate::interp::basis(&knots, i, degree, u))
                .collect();
            let want: Point =
                std::array::from_fn(|c| target[c] - n[0] * start[c] - n[count - 1] * end[c]);
            wanted.push(want);
            rows.push(n[1..count - 1].to_vec());
        }
        let columns: Vec<Vec<f64>> = (0..3)
            .map(|c| solve(rows.clone(), wanted.iter().map(|w| w[c]).collect()))
            .collect::<Result<_, _>>()?;
        let mut points = vec![start];
        points.extend((0..count - 2).map(|i| [columns[0][i], columns[1][i], columns[2][i]]));
        points.push(end);
        if keep_tangents && count > 3 {
            for (at, from, along) in [(1, start, s0), (count - 2, end, s1)] {
                let t = unit(old.derivative(along))
                    .ok_or_else(|| bad("the curve has no direction at its end"))?;
                let reach = crate::dot(crate::sub(points[at], from), t);
                points[at] = plus(from, t, reach);
            }
        }
        Curve::nurbs(degree, knots, points, Vec::new())
    }
}

/// The places a rebuilt curve passes through, with its parameters there: at each inner control
/// point's own place (its Greville abscissa), found along the old curve's length, as Rhino's
/// Rebuild runs the new curve's parameter along the old one's length.
fn points_to_fit(old: &Spline, knots: &[f64], count: usize, degree: usize) -> Vec<(f64, Point)> {
    let spans = (count - degree) as f64;
    let at_length = along_length(old, count);
    (1..count - 1)
        .map(|i| {
            let u = knots[i + 1..=i + degree].iter().sum::<f64>() / degree as f64;
            (u, at_length(u / spans))
        })
        .collect()
}

/// The place a share of the way along the curve's length, measured finely enough for a rebuild
/// with `count` points.
pub(crate) fn along_length(old: &Spline, count: usize) -> impl Fn(f64) -> Point {
    let (s0, s1) = old.domain();
    let samples = SAMPLES_PER_POINT * count;
    let dense: Vec<Point> = (0..=samples)
        .map(|k| old.point(s0 + (s1 - s0) * k as f64 / samples as f64))
        .collect();
    let mut along = vec![0.0];
    for pair in dense.windows(2) {
        along.push(along[along.len() - 1] + crate::gap(pair[0], pair[1]));
    }
    let length = along[samples].max(1e-12);
    move |share: f64| -> Point {
        let want = share * length;
        let k = along.partition_point(|s| *s < want).clamp(1, samples);
        let (a, b) = (along[k - 1], along[k]);
        let w = if b > a { (want - a) / (b - a) } else { 0.0 };
        std::array::from_fn(|c| dense[k - 1][c] * (1.0 - w) + dense[k][c] * w)
    }
}

fn plus(p: Point, d: Point, by: f64) -> Point {
    std::array::from_fn(|i| p[i] + d[i] * by)
}

/// Solves `a · x = b` by elimination with pivoting.
pub(crate) fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>, KernelError> {
    let n = a.len();
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|x, y| a[*x][column].abs().total_cmp(&a[*y][column].abs()))
            .ok_or_else(|| bad("nothing to fit"))?;
        if a[pivot][column].abs() < 1e-300 {
            return Err(bad("the curve cannot be fitted"));
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        let (lead, lead_b) = (a[column].clone(), b[column]);
        for row in (0..n).filter(|row| *row != column) {
            let factor = a[row][column] / lead[column];
            if factor == 0.0 {
                continue;
            }
            for (value, from) in a[row].iter_mut().zip(&lead).skip(column) {
                *value -= factor * from;
            }
            b[row] -= factor * lead_b;
        }
    }
    Ok((0..n).map(|row| b[row] / a[row][row]).collect())
}

#[cfg(test)]
mod tests {
    use crate::Curve;

    #[test]
    fn rebuilding_gives_rhinos_curve() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [10.0, 0.0, 0.0],
            [15.0, 5.0, 0.0],
            [20.0, 0.0, 0.0],
        ];
        let curve = Curve::control_point(points, 3, false).unwrap();
        let rebuilt = curve.rebuilt(10, 3, true).unwrap();
        let control = rebuilt.control_points().unwrap();
        // Rhino 8's Rebuild(10, 3, preserve tangents).
        let rhino = [
            [0.74374, 0.74374],
            [2.312562, 2.116629],
            [5.318602, 3.466423],
        ];
        for (got, want) in control[1..4].iter().zip(rhino) {
            assert!(
                (got[0] - want[0]).abs() < 2e-5 && (got[1] - want[1]).abs() < 2e-5,
                "{control:?}"
            );
        }
        assert!((rebuilt.length().unwrap() - 21.97868).abs() < 1e-5);
    }

    /// Rhino's `CreateInterpolatedCurve` through 0,0 / 10,5 / 20,-3 / 30,4 / 40,0 (#858).
    fn interpolated_in_rhino() -> Curve {
        let points = vec![
            [0.0, 0.0, 0.0],
            [2.635_953_193, 2.634_509_376, 0.0],
            [10.303_340_683, 10.052_020_305, 0.0],
            [19.984_377_82, -9.133_835_133, 0.0],
            [29.759_148_038, 8.483_320_226, 0.0],
            [37.239_069_366, 2.294_809_561, 0.0],
            [40.0, 0.0, 0.0],
        ];
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 4.0, 4.0];
        Curve::nurbs(3, knots, points, Vec::new()).unwrap()
    }

    #[test]
    fn every_degree_gives_rhinos_control_points_with_and_without_end_tangents() {
        // Rhino 8's -Rebuild, 2 December 2026 (#858): degree, whether the end tangents are kept,
        // and the control points between the ends.
        let rhino: [(usize, bool, &[[f64; 2]]); 6] = [
            (
                3,
                false,
                &[
                    [3.48681, 5.89586],
                    [14.37829, 1.8625],
                    [25.24056, -1.19371],
                    [36.05241, 5.88862],
                ],
            ),
            (
                3,
                true,
                &[
                    [4.69229, 4.68972],
                    [14.37829, 1.8625],
                    [25.24056, -1.19371],
                    [34.77064, 4.3465],
                ],
            ),
            (
                5,
                false,
                &[
                    [1.77091, 1.23033],
                    [9.30305, 12.0019],
                    [13.31688, -3.99425],
                    [26.23889, -10.42216],
                    [29.96387, 12.1944],
                    [38.06498, 0.88775],
                ],
            ),
            (
                5,
                true,
                &[
                    [1.50111, 1.50028],
                    [9.30305, 12.0019],
                    [13.31688, -3.99425],
                    [26.23889, -10.42216],
                    [29.96387, 12.1944],
                    [38.4192, 1.31392],
                ],
            ),
            (
                2,
                false,
                &[
                    [6.33896, 9.14423],
                    [19.40013, -6.74515],
                    [33.17895, 8.04792],
                ],
            ),
            (
                2,
                true,
                &[
                    [7.74333, 7.73909],
                    [19.40013, -6.74515],
                    [32.00977, 6.64126],
                ],
            ),
        ];
        for (degree, keep, want) in rhino {
            let made = interpolated_in_rhino()
                .rebuilt(want.len() + 2, degree, keep)
                .unwrap();
            let control = made.control_points().unwrap();
            assert_eq!(control.len(), want.len() + 2);
            for (got, want) in control[1..].iter().zip(want) {
                assert!(
                    (got[0] - want[0]).abs() < 5e-5 && (got[1] - want[1]).abs() < 5e-5,
                    "degree {degree}, tangents {keep}: {control:?}"
                );
            }
        }
    }

    #[test]
    fn the_fewest_points_are_one_more_than_the_degree() {
        // Rhino 8: 4 points at degree 3 and 6 at degree 5 are the fewest; it refuses a smaller
        // PointCount and keeps the one it had (#858).
        for (degree, length) in [(3, 40.41862), (5, 49.45001)] {
            let curve = interpolated_in_rhino();
            let made = curve.rebuilt(degree + 1, degree, false).unwrap();
            let got = made.length().unwrap();
            assert!((got - length).abs() < 1e-4, "{degree}: {got}");
            assert!(curve.rebuilt(degree, degree, false).is_err());
        }
    }
}
