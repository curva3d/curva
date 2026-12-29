//! Reads what is typed for a point: a distance or an angle to hold, a polar offset, or
//! coordinates on the plane.

use curva_document::Unit;
use curva_document::units::parse_length;
use curva_kernel::{Point, cross};

/// A distance or angle typed for a point measured from a base.
#[derive(Debug, PartialEq)]
pub(super) enum TypedLock {
    /// `25`: hold the distance.
    Distance(f64),
    /// `<30`: hold the angle, in degrees.
    Angle(f64),
    /// `25<30`: both, which places the point at once.
    Both(f64, f64),
}

/// Reads `25`, `<30` or `25<30`. A positive, finite distance only, in any typed unit; any
/// finite angle.
pub(super) fn parse_lock(text: &str, unit: Unit) -> Option<TypedLock> {
    let distance = |part: &str| parse_length(part, unit).filter(|d| *d > 0.0);
    let angle = |part: &str| part.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    match text.split_once('<') {
        None => distance(text).map(TypedLock::Distance),
        Some((before, after)) if before.trim().is_empty() => angle(after).map(TypedLock::Angle),
        Some((before, after)) => Some(TypedLock::Both(distance(before)?, angle(after)?)),
    }
}

/// Where typed coordinates are measured: the origin and the X and Y directions of a plane.
pub(super) type Frame = (Point, [Point; 2]);

/// Reads `25<30`, a distance and an angle in degrees from the plane's X direction, for a point
/// typed as a polar offset (`r25<30` is from the last point). Any typed unit for the distance.
pub(super) fn polar(text: &str, unit: Unit) -> Option<(f64, f64)> {
    let (length, degrees) = text.split_once('<')?;
    if length.contains(',') {
        return None;
    }
    let degrees = degrees
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())?;
    Some((parse_length(length, unit)?, degrees))
}

/// Reads `x,y` or `x,y,z` on the plane, as in Rhino, each in any typed unit (`5',3'`). `r` or
/// `@` in front means relative to the last point, and `w` means world coordinates whatever the
/// plane.
pub(super) fn parse_point(
    text: &str,
    last: Option<Point>,
    (origin, [x, y]): Frame,
    unit: Unit,
) -> Option<Point> {
    let lowered = text.trim().to_lowercase();
    let (world, rest) = match lowered.strip_prefix('w') {
        Some(rest) => (true, rest),
        None => (false, lowered.as_str()),
    };
    let (relative, body) = match rest.strip_prefix(['r', '@']) {
        Some(rest) => (true, rest),
        None => (false, rest),
    };
    let offset = match polar(body, unit) {
        Some((length, degrees)) => {
            let (sin, cos) = degrees.to_radians().sin_cos();
            [length * cos, length * sin, 0.0]
        }
        None => {
            let values: Vec<f64> = body
                .split(',')
                .map(|part| parse_length(part, unit))
                .collect::<Option<_>>()?;
            match values.as_slice() {
                [a, b] => [*a, *b, 0.0],
                [a, b, c] => [*a, *b, *c],
                _ => return None,
            }
        }
    };
    let along = if world {
        offset
    } else {
        let normal = cross(x, y);
        let axis = |i: usize| x[i] * offset[0] + y[i] * offset[1] + normal[i] * offset[2];
        [axis(0), axis(1), axis(2)]
    };
    let base = match (relative, world) {
        (true, _) => last.unwrap_or([0.0; 3]),
        (false, true) => [0.0; 3],
        (false, false) => origin,
    };
    Some([base[0] + along[0], base[1] + along[1], base[2] + along[2]])
}
