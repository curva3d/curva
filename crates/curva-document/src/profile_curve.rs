//! The outline or a hole of an own profile, held as the true curve the designer picked: a circle
//! stays a circle and an arc an arc, so a round profile stays round. Coordinates are in
//! millimetres in the profile's own plane, which is the plane z = 0 of the profile's frame.
//!
//! Files written before profiles kept curves hold a closed polyline of 2D points; they are read
//! back as closed polyline curves, so old files keep working.

use curva_kernel::{Curve, KernelError, Point, Similarity};
use serde::{Deserialize, Serialize};

/// A closed or open curve of a profile, exactly as it was picked.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ProfileCurve {
    curve: Curve,
}

/// The two forms a stored curve takes: the curve itself, or the 2D points of an older file.
#[derive(Deserialize)]
#[serde(untagged)]
enum Stored {
    Curve(Curve),
    Points(Vec<[f64; 2]>),
}

impl<'de> Deserialize<'de> for ProfileCurve {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Stored::deserialize(deserializer)? {
            Stored::Curve(curve) => Ok(Self { curve }),
            Stored::Points(points) => Self::from_polygon(&points).ok_or_else(|| {
                serde::de::Error::custom("a profile's outline needs at least two points")
            }),
        }
    }
}

impl ProfileCurve {
    /// Wraps a curve that is already in the profile's plane, in millimetres.
    #[must_use]
    pub fn new(curve: Curve) -> Self {
        Self { curve }
    }

    /// A closed polyline through 2D points in the profile's plane (millimetres), or `None` when
    /// there are too few points for one.
    #[must_use]
    pub fn from_polygon(points: &[[f64; 2]]) -> Option<Self> {
        let points: Vec<Point> = points.iter().map(|p| [p[0], p[1], 0.0]).collect();
        Curve::polyline(points, true).ok().map(Self::new)
    }

    /// The curve itself.
    #[must_use]
    pub fn curve(&self) -> &Curve {
        &self.curve
    }

    /// The curve, given up.
    #[must_use]
    pub fn into_curve(self) -> Curve {
        self.curve
    }

    /// Whether the curve ends where it starts. A curve that cannot be read is not closed.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.curve.is_closed().unwrap_or(false)
    }

    /// Whether the curve lies within `tolerance` (millimetres) of one plane.
    #[must_use]
    pub fn is_flat(&self, tolerance: f64) -> bool {
        self.curve.is_planar(tolerance).unwrap_or(false)
    }

    /// The area the curve encloses, in square millimetres. Circles are exact; other curves are
    /// measured along their drawn path.
    ///
    /// # Errors
    ///
    /// When the curve is not closed or not flat.
    pub fn area_mm2(&self) -> Result<f64, KernelError> {
        self.curve.area()
    }

    /// Points along the curve for drawing, in millimetres.
    ///
    /// # Errors
    ///
    /// When the curve cannot be drawn.
    pub fn points(&self) -> Result<Vec<Point>, KernelError> {
        self.curve.sample()
    }

    /// The lowest and highest corners of a box around the drawn curve, in millimetres.
    ///
    /// # Errors
    ///
    /// When the curve has no points to measure.
    pub fn bounds(&self) -> Result<(Point, Point), KernelError> {
        let points = self.points()?;
        let first = *points
            .first()
            .ok_or_else(|| KernelError("the curve has no points".to_owned()))?;
        Ok(points.iter().skip(1).fold((first, first), |(lo, hi), p| {
            (
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            )
        }))
    }

    /// The same curve moved by `by`.
    #[must_use]
    pub fn translated(&self, by: Point) -> Self {
        Self::new(self.curve.translated(by))
    }

    /// The same curve turned about the line through `about` along the profile's normal (the Z
    /// axis), by `angle` radians.
    #[must_use]
    pub fn turned(&self, about: Point, angle: f64) -> Self {
        let turn = Similarity::rotation(about, [0.0, 0.0, 1.0], angle);
        Self::new(self.curve.mapped(&turn))
    }
}
