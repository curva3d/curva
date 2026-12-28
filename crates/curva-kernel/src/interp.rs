//! Cubic curves through points as Rhino 8's `InterpCrv` makes them (#669, measured): the
//! parameter runs along the summed chord lengths, a knot sits at every point, and each end leaves
//! in the direction of the parabola through its first three points (Bessel's end tangent) at a
//! speed of exactly 1 in that parameter. Two extra control points come from those ends. A closed
//! one is smooth all the way round instead, with a control point for each point (#906, measured).

use crate::measure::clamp_span;
use crate::{KernelError, Point, gap};

/// A direction as a unit vector; an error when it is zero or not finite.
fn unit(d: Point) -> Result<Point, KernelError> {
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if !length.is_finite() || length <= 0.0 {
        return Err(bad("a tangent needs a direction"));
    }
    Ok(d.map(|v| v / length))
}

fn bad(why: &str) -> KernelError {
    KernelError(why.to_owned())
}

/// The cubic B-spline basis function `i` on `knots` at `t` (Cox–de Boor); at the last knot the
/// last function is 1.
pub(crate) fn basis(knots: &[f64], i: usize, degree: usize, t: f64) -> f64 {
    if degree == 0 {
        let (a, b) = (knots[i], knots[i + 1]);
        let last = knots[knots.len() - 1];
        return f64::from(u8::from(
            (a <= t && t < b) || (t >= last && b >= last && a < b),
        ));
    }
    let mut value = 0.0;
    let left = knots[i + degree] - knots[i];
    if left > 0.0 {
        value += (t - knots[i]) / left * basis(knots, i, degree - 1, t);
    }
    let right = knots[i + degree + 1] - knots[i + 1];
    if right > 0.0 {
        value += (knots[i + degree + 1] - t) / right * basis(knots, i + 1, degree - 1, t);
    }
    value
}

/// Solves `a · x = b` for each of the three coordinates, by elimination with pivoting, then back
/// substitution. Only the rows below each pivot are cleared, so the band of a spline's matrix
/// stays sparse: a clear-all (Gauss-Jordan) pass filled it in and took cubic time.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<Point>) -> Result<Vec<Point>, KernelError> {
    let n = a.len();
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|x, y| a[*x][column].abs().total_cmp(&a[*y][column].abs()))
            .ok_or_else(|| bad("no points to pass through"))?;
        if a[pivot][column].abs() < 1e-300 {
            return Err(bad("the points cannot be passed through"));
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        let (lead, lead_b) = (a[column].clone(), b[column]);
        for row in column + 1..n {
            let factor = a[row][column] / lead[column];
            if factor == 0.0 {
                continue;
            }
            for (value, from) in a[row].iter_mut().zip(&lead).skip(column) {
                *value -= factor * from;
            }
            for (value, from) in b[row].iter_mut().zip(lead_b) {
                *value -= factor * from;
            }
        }
    }
    let mut x: Vec<Point> = vec![[0.0; 3]; n];
    for row in (0..n).rev() {
        let mut rest = b[row];
        for (later, value) in a[row].iter().enumerate().skip(row + 1) {
            if *value != 0.0 {
                for (k, out) in rest.iter_mut().enumerate() {
                    *out -= value * x[later][k];
                }
            }
        }
        x[row] = rest.map(|v| v / a[row][row]);
    }
    Ok(x)
}

/// Bessel's tangent at the start of `q` (parameters `t`): the derivative there of the parabola
/// through the first three points, made of length 1.
fn bessel(q: [Point; 3], t: [f64; 3]) -> Result<Point, KernelError> {
    let (h0, h1) = (t[1] - t[0], t[2] - t[1]);
    let share = h0 / (h0 + h1);
    let d: Point = std::array::from_fn(|i| {
        let first = (q[1][i] - q[0][i]) / h0;
        let second = (q[2][i] - q[1][i]) / h1;
        (1.0 + share) * first - share * second
    });
    crate::unit(d).ok_or_else(|| bad("the curve's end has no direction"))
}

/// The knots and control points, clamped at the seam, of Rhino's closed cubic curve through `q`:
/// three or more points, none repeated one after the other, the last joined back to the first.
pub(crate) fn through_closed(q: &[Point]) -> Result<(Vec<f64>, Vec<Point>), KernelError> {
    let n = q.len();
    if n < 3 {
        return Err(bad("a closed curve through points needs three of them"));
    }
    let mut t = vec![0.0];
    for k in 0..n {
        let chord = gap(q[(k + 1) % n], q[k]);
        if chord <= 0.0 {
            return Err(bad("two points in a row are the same"));
        }
        t.push(t[k] + chord);
    }
    let turn = t[n];
    // The knots going round, three more at each end, one control point to each span.
    let knot = |k: i64| {
        let count = n as i64;
        t[k.rem_euclid(count) as usize] + k.div_euclid(count) as f64 * turn
    };
    let knots: Vec<f64> = (-3..=n as i64 + 3).map(knot).collect();
    let mut a = vec![vec![0.0; n]; n];
    for (row, at) in a.iter_mut().zip(&t) {
        for i in 0..n + 3 {
            row[i % n] += basis(&knots, i, 3, *at);
        }
    }
    let mut control = solve(a, q.to_vec())?;
    control.extend_from_within(..3);
    let (knots, control) = clamp_span(3, knots, control, 0.0, turn);
    Ok((knots.iter().map(|k| k * turn).collect(), control))
}

/// The knots (clamped, of degree 3) and control points of Rhino's cubic curve through `q`, three
/// or more points, none repeated one after the other.
pub(crate) fn through(q: &[Point]) -> Result<(Vec<f64>, Vec<Point>), KernelError> {
    through_with(q, None, None)
}

/// The same curve with each end's direction given (Rhino's StartTangent and EndTangent): the
/// direction of travel there, of any length. An end without one keeps Bessel's tangent.
pub(crate) fn through_with(
    q: &[Point],
    start_dir: Option<Point>,
    end_dir: Option<Point>,
) -> Result<(Vec<f64>, Vec<Point>), KernelError> {
    let n = q.len();
    if n < 3 {
        return Err(bad("a curve through points needs three of them"));
    }
    let mut t = vec![0.0];
    for k in 1..n {
        let chord = gap(q[k], q[k - 1]);
        if chord <= 0.0 {
            return Err(bad("two points in a row are the same"));
        }
        t.push(t[k - 1] + chord);
    }
    let (start, end) = (t[0], t[n - 1]);
    let mut knots = vec![start; 4];
    knots.extend(&t[1..n - 1]);
    knots.extend([end; 4]);
    let count = n + 2;
    let begin = match start_dir {
        Some(d) => unit(d)?,
        None => bessel([q[0], q[1], q[2]], [t[0], t[1], t[2]])?,
    };
    let finish = match end_dir {
        Some(d) => unit(d)?,
        None => bessel(
            [q[n - 1], q[n - 2], q[n - 3]],
            [-t[n - 1], -t[n - 2], -t[n - 3]],
        )?
        .map(|v| -v),
    };
    let mut a: Vec<Vec<f64>> = Vec::with_capacity(count);
    let mut b: Vec<Point> = Vec::with_capacity(count);
    for (k, at) in t.iter().enumerate() {
        a.push((0..count).map(|i| basis(&knots, i, 3, *at)).collect());
        b.push(q[k]);
    }
    // A clamped cubic leaves its start at 3 (P1 − P0) / (k4 − k0); that is the unit tangent.
    let mut row = vec![0.0; count];
    row[0] = -1.0;
    row[1] = 1.0;
    a.push(row);
    b.push(begin.map(|v| v * (knots[4] - start) / 3.0));
    let mut row = vec![0.0; count];
    row[count - 2] = -1.0;
    row[count - 1] = 1.0;
    a.push(row);
    b.push(finish.map(|v| v * (end - knots[knots.len() - 5]) / 3.0));
    Ok((knots, solve(a, b)?))
}

#[cfg(test)]
mod tests {
    use crate::Curve;

    fn length(points: &[crate::Point]) -> f64 {
        let (knots, control) = super::through(points).unwrap();
        Curve::nurbs(3, knots, control, Vec::new())
            .unwrap()
            .length()
            .unwrap()
    }

    /// Rhino 8, `InterpCrv 0,0 10,0 12,6 5,9 -2,5 Close`, 3 December 2026 (#906).
    #[test]
    fn a_closed_curve_is_rhinos_and_the_same_run_either_way() {
        let points = vec![
            [0.0; 3],
            [10.0, 0.0, 0.0],
            [12.0, 6.0, 0.0],
            [5.0, 9.0, 0.0],
            [-2.0, 5.0, 0.0],
        ];
        let curve = Curve::interpolated(points.clone(), true).unwrap();
        let length = curve.length().unwrap();
        assert!((length - 39.887_25).abs() < 1e-4, "{length}");
        // Reversed, every point along it lies on the curve as it was.
        for point in curve.reversed().divided(37).unwrap() {
            let off = crate::gap(curve.closest_point(point).unwrap(), point);
            assert!(off < 1e-9, "{point:?} is {off} off");
        }
        let path = curve.sample().unwrap();
        let way = crate::unit(crate::sub(path[1], path[0])).unwrap();
        assert!((way[0] - 0.7338).abs() < 0.05 && (way[1] + 0.6793).abs() < 0.05);
        for point in &points {
            let near = curve.closest_point(*point).unwrap();
            assert!(crate::gap(near, *point) < 1e-9, "{near:?} for {point:?}");
        }
        // Rhino's points, clamped at the seam as Curva keeps them: those away from it are alike.
        let (knots, control) = super::through_closed(&points).unwrap();
        assert_eq!((knots.len(), control.len()), (12, 8));
        for (index, want) in [(3, [13.7989, 7.3465]), (4, [4.7849, 10.1921])] {
            let got = control[index];
            assert!(
                (got[0] - want[0]).abs() < 1e-3 && (got[1] - want[1]).abs() < 1e-3,
                "{control:?}"
            );
        }
        assert!((knots[4] - 10.0).abs() < 1e-9 && (knots[11] - 37.3878).abs() < 1e-3);
    }

    #[test]
    fn the_curve_is_rhinos_as_measured() {
        let even = [
            [0.0, 0.0, 0.0],
            [5.0, 5.0, 0.0],
            [10.0, 0.0, 0.0],
            [15.0, 5.0, 0.0],
        ];
        let uneven = [
            [0.0, 0.0, 0.0],
            [2.0, 1.0, 0.0],
            [10.0, 0.0, 0.0],
            [11.0, 4.0, 0.0],
        ];
        assert!((length(&even) - 22.091_093_224_525_178).abs() < 1e-6);
        assert!((length(&uneven) - 14.766_027_595_037_59).abs() < 1e-6);
        let (_, control) = super::through(&uneven).unwrap();
        let rhino = [0.623_734_835_881_703_5, 0.408_056_871_113_794_5];
        assert!((control[1][0] - rhino[0]).abs() < 1e-9 && (control[1][1] - rhino[1]).abs() < 1e-9);
    }
}

#[cfg(test)]
mod tangent_tests {
    use super::*;

    fn direction(a: Point, b: Point) -> Point {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        d.map(|v| v / length)
    }

    fn close(a: Point, b: Point) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn a_given_start_direction_is_the_curve_s_direction_there() {
        let q = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0]];
        let (_, c) = through_with(&q, Some([0.0, 5.0, 0.0]), None).expect("curve");
        assert!(close(direction(c[0], c[1]), [0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_given_end_direction_is_the_curve_s_direction_there() {
        let q = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0]];
        let (_, c) = through_with(&q, None, Some([0.0, -3.0, 0.0])).expect("curve");
        let n = c.len();
        assert!(close(direction(c[n - 2], c[n - 1]), [0.0, -1.0, 0.0]));
    }

    #[test]
    fn without_directions_the_curve_is_the_same_as_before() {
        let q = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0]];
        assert_eq!(
            through(&q).expect("a"),
            through_with(&q, None, None).expect("b")
        );
    }

    #[test]
    fn a_zero_direction_is_refused() {
        let q = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0]];
        assert!(through_with(&q, Some([0.0, 0.0, 0.0]), None).is_err());
    }
}
