//! Circles tangent to curves (Rhino's Circle Tangent): the centre lies in the construction plane,
//! and each curve is at the radius from it. Two curves and a radius, or three curves with the
//! radius found. Solved by Newton's method from starts near the picks, then checked: a result is
//! kept only when its distance to every curve equals its radius within `TOLERANCE`.

use crate::{Curve, KernelError, Point, gap};

/// How close the distance to each curve must be to the radius, in model units.
pub const TOLERANCE: f64 = 1e-6;

/// The circle's centre in the plane through `origin` spanned by `x` and `y`, from (u, v).
fn at(origin: Point, x: Point, y: Point, u: f64, v: f64) -> Point {
    std::array::from_fn(|i| origin[i] + u * x[i] + v * y[i])
}

/// The distance from `p` to the nearest point of `curve`.
fn distance(curve: &Curve, p: Point) -> Result<f64, KernelError> {
    Ok(gap(curve.closest_point(p)?, p))
}

/// The residuals: the distance to each curve less the radius, for unknowns (u, v, r) when
/// `r_free`, else (u, v) with the radius given.
fn residuals(
    curves: &[Curve],
    plane: (Point, Point, Point),
    unknowns: &[f64],
    fixed_radius: Option<f64>,
) -> Result<Vec<f64>, KernelError> {
    let (origin, x, y) = plane;
    let c = at(origin, x, y, unknowns[0], unknowns[1]);
    let r = match fixed_radius {
        Some(r) => r,
        None => unknowns[2],
    };
    curves
        .iter()
        .map(|curve| Ok(distance(curve, c)? - r))
        .collect()
}

/// Solves `residuals` = 0 by Newton's method with a numerical Jacobian, from `start`.
fn newton(
    curves: &[Curve],
    plane: (Point, Point, Point),
    start: &[f64],
    fixed_radius: Option<f64>,
) -> Option<Vec<f64>> {
    let mut z = start.to_vec();
    let n = z.len();
    for _ in 0..60 {
        let f = residuals(curves, plane, &z, fixed_radius).ok()?;
        if f.iter().all(|v| v.abs() < 1e-10) {
            return Some(z);
        }
        // Jacobian by forward differences; the step is small against any model size.
        let step = 1e-4;
        let mut jac = vec![vec![0.0; n]; f.len()];
        for k in 0..n {
            let mut bump = z.clone();
            bump[k] += step;
            let g = residuals(curves, plane, &bump, fixed_radius).ok()?;
            for (row, (gi, fi)) in jac.iter_mut().zip(g.iter().zip(&f)) {
                row[k] = (gi - fi) / step;
            }
        }
        let delta = solve_least_squares(&jac, &f)?;
        for (zk, dk) in z.iter_mut().zip(&delta) {
            *zk -= dk;
        }
    }
    let f = residuals(curves, plane, &z, fixed_radius).ok()?;
    f.iter().all(|v| v.abs() < TOLERANCE).then_some(z)
}

/// The least-squares solution of `jac * d = f` through the normal equations.
fn solve_least_squares(jac: &[Vec<f64>], f: &[f64]) -> Option<Vec<f64>> {
    let n = jac.first()?.len();
    let mut a = vec![vec![0.0; n + 1]; n];
    for (row, fi) in jac.iter().zip(f) {
        for i in 0..n {
            for j in 0..n {
                a[i][j] += row[i] * row[j];
            }
            a[i][n] += row[i] * fi;
        }
    }
    for (i, row) in a.iter_mut().enumerate() {
        row[i] += 1e-12;
    }
    for col in 0..n {
        let pivot = (col..n).max_by(|&p, &q| a[p][col].abs().total_cmp(&a[q][col].abs()))?;
        if a[pivot][col].abs() < 1e-14 {
            return None;
        }
        a.swap(col, pivot);
        for row in 0..n {
            if row != col {
                let factor = a[row][col] / a[col][col];
                let pivot_row = a[col].clone();
                for (cell, value) in a[row][col..=n].iter_mut().zip(&pivot_row[col..=n]) {
                    *cell -= factor * value;
                }
            }
        }
    }
    Some((0..n).map(|i| a[i][n] / a[i][i]).collect())
}

/// The circles tangent to `curves` in the plane through `origin` with axes `x` and `y`: with
/// `radius` given (two curves, or three with the radius fixed); otherwise three curves, the
/// radius found too. Each is (centre, radius), found from the starts `picks` (points near where
/// the user clicked), nearest first, with duplicates dropped.
pub fn tangent_circles(
    curves: &[Curve],
    plane: (Point, Point, Point),
    radius: Option<f64>,
    picks: &[Point],
) -> Vec<(Point, f64)> {
    let (origin, x, y) = plane;
    let mut found: Vec<(Point, f64)> = Vec::new();
    for pick in picks {
        // Start at the pick's (u, v) in the plane, and at its distance to the first curve.
        let d: Point = std::array::from_fn(|i| pick[i] - origin[i]);
        let u = d[0] * x[0] + d[1] * x[1] + d[2] * x[2];
        let v = d[0] * y[0] + d[1] * y[1] + d[2] * y[2];
        let guess_r = radius.unwrap_or_else(|| distance(&curves[0], *pick).unwrap_or(1.0));
        let start: Vec<f64> = match radius {
            Some(_) => vec![u, v],
            None => vec![u, v, guess_r],
        };
        if let Some(z) = newton(curves, plane, &start, radius) {
            let c = at(origin, x, y, z[0], z[1]);
            let r = match radius {
                Some(r) => r,
                None => z[2],
            };
            let same = found
                .iter()
                .any(|(fc, fr)| gap(*fc, c) < 1e-4 && (fr - r).abs() < 1e-4);
            if r > 0.0 && !same {
                found.push((c, r));
            }
        }
    }
    found.sort_by(|a, b| {
        let da = picks
            .iter()
            .map(|p| gap(*p, a.0))
            .fold(f64::INFINITY, f64::min);
        let db = picks
            .iter()
            .map(|p| gap(*p, b.0))
            .fold(f64::INFINITY, f64::min);
        da.total_cmp(&db)
    });
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: Point, b: Point) -> Curve {
        Curve::line(a, b).unwrap()
    }

    const PLANE: (Point, Point, Point) = ([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);

    #[test]
    fn a_circle_of_radius_one_touches_both_axes_from_the_corner() {
        // Two lines: the x and y axes. Radius 1 touches both at centres (±1, ±1).
        let curves = [
            line([-100.0, 0.0, 0.0], [100.0, 0.0, 0.0]),
            line([0.0, -100.0, 0.0], [0.0, 100.0, 0.0]),
        ];
        let found = tangent_circles(&curves, PLANE, Some(1.0), &[[0.9, 0.9, 0.0]]);
        assert_eq!(found.len(), 1);
        let (c, r) = found[0];
        assert!((r - 1.0).abs() < 1e-9);
        assert!(gap(c, [1.0, 1.0, 0.0]) < 1e-5);
    }

    #[test]
    fn every_result_is_at_the_radius_from_every_curve() {
        let curves = [
            line([-100.0, 0.0, 0.0], [100.0, 0.0, 0.0]),
            line([0.0, -100.0, 0.0], [0.0, 100.0, 0.0]),
        ];
        for (c, r) in tangent_circles(
            &curves,
            PLANE,
            Some(2.0),
            &[[1.5, 1.5, 0.0], [-1.5, -1.5, 0.0]],
        ) {
            for curve in &curves {
                assert!((distance(curve, c).unwrap() - r).abs() < TOLERANCE);
            }
        }
    }

    #[test]
    fn three_lines_give_the_incircle_with_its_radius_found() {
        // The triangle (0,0), (6,0), (0,8): the incircle has radius 2, centre (2, 2).
        let curves = [
            line([0.0, 0.0, 0.0], [6.0, 0.0, 0.0]),
            line([0.0, 0.0, 0.0], [0.0, 8.0, 0.0]),
            line([6.0, 0.0, 0.0], [0.0, 8.0, 0.0]),
        ];
        let found = tangent_circles(&curves, PLANE, None, &[[1.8, 1.8, 0.0]]);
        assert_eq!(found.len(), 1);
        let (c, r) = found[0];
        assert!((r - 2.0).abs() < 1e-6, "radius {r}");
        assert!(gap(c, [2.0, 2.0, 0.0]) < 1e-5);
    }

    #[test]
    fn no_circle_is_reported_when_none_fits() {
        // Two parallel lines 10 apart: a circle of radius 1 cannot touch both.
        let curves = [
            line([-100.0, 0.0, 0.0], [100.0, 0.0, 0.0]),
            line([-100.0, 10.0, 0.0], [100.0, 10.0, 0.0]),
        ];
        let found = tangent_circles(&curves, PLANE, Some(1.0), &[[0.0, 5.0, 0.0]]);
        assert!(
            found
                .iter()
                .all(|(c, r)| (c[1] - 5.0).abs() < 1e-6 || *r > 0.0)
        );
        assert!(
            found.is_empty(),
            "no radius-1 circle touches both parallel lines: {found:?}"
        );
    }
}
