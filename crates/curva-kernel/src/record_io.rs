//! Curva's curves and bodies to and from the engine's portable records, so that solidcore
//! operations that take and give records can be used directly.

use crate::body::{Body, failed};
use crate::{Curve, KernelError, Point, Spline};
use solidcore_ops::Body as EngineBody;
use solidcore_ops::Order;
use solidcore_record::brep::{Brep as Record, Curve as RecordCurve};

/// A Curva curve as the engine's record curve: always its exact NURBS form, so a piece of a
/// circle stays that piece (a record circle has no ends).
pub fn to_record_curve(curve: &Curve) -> Result<RecordCurve, KernelError> {
    if let Curve::Line { start, end } = curve {
        return Ok(RecordCurve::Line {
            start: *start,
            end: *end,
        });
    }
    to_record_spline(curve)
}

/// A Curva curve as the engine's record spline, lines included, for operations that take
/// splines only.
pub fn to_record_spline(curve: &Curve) -> Result<RecordCurve, KernelError> {
    let spline = Spline::of(curve)?;
    let rational = spline.points.iter().any(|p| (p[3] - 1.0).abs() > 1e-12);
    Ok(if rational {
        RecordCurve::RationalSpline {
            knots: spline.knots,
            homogeneous: spline.points,
        }
    } else {
        RecordCurve::Spline {
            knots: spline.knots,
            points: spline.points.iter().map(|p| [p[0], p[1], p[2]]).collect(),
        }
    })
}

/// The engine's record curve as a Curva curve, cut to `interval` (in the record curve's own
/// parameter) when one is given.
pub fn from_record_curve(
    curve: &RecordCurve,
    interval: Option<[f64; 2]>,
) -> Result<Curve, KernelError> {
    let bad = |why: &str| KernelError(format!("an engine curve Curva cannot hold: {why}"));
    let spline = match curve {
        RecordCurve::Line { start, end } => {
            let [a, b] = interval.unwrap_or([0.0, 1.0]);
            let at =
                |t: f64| -> Point { std::array::from_fn(|k| start[k] + t * (end[k] - start[k])) };
            return Curve::line(at(a), at(b));
        }
        RecordCurve::Polyline { points } => {
            if interval.is_some() {
                Spline::polyline(points)?
            } else {
                let closed =
                    points.len() > 2 && crate::gap(points[0], points[points.len() - 1]) < 1e-12;
                let mut points = points.clone();
                if closed {
                    points.pop();
                }
                return Curve::polyline(points, closed);
            }
        }
        RecordCurve::Circle { frame, radius } => {
            let [a, b] = interval.unwrap_or([0.0, std::f64::consts::TAU]);
            let whole = Curve::circle_on(frame.origin, *radius, frame.x_axis, frame.y_axis)?;
            if (b - a - std::f64::consts::TAU).abs() < 1e-12 && a.abs() < 1e-12 {
                return Ok(whole);
            }
            let at = |t: f64| -> Point {
                std::array::from_fn(|k| {
                    frame.origin[k]
                        + radius * (t.cos() * frame.x_axis[k] + t.sin() * frame.y_axis[k])
                })
            };
            // The arc from a to b about the frame's normal, as Curva's arc takes its plane.
            let x = std::array::from_fn(|k| (at(a)[k] - frame.origin[k]) / radius);
            let y = crate::cross(crate::cross(frame.x_axis, frame.y_axis), x);
            return Curve::arc(frame.origin, at(a), at(b), x, y);
        }
        RecordCurve::Ellipse { frame, radii } => {
            let whole = Curve::ellipse(
                frame.origin,
                frame.x_axis.map(|v| v * radii[0]),
                frame.y_axis.map(|v| v * radii[1]),
            )?;
            if interval.is_none() {
                return Ok(whole);
            }
            Spline::of(&whole)?
        }
        RecordCurve::Spline { knots, points } => {
            let degree = knots.len().saturating_sub(points.len() + 1);
            Spline {
                degree,
                knots: knots.clone(),
                points: points.iter().map(|p| [p[0], p[1], p[2], 1.0]).collect(),
            }
        }
        RecordCurve::RationalSpline { knots, homogeneous } => {
            let degree = knots.len().saturating_sub(homogeneous.len() + 1);
            Spline {
                degree,
                knots: knots.clone(),
                points: homogeneous.clone(),
            }
        }
        RecordCurve::SurfaceIntersection { leader, .. } => {
            return from_record_curve(leader, interval);
        }
    };
    let mut spline = spline.clamped().map_err(|_| bad("unclamped knots"))?;
    if let Some([a, b]) = interval {
        let (lo, hi) = spline.domain();
        if b > a + 1e-12 && (a > lo + 1e-12 || b < hi - 1e-12) {
            if a > lo + 1e-12
                && let Some((_, right)) = spline.split(a)
            {
                spline = right;
            }
            let (_, hi) = spline.domain();
            if b < hi - 1e-12
                && let Some((left, _)) = spline.split(b)
            {
                spline = left;
            }
        }
    }
    spline.to_curve()
}

/// The record with every plane's axes made exactly square and of length one, as the engine
/// needs to read it back (#506, #457): the engine itself writes a flat face's plane with axes
/// some 1e-15 off square, as a flat bicubic patch with coordinates 1e-16 apart gives, and then
/// refuses that record with status 1007, even 1e-15 off. Every plane is squared, as no closeness
/// was found that the engine takes; borrowed as it is when it has no planes.
pub(crate) fn squared_planes(record: &Record) -> std::borrow::Cow<'_, Record> {
    use solidcore_record::brep::Surface;
    let unit = |a: [f64; 3]| {
        let length = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        (length > 0.0).then(|| a.map(|c| c / length))
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let squared = |u: [f64; 3], v: [f64; 3]| -> Option<([f64; 3], [f64; 3])> {
        let u = unit(u)?;
        let along = dot(u, v);
        let v = unit([
            v[0] - along * u[0],
            v[1] - along * u[1],
            v[2] - along * u[2],
        ])?;
        Some((u, v))
    };
    let needs = record
        .faces
        .iter()
        .any(|f| matches!(f.surface, Surface::Plane { .. }));
    if !needs {
        return std::borrow::Cow::Borrowed(record);
    }
    let mut fixed = record.clone();
    for face in &mut fixed.faces {
        if let Surface::Plane { u_axis, v_axis, .. } = &mut face.surface
            && let Some((u, v)) = squared(*u_axis, *v_axis)
        {
            *u_axis = u;
            *v_axis = v;
        }
    }
    std::borrow::Cow::Owned(fixed)
}

impl Body {
    /// A body from a record another program made, such as a Rhino file's B-rep turned into the
    /// engine's record: the engine's healer runs on it, as its rules may not all be kept.
    pub fn from_foreign_record(record: &Record) -> Result<Self, KernelError> {
        let canonical = record
            .canonical()
            .map_err(|e| KernelError(format!("a B-rep Curva cannot read: {e}")))?;
        // The healer first; where it has to change the topology, the record as it is.
        let body = match EngineBody::from_record(&squared_planes(&canonical.brep), false) {
            Ok((body, _)) => body,
            Err(_) => {
                EngineBody::from_record(&squared_planes(&canonical.brep), true)
                    .map_err(|e| failed("reading a B-rep", e))?
                    .0
            }
        };
        Self::made(&body)
    }

    /// As [`Self::from_foreign_record`] without the healer, for a quick first reading of a large
    /// body whose healed form follows later (#476): the healer takes most of the time a large
    /// file takes to open (40 s for a 2 400-face polysurface, against 0.1 s without it), while
    /// the body read without it has the same faces, edges and points.
    pub fn from_foreign_record_unhealed(record: &Record) -> Result<Self, KernelError> {
        let canonical = record
            .canonical()
            .map_err(|e| KernelError(format!("a B-rep Curva cannot read: {e}")))?;
        let (body, _) = EngineBody::from_record(&squared_planes(&canonical.brep), true)
            .map_err(|e| failed("reading a B-rep", e))?;
        // Held as it is: its native text is written only if something asks for it, and the
        // read-back `made` does would give the same faces again.
        Ok(Self::held(body))
    }

    /// The body as the engine's portable record, for writing it in another format.
    pub fn portable_record(&self) -> Result<Record, KernelError> {
        self.record()
    }
}

impl Body {
    /// A body from the engine's record, as engine operations give them.
    pub fn from_record(record: &Record) -> Result<Self, KernelError> {
        let (body, _) = EngineBody::from_record(&squared_planes(record), true)
            .map_err(|e| failed("reading a body", e))?;
        Self::made(&body)
    }

    /// The engine's body in place and the order that names its faces, edges and points as
    /// Curva numbers them.
    pub(crate) fn engine_with_order(&self) -> Result<(EngineBody, Order), KernelError> {
        let body = self.engine_body()?;
        let (_, order) = body.to_record().map_err(|e| failed("reading a body", e))?;
        Ok((body, order))
    }
}

/// Whether a record passes the solid checks the engine applies to a body: its Brep validity, and
/// that its pcurves stay on their edges.
fn passes_solid_checks(record: &Record) -> bool {
    solidcore_ops::record_check::validate(record).is_ok()
        && solidcore_ops::record_check::agreement(record).is_ok()
}

/// Whether the quick reading of a body is kept over its healed form (#1222). When the quick
/// reading passes the solid checks and the healed one does not, healing has spoiled a sound body:
/// the quick one stays. Both are given as their portable records. Otherwise the healed one is
/// kept, as it always was.
pub fn keeps_quick_reading(quick: &Record, healed: &Record) -> bool {
    passes_solid_checks(quick) && !passes_solid_checks(healed)
}

#[cfg(test)]
mod tests {
    use super::{from_record_curve, to_record_curve};
    use crate::{Curve, Spline, gap};

    #[test]
    fn curves_come_back_as_they_went() {
        let curves = [
            Curve::line([0.0; 3], [3.0, 4.0, 0.0]).unwrap(),
            Curve::circle([1.0, 2.0, 0.0], 5.0).unwrap(),
            Curve::arc(
                [0.0; 3],
                [5.0, 0.0, 0.0],
                [0.0, 5.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            )
            .unwrap(),
            Curve::control_point(
                vec![[0.0; 3], [1.0, 2.0, 0.0], [3.0, -1.0, 1.0], [5.0, 0.0, 0.0]],
                3,
                false,
            )
            .unwrap(),
        ];
        for curve in curves {
            let back = from_record_curve(&to_record_curve(&curve).unwrap(), None).unwrap();
            let (a, b) = (Spline::of(&curve).unwrap(), Spline::of(&back).unwrap());
            for i in 0..=20 {
                let t = f64::from(i) / 20.0;
                let (d0, d1) = (a.domain(), b.domain());
                let pa = a.point(d0.0 + (d0.1 - d0.0) * t);
                let pb = b.point(d1.0 + (d1.1 - d1.0) * t);
                assert!(gap(pa, pb) < 1e-9, "{curve:?}");
            }
        }
    }
}

#[cfg(test)]
mod healing_tests {
    use super::{Record, keeps_quick_reading, passes_solid_checks};
    use crate::Body;
    use solidcore_record::brep::{Curve2, Loop};

    /// A box of made-up size, as its portable record: sound.
    fn sound_box() -> Record {
        Body::cuboid([0.0; 3], [1.0, 2.0, 3.0])
            .unwrap()
            .portable_record()
            .unwrap()
    }

    /// The same box with the middle of one pcurve moved off its edge.
    fn box_with_a_pcurve_off_its_edge() -> Record {
        let mut record = sound_box();
        let Loop::Edges { edges } = &mut record.faces[0].loops[0] else {
            panic!("the first loop of a box is made of edges");
        };
        let pcurve = &mut edges[0].pcurve;
        match pcurve {
            Curve2::Spline { points, .. } => {
                let mid = points.len() / 2;
                points[mid][0] += 0.25;
            }
            Curve2::RationalSpline { homogeneous, .. } => {
                let mid = homogeneous.len() / 2;
                let w = homogeneous[mid][2];
                homogeneous[mid][0] += 0.25 * w;
            }
        }
        record
    }

    #[test]
    fn the_made_up_boxes_are_sound_and_faulty_as_the_tests_say() {
        assert!(passes_solid_checks(&sound_box()));
        assert!(!passes_solid_checks(&box_with_a_pcurve_off_its_edge()));
    }

    #[test]
    fn two_sound_readings_give_the_healed_one() {
        assert!(!keeps_quick_reading(&sound_box(), &sound_box()));
    }

    #[test]
    fn a_faulty_quick_reading_gives_the_healed_one_when_that_is_sound() {
        assert!(!keeps_quick_reading(
            &box_with_a_pcurve_off_its_edge(),
            &sound_box()
        ));
    }

    #[test]
    fn a_sound_quick_reading_is_kept_when_healing_spoils_it() {
        assert!(keeps_quick_reading(
            &sound_box(),
            &box_with_a_pcurve_off_its_edge()
        ));
    }

    #[test]
    fn two_faulty_readings_give_the_healed_one() {
        let faulty = box_with_a_pcurve_off_its_edge();
        assert!(!keeps_quick_reading(&faulty, &faulty));
    }
}
