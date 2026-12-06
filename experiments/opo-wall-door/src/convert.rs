//! OPO's exact geometry (decision 0029) turned into Curva's: NURBS curves one to one, extrusions
//! through Curva's kernel, unions and differences as kernel booleans. OPO works in metres,
//! Curva's model here in millimetres.

use curva_kernel::{Body, Combine, Curve, KernelError};
use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
use opo_engine::{Body as OpoBody, Loop, NurbsCurve, Profile};

/// Millimetres per metre.
pub const MM: f64 = 1000.0;

fn mm(p: [f64; 3]) -> [f64; 3] {
    [p[0] * MM, p[1] * MM, p[2] * MM]
}

/// One OPO curve as a Curva NURBS curve, exactly (same degree, knots, points and weights).
pub fn curve(c: &NurbsCurve) -> Result<Curve, KernelError> {
    let weights = if c.weights.iter().all(|w| (*w - 1.0).abs() < 1e-15) {
        Vec::new()
    } else {
        c.weights.clone()
    };
    Curve::nurbs(
        c.degree,
        c.knots.clone(),
        c.points.iter().copied().map(mm).collect(),
        weights,
    )
}

/// A closed loop of OPO curves as one closed Curva curve.
pub fn loop_curve(l: &Loop) -> Result<Curve, KernelError> {
    let parts = l.0.iter().map(curve).collect::<Result<Vec<_>, _>>()?;
    if parts.len() == 1 {
        return Ok(parts.into_iter().next().expect("one part"));
    }
    Curve::compound(parts)
}

/// Counts what the conversion did, for the report.
#[derive(Default, Debug)]
pub struct Tally {
    /// Extrusions made.
    pub extrusions: usize,
    /// Booleans run.
    pub booleans: usize,
    /// Booleans that failed (the first body is kept).
    pub failed: Vec<String>,
}

/// An OPO solid as a Curva solid. `None` when nothing is left.
pub fn body(b: &OpoBody, tally: &mut Tally) -> Result<Option<Body>, KernelError> {
    match b {
        OpoBody::Extrusion {
            outer,
            holes,
            direction,
        } => {
            let mut curves = vec![loop_curve(outer)?];
            for h in holes {
                curves.push(loop_curve(h)?);
            }
            let len = direction.iter().map(|d| d * d).sum::<f64>().sqrt();
            let dir = direction.map(|d| d / len);
            tally.extrusions += 1;
            Body::extruded(&curves, dir, len * MM, true).map(Some)
        }
        OpoBody::Union { of } => {
            let mut acc: Option<Body> = None;
            for part in of {
                let Some(next) = body(part, tally)? else {
                    continue;
                };
                acc = Some(match acc {
                    None => next,
                    Some(a) => {
                        tally.booleans += 1;
                        a.combined(&next, Combine::Union)?.unwrap_or(next)
                    }
                });
            }
            Ok(acc)
        }
        OpoBody::Difference { from, minus } => {
            let Some(mut acc) = body(from, tally)? else {
                return Ok(None);
            };
            for part in minus {
                let Some(cut) = body(part, tally)? else {
                    continue;
                };
                tally.booleans += 1;
                match acc.combined(&cut, Combine::Difference) {
                    Ok(Some(left)) => acc = left,
                    Ok(None) => return Ok(None),
                    Err(e) => tally.failed.push(e.to_string()),
                }
            }
            Ok(Some(acc))
        }
    }
}

/// Points along a curve: its control points when straight, else 16 samples (only used to
/// flatten plan areas for hatching; the 3D stays exact).
fn ring(l: &Loop) -> LineString<f64> {
    let mut pts = Vec::new();
    for c in &l.0 {
        if c.degree == 1 {
            pts.extend(c.points.iter().map(|p| Coord {
                x: p[0] * MM,
                y: p[1] * MM,
            }));
        } else {
            for i in 0..=16 {
                let p = c.point_at(f64::from(i) / 16.0);
                pts.push(Coord {
                    x: p[0] * MM,
                    y: p[1] * MM,
                });
            }
        }
    }
    LineString::new(pts)
}

/// An OPO plan area (a tree of areas, unions and differences) worked out as polygons.
pub fn area(p: &Profile) -> MultiPolygon<f64> {
    match p {
        Profile::Area { outer, holes } => MultiPolygon(vec![Polygon::new(
            ring(outer),
            holes.iter().map(ring).collect(),
        )]),
        Profile::Union { of } => of
            .iter()
            .map(area)
            .fold(MultiPolygon(Vec::new()), |a, b| a.union(&b)),
        Profile::Difference { from, minus } => minus
            .iter()
            .map(area)
            .fold(area(from), |a, b| a.difference(&b)),
    }
}

/// Closed Curva polylines around polygons, for a hatch (even-odd fill).
pub fn hatch_loops(shape: &MultiPolygon<f64>) -> Vec<Curve> {
    let mut out = Vec::new();
    for poly in &shape.0 {
        for ls in std::iter::once(poly.exterior()).chain(poly.interiors()) {
            let mut pts: Vec<[f64; 3]> = ls.coords().map(|c| [c.x, c.y, 0.0]).collect();
            if pts.len() > 1 && pts.first() == pts.last() {
                pts.pop();
            }
            if pts.len() >= 3 {
                if let Ok(c) = Curve::polyline(pts, true) {
                    out.push(c);
                }
            }
        }
    }
    out
}
