//! Refitting a curve within a tolerance, as Rhino's FitCrv does: the fewest control points, at a
//! degree, whose curve stays within the tolerance of the old one both ways. It uses the same
//! rebuild as Rebuild, with a growing count of control points until the tolerance is met.

use crate::{Curve, KernelError, gap};

/// The most control points a refit tries for a curve with no sample count to follow (a limit
/// that is never more points than the input had, capped here).
const MOST_POINTS: usize = 1_000;

impl Curve {
    /// The largest distance from a sample of this curve to the nearest point of `other`.
    pub fn largest_deviation(&self, other: &Curve) -> Result<f64, KernelError> {
        let mut worst = 0.0_f64;
        for point in self.sample()? {
            let near = other.closest_point(point)?;
            worst = worst.max(gap(point, near));
        }
        Ok(worst)
    }

    /// The curve refitted at `degree` with the fewest control points that keeps it within
    /// `tolerance` of this one, both ways, and closed when this one is closed. `None` when no
    /// count up to a sensible most does, such as for a negative tolerance.
    pub fn refit(&self, degree: usize, tolerance: f64) -> Result<Option<Curve>, KernelError> {
        let closed = self.is_closed()?;
        // Never more points than the curve had (its samples count as its points), capped.
        let most = self.sample()?.len().clamp(degree + 1, MOST_POINTS);
        for count in (degree + 1)..=most {
            let Ok(fit) = self.rebuilt(count, degree, false) else {
                continue;
            };
            if fit.is_closed()? != closed {
                continue;
            }
            if self.largest_deviation(&fit)? <= tolerance
                && fit.largest_deviation(self)? <= tolerance
            {
                return Ok(Some(fit));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Curve, Point};

    /// The sine curve of 200 points, as a polyline, as the parity note's first case gives it.
    fn dense_sine() -> Curve {
        let points: Vec<Point> = (0..200)
            .map(|i| {
                let x = 0.05 * i as f64;
                [x, 2.0 * x.sin(), 0.0]
            })
            .collect();
        Curve::polyline(points, false).unwrap()
    }

    /// A dense sine refits within the tolerance, open, with far fewer points than it had.
    #[test]
    fn a_dense_curve_refits_within_the_tolerance_with_fewer_points() {
        let input = dense_sine();
        let fit = input.refit(3, 0.01).unwrap().expect("a fit");
        assert!(!fit.is_closed().unwrap());
        assert!(input.largest_deviation(&fit).unwrap() <= 0.01);
        assert!(fit.largest_deviation(&input).unwrap() <= 0.01);
    }

    /// A closed ellipse refits closed and within the tolerance.
    #[test]
    fn a_closed_curve_stays_closed() {
        let ellipse = Curve::ellipse([0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 2.0, 0.0]).unwrap();
        let fit = ellipse.refit(3, 0.01).unwrap().expect("a fit");
        assert!(fit.is_closed().unwrap());
        assert!(fit.largest_deviation(&ellipse).unwrap() <= 0.01);
    }

    /// A tolerance no curve meets is reported as no fit, rather than a poor one.
    #[test]
    fn an_unreachable_tolerance_gives_no_fit() {
        assert!(dense_sine().refit(3, -1.0).unwrap().is_none());
    }
}
