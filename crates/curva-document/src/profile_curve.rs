//! The loop of an own profile: the true curve the designer picked (a polyline, circle, arc, spline
//! or joined curve), kept as it is, in the profile's plane. Its points are millimetres with Z zero.
//!
//! Records written before curves were kept held an outline of points; those are read back as
//! closed polylines.

use curva_kernel::{Curve, KernelError, Point, Similarity};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The distance, in millimetres, within which two ends count as meeting.
const ENDS_MEET: f64 = 1e-6;

/// One closed loop of a profile (its outline or one hole), kept as the curve it was picked as.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileCurve(Curve);

/// The two forms a loop is read from: the curve, or the points of older records.
#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Curve(Curve),
    Points(Vec<[f64; 2]>),
}

impl ProfileCurve {
    /// A loop through `points` (millimetres in the profile's plane), a polyline that closes when
    /// `closed` is set.
    ///
    /// # Errors
    ///
    /// When there are fewer than two points, or a point is not a finite number.
    pub fn from_points(points: &[[f64; 2]], closed: bool) -> Result<Self, KernelError> {
        let flat = points.iter().map(|p| [p[0], p[1], 0.0]).collect();
        Curve::polyline(flat, closed).map(Self)
    }

    /// The loop of `curve`, which must lie in the profile's plane (Z zero, in millimetres).
    ///
    /// # Errors
    ///
    /// When the curve has a point off the plane, or cannot be drawn.
    pub fn new(curve: Curve) -> Result<Self, KernelError> {
        let off_plane = curve.sample()?.iter().any(|p| p[2].abs() > ENDS_MEET);
        if off_plane {
            return Err(KernelError(
                "the profile's curve must lie in its plane".to_owned(),
            ));
        }
        Ok(Self(curve))
    }

    /// The curve as it was picked.
    #[must_use]
    pub fn curve(&self) -> &Curve {
        &self.0
    }

    /// Whether the loop closes on itself. A circle always does; an arc never does; a polyline and
    /// a spline do when their ends meet.
    ///
    /// # Errors
    ///
    /// When the curve cannot be drawn.
    pub fn closed(&self) -> Result<bool, KernelError> {
        closed_curve(&self.0)
    }

    /// The points of the loop in order, in millimetres in the profile's plane, for drawing and
    /// for the box. A curve that cannot be drawn gives no points.
    #[must_use]
    pub fn ring(&self) -> Vec<[f64; 2]> {
        let mut points: Vec<[f64; 2]> = self
            .0
            .sample()
            .map(|pts| pts.iter().map(|p| [p[0], p[1]]).collect())
            .unwrap_or_default();
        // A closed loop is given once per corner: the point that closes it is not repeated.
        let closed = self.closed().unwrap_or(false);
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        points
    }

    /// The area the loop encloses, in square millimetres. Circles are exact; other curves follow
    /// their drawn path.
    ///
    /// # Errors
    ///
    /// When the curve is not closed or cannot be drawn.
    pub fn area(&self) -> Result<f64, KernelError> {
        self.0.area()
    }

    /// The loop's box as (low, high) corners, in millimetres in the profile's plane.
    #[must_use]
    pub fn bounds(&self) -> Option<([f64; 2], [f64; 2])> {
        let ring = self.ring();
        let first = *ring.first()?;
        Some(ring.iter().fold((first, first), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        }))
    }

    /// The loop moved by `by` (millimetres in the plane), keeping its kind of curve.
    ///
    /// # Errors
    ///
    /// When the move is not a finite number.
    pub fn moved(&self, by: [f64; 2]) -> Result<Self, KernelError> {
        let map = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [by[0], by[1], 0.0, 1.0],
        ];
        self.0.mapped_affine_keeping_kind(map).map(Self)
    }

    /// The loop turned by `degrees` about the plane's point `about` (positive is anticlockwise
    /// seen from above, along the plane's normal).
    #[must_use]
    pub fn turned(&self, about: [f64; 2], degrees: f64) -> Self {
        let origin: Point = [about[0], about[1], 0.0];
        let axis: Point = [0.0, 0.0, 1.0];
        let turn = Similarity::rotation(origin, axis, degrees.to_radians());
        Self(self.0.mapped(&turn))
    }
}

/// Whether any curve closes on itself. A circle always does; an arc never does; a polyline and a
/// spline do when their ends meet. Works for curves in any plane.
///
/// # Errors
///
/// When the curve cannot be drawn.
pub fn closed_curve(curve: &Curve) -> Result<bool, KernelError> {
    Ok(match curve {
        Curve::Polyline { closed, .. } => *closed,
        Curve::Circle { .. } => true,
        Curve::Arc { .. } => false,
        _ => {
            let drawn = curve.sample()?;
            match (drawn.first(), drawn.last()) {
                (Some(a), Some(b)) => gap(*a, *b) <= ENDS_MEET,
                _ => false,
            }
        }
    })
}

/// The distance between two points.
fn gap(a: Point, b: Point) -> f64 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

impl Serialize for ProfileCurve {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ProfileCurve {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match Stored::deserialize(deserializer)? {
            Stored::Curve(curve) => Self(curve),
            // Older records kept the corners of a closed outline, so they are closed polylines.
            Stored::Points(points) => {
                Self::from_points(&points, true).map_err(serde::de::Error::custom)?
            }
        })
    }
}
