//! Working on bodies already made: pipes along curves and offset faces.

use crate::extrude::sweep_pieces;
use crate::{Body, Curve, KernelError, Point, cross, dot, sub, unit};
use solidcore_ops::sweep::{SweepFrame, sweep_placed};
use solidcore_ops::{offset_sheet, thicken};

fn failed(what: &str, error: impl std::fmt::Debug) -> KernelError {
    KernelError(format!("{what} failed: {error:?}"))
}

/// Two directions at right angles to `along` and to each other, both of length 1.
/// The smallest radius of a bend along a sampled path: the radius of the circle through each three
/// points in a row that are not in a line. `None` when the path has no bend at all.
fn tightest_bend(path: &[Point]) -> Option<f64> {
    path.windows(3)
        .filter_map(|w| {
            let (a, b, c) = (w[0], w[1], w[2]);
            let (ab, bc, ca) = (sub(b, a), sub(c, b), sub(a, c));
            let (lab, lbc, lca) = (dot(ab, ab).sqrt(), dot(bc, bc).sqrt(), dot(ca, ca).sqrt());
            let twice_area = cross(ab, sub(c, a));
            let twice_area = dot(twice_area, twice_area).sqrt();
            // Points in a line, or repeated, bend not at all.
            (twice_area > 1e-12 * lab * lca && lbc > 0.0)
                .then(|| lab * lbc * lca / (2.0 * twice_area))
        })
        .reduce(f64::min)
}

fn across(along: Point) -> Option<(Point, Point)> {
    let along = unit(along)?;
    let x = unit(cross(along, [0.0, 0.0, 1.0])).or_else(|| unit(cross(along, [1.0, 0.0, 0.0])))?;
    Some((x, cross(along, x)))
}

impl Body {
    /// A round tube of `radius` along `rail`, its ends closed with `cap`. With `inner`, a wall
    /// between the two radii.
    pub fn pipe(
        rail: &Curve,
        radius: f64,
        inner: Option<f64>,
        cap: bool,
    ) -> Result<Self, KernelError> {
        let path = rail.sample()?;
        // A bend tighter than the pipe's radius folds the pipe onto itself: refused, not made.
        if let Some(bend) = tightest_bend(&path)
            && bend < radius
        {
            return Err(KernelError(format!(
                "the rail bends tighter than the pipe's radius ({bend:.3} < {radius})"
            )));
        }
        let (Some(start), Some(next)) = (path.first(), path.get(1)) else {
            return Err(KernelError("the rail is too short".to_owned()));
        };
        let (x, y) = across(sub(*next, *start))
            .ok_or_else(|| KernelError("the rail has no direction".to_owned()))?;
        let mut sections = vec![Curve::circle_on(*start, radius, x, y)?];
        if let Some(inner) = inner {
            sections.push(Curve::circle_on(*start, inner, x, y)?);
        }
        let mut profile = Vec::new();
        for section in &sections {
            profile.extend(sweep_pieces(section)?);
        }
        let (made, ..) = sweep_placed(&profile, &sweep_pieces(rail)?, SweepFrame::Follow, cap)
            .map_err(|e| failed("making a pipe", e))?;
        Self::made(&made)
    }

    /// The faces moved out along their surfaces by `distance` (negative goes the other way).
    /// With `solid`, an open surface is thickened into a solid instead, between where it was
    /// and the offset.
    pub fn offset(&self, distance: f64, solid: bool) -> Result<Self, KernelError> {
        if !solid && let Some(moved) = self.offset_flat(distance) {
            return Ok(moved);
        }
        self.offset_by_engine(distance, solid)
    }

    /// The offset worked out plane by plane, when the solid is one closed shell of planes and
    /// straight edges and every corner comes out cleanly; `None` otherwise.
    pub fn offset_flat(&self, distance: f64) -> Option<Self> {
        let (record, _) = self.engine_body().ok()?.to_record().ok()?;
        let moved = crate::offset_planar::offset_planar(&record, distance)?;
        Self::from_record(&moved).ok()
    }

    /// The offset made by the engine alone, for comparing it with [`Body::offset_flat`].
    #[doc(hidden)]
    pub fn offset_by_engine(&self, distance: f64, solid: bool) -> Result<Self, KernelError> {
        let body = self.engine_body()?;
        if solid {
            thicken(&body, distance, false).map_err(|e| failed("thickening", e))?;
        } else {
            offset_sheet(&body, distance).map_err(|e| failed("offsetting", e))?;
        }
        Self::made(&body)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Body, Curve};
    use std::f64::consts::PI;

    fn close(a: f64, b: f64, share: f64) -> bool {
        (a - b).abs() <= share * b.abs().max(1.0)
    }

    #[test]
    fn a_straight_pipe_is_a_cylinder() {
        let rail = Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap();
        let solid = Body::pipe(&rail, 2.0, None, true).unwrap();
        assert!(close(solid.volume().unwrap(), PI * 4.0 * 10.0, 1e-4));
        let wall = Body::pipe(&rail, 2.0, Some(1.0), true).unwrap();
        assert!(close(wall.volume().unwrap(), PI * 3.0 * 10.0, 1e-4));
    }

    #[test]
    fn a_pipe_follows_a_bend() {
        let rail =
            Curve::polyline(vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0]], false).unwrap();
        let bent =
            Curve::interpolated(vec![[0.0; 3], [10.0, 2.0, 0.0], [20.0, 0.0, 0.0]], false).unwrap();
        let tube = Body::pipe(&bent, 1.0, None, true).unwrap();
        // One radius above and below the rail's plane, and one past the bend's peak at 2.
        // Measured by the box, as a curved solid's volume is slow to work out in a test build.
        let (low, high) = tube.bounds().unwrap();
        assert!(
            close(low[2], -1.0, 1e-3) && close(high[2], 1.0, 1e-3),
            "{low:?} {high:?}"
        );
        assert!(close(high[1], 3.0, 1e-3), "{high:?}");
        // A sharp corner in the rail is refused or mitred by the engine, but must not panic.
        let _ = Body::pipe(&rail, 1.0, None, true);
    }

    #[test]
    fn an_open_box_side_is_offset_outward() {
        let square = Curve::polyline(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let sheet = Body::planar(&[square]).unwrap();
        let moved = sheet.offset(2.0, false).unwrap();
        assert!(close(moved.area().unwrap(), 100.0, 1e-6));
        let (low, high) = moved.bounds().unwrap();
        assert!(close(low[2].abs(), 2.0, 1e-6) && close(high[2].abs(), 2.0, 1e-6));
        let slab = sheet.offset(2.0, true).unwrap();
        assert!(close(slab.volume().unwrap(), 200.0, 1e-6));
    }
}

#[cfg(test)]
mod pipe_rail_tests {
    use crate::{Body, Curve};
    use std::f64::consts::TAU;

    const RADIUS: f64 = 2.0;

    /// A pipe along a rail is a tube: its volume is the circle's area times the rail's length.
    fn assert_tube(rail: &Curve) {
        let body = Body::pipe(rail, RADIUS, None, true).expect("the pipe is made");
        let expected = std::f64::consts::PI * RADIUS * RADIUS * rail.length().unwrap();
        let volume = body.volume().unwrap();
        assert!(
            (volume - expected).abs() < 0.01 * expected,
            "volume {volume} for a tube of {expected}"
        );
    }

    #[test]
    fn a_pipe_along_a_gentle_arc_is_a_tube() {
        let points: Vec<[f64; 3]> = (0..10)
            .map(|i| {
                let a = i as f64 * 0.1;
                [20.0 * a.cos(), 20.0 * a.sin(), 0.0]
            })
            .collect();
        assert_tube(&Curve::interpolated(points, false).unwrap());
    }

    #[test]
    fn a_pipe_along_an_s_curve_is_a_tube() {
        let points: Vec<[f64; 3]> = (0..20)
            .map(|i| {
                let x = i as f64 * 2.0;
                [x, 3.0 * (x / 5.0).sin(), 0.0]
            })
            .collect();
        assert_tube(&Curve::interpolated(points, false).unwrap());
    }

    #[test]
    fn a_pipe_along_a_3d_curve_is_a_tube() {
        let points: Vec<[f64; 3]> = (0..30)
            .map(|i| {
                let t = i as f64 * 0.3;
                [5.0 * t.cos(), 5.0 * t.sin(), t * 0.5]
            })
            .collect();
        assert_tube(&Curve::interpolated(points, false).unwrap());
    }

    #[test]
    fn a_pipe_along_a_closed_curve_is_a_tube() {
        let points: Vec<[f64; 3]> = (0..12)
            .map(|i| {
                let a = i as f64 * TAU / 12.0;
                [20.0 * a.cos(), 20.0 * a.sin(), 0.0]
            })
            .collect();
        assert_tube(&Curve::interpolated(points, true).unwrap());
    }

    #[test]
    fn a_bend_tighter_than_the_pipe_is_refused_with_its_radius() {
        let points: Vec<[f64; 3]> = (0..12)
            .map(|i| {
                let a = i as f64 * TAU / 12.0;
                [1.5 * a.cos(), 1.5 * a.sin(), 0.0]
            })
            .collect();
        let rail = Curve::interpolated(points, false).unwrap();
        let error = Body::pipe(&rail, RADIUS, None, true)
            .unwrap_err()
            .to_string();
        assert!(error.contains("tighter"), "{error}");
    }
}
