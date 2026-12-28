//! Curves to and from the geometry engine, and splines through points.

#[allow(clippy::wildcard_imports)]
use super::*;

pub(crate) fn engine_error(error: impl fmt::Debug) -> KernelError {
    KernelError(format!("{error:?}"))
}
/// The engine curve of an interpolated curve, leaving its start and arriving at its end in the
/// given directions where they are given; otherwise as [`spline_data`]. Tangents are for an open
/// curve through three points or more (checked when the curve is made).
pub(crate) fn spline_data_with(
    points: &[Point],
    closed: bool,
    start: Option<Point>,
    end: Option<Point>,
) -> Result<BSplineCurve, KernelError> {
    if !closed
        && (start.is_some() || end.is_some())
        && let Ok((knots, control)) = crate::interp::through_with(points, start, end)
    {
        return nurbs_data(3, &knots, &control, &[]);
    }
    if start.is_some() || end.is_some() {
        return Err(KernelError(
            "tangents need an open curve through three points or more".to_owned(),
        ));
    }
    spline_data(points, closed)
}

/// [`spline_data_with`] as the engine's own curve.
pub(crate) fn spline_with(
    points: &[Point],
    closed: bool,
    start: Option<Point>,
    end: Option<Point>,
) -> Result<CoreCurve, KernelError> {
    spline_data_with(points, closed, start, end).map(CoreCurve::from)
}

pub(crate) fn spline_data(points: &[Point], closed: bool) -> Result<BSplineCurve, KernelError> {
    // An open curve through three or more points is Rhino's (`interp`, #669).
    // Points it cannot pass through that way (one repeated) go to the engine's own method.
    if !closed
        && points.len() >= 3
        && let Ok((knots, control)) = crate::interp::through(points)
    {
        return nurbs_data(3, &knots, &control, &[]);
    }
    // A closed one too, smooth all the way round (#906).
    if closed && let Ok((knots, control)) = crate::interp::through_closed(points) {
        return nurbs_data(3, &knots, &control, &[]);
    }
    let mut through: Vec<Point3> = points
        .iter()
        .map(|p| Point3::new(p[0], p[1], p[2]))
        .collect();
    // The engine closes a curve onto a repeated first point; Curva stores each point once.
    if closed && let Some(first) = through.first().copied() {
        through.push(first);
    }
    let degree = 3.min(through.len().saturating_sub(1));
    BSplineCurve::interpolate_points(
        &through,
        None,
        degree,
        None,
        None,
        closed,
        ParamMethod::ChordLength,
    )
    .map_err(engine_error)
}

/// Builds the engine's curve from NURBS data. Rational control points go to it weighted.
pub(crate) fn nurbs_data(
    degree: usize,
    knots: &[f64],
    points: &[Point],
    weights: &[f64],
) -> Result<BSplineCurve, KernelError> {
    let control: Vec<CPoint> = points
        .iter()
        .enumerate()
        .map(|(index, p)| {
            let w = weights.get(index).copied();
            let scale = w.unwrap_or(1.0);
            CPoint {
                x: p[0] * scale,
                y: p[1] * scale,
                z: p[2] * scale,
                w: w.unwrap_or(NOW),
            }
        })
        .collect();
    BSplineCurve::from_data(
        3,
        points.len().saturating_sub(1),
        knots.len().saturating_sub(1),
        degree,
        &control,
        knots,
    )
    .map_err(engine_error)
}

/// The engine curve as Curva NURBS data.
pub(crate) fn curve_from_engine(engine: &BSplineCurve) -> Result<Curve, KernelError> {
    let degree = engine.degree().map_err(engine_error)?;
    let (values, counts) = engine.knots(None).map_err(engine_error)?;
    let knots = values
        .iter()
        .zip(&counts)
        .flat_map(|(value, count)| std::iter::repeat_n(*value, *count))
        .collect();
    let (polygon, weights) = engine.control_polygon().map_err(engine_error)?;
    let points = polygon.iter().map(|p| [p.x, p.y, p.z]).collect();
    Curve::nurbs(degree, knots, points, weights)
}
pub(crate) fn nurbs_engine_curve(
    degree: usize,
    knots: &[f64],
    points: &[Point],
    weights: &[f64],
) -> Result<CoreCurve, KernelError> {
    nurbs_data(degree, knots, points, weights).map(CoreCurve::from)
}

/// Evenly spaced points along an engine curve, by its parameter, and the points at each of
/// `knots` inside it too, so a corner where it turns sharply is kept exactly. A polyline held as
/// a NURBS curve kept its corners only where an even step fell on them, so hatches from `.3dm`
/// files, whose outlines are held so, came in with their corners cut (#477).
pub(crate) fn sampled(
    curve: &CoreCurve,
    steps: usize,
    knots: &[f64],
) -> Result<Vec<Point>, KernelError> {
    let kernel = Kernel::default();
    let interval = curve.natural_interval();
    let (low, high) = (interval.min(), interval.max());
    let mut along: Vec<f64> = (0..=steps)
        .map(|step| low + interval.length() * step as f64 / steps as f64)
        .collect();
    along.extend(knots.iter().copied().filter(|k| *k > low && *k < high));
    along.sort_by(f64::total_cmp);
    along.dedup_by(|a, b| (*a - *b).abs() <= interval.length() * 1e-12);
    let mut out = Vec::with_capacity(along.len());
    for t in along {
        let at = curve.evaluate_point(&kernel, t).map_err(engine_error)?;
        out.push([at.x, at.y, at.z]);
    }
    Ok(out)
}
