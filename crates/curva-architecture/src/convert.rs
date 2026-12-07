//! OPO's exact geometry (OPO decision 0029) turned into Curva's: NURBS curves one to one,
//! extrusions through Curva's kernel, unions and differences as kernel booleans, and plan areas as
//! closed loops for hatching. OPO works in metres, Curva in millimetres.

use curva_kernel::{Body, Combine, Curve, KernelError};
use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
use opo_engine::{Body as OpoBody, Loop, NurbsCurve, Profile};

/// Millimetres per metre.
pub const MM: f64 = 1000.0;

/// Points taken along each curved edge when a plan area is worked out for hatching. The 3D stays
/// exact; only the hatch outline of a curved layer is made of short straight pieces.
pub const CURVE_SAMPLES: u32 = 32;

fn mm(p: [f64; 3]) -> [f64; 3] {
    [p[0] * MM, p[1] * MM, p[2] * MM]
}

/// One OPO curve as a Curva NURBS curve, exactly: same degree, knots, control points (in
/// millimetres) and weights.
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
    let mut parts = l.0.iter().map(curve).collect::<Result<Vec<_>, _>>()?;
    if parts.len() == 1 {
        return Ok(parts.remove(0));
    }
    Curve::compound(parts)
}

/// What building one OPO solid did.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Report {
    /// Extrusions made.
    pub extrusions: usize,
    /// Booleans run.
    pub booleans: usize,
    /// Cuts the kernel could not make; the solid is kept uncut there.
    pub failed: Vec<String>,
    /// Objects taken from copies built before instead of built again.
    pub reused: usize,
}

/// An OPO solid as a Curva solid, in millimetres. `None` when nothing is left (a cut removed it
/// all). A cut the kernel fails on is skipped and listed in `report`, so one bad opening does not
/// lose the wall.
pub fn body(b: &OpoBody, report: &mut Report) -> Result<Option<Body>, KernelError> {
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
            if len <= 0.0 {
                return Ok(None);
            }
            let dir = direction.map(|d| d / len);
            report.extrusions += 1;
            Body::extruded(&curves, dir, len * MM, true).map(Some)
        }
        OpoBody::Union { of } => {
            let mut acc: Option<Body> = None;
            for part in of {
                let Some(next) = body(part, report)? else {
                    continue;
                };
                acc = Some(match acc {
                    None => next,
                    Some(a) => {
                        report.booleans += 1;
                        match a.combined(&next, Combine::Union)? {
                            Some(joined) => joined,
                            None => next,
                        }
                    }
                });
            }
            Ok(acc)
        }
        OpoBody::Difference { from, minus } => {
            let Some(mut acc) = body(from, report)? else {
                return Ok(None);
            };
            for part in minus {
                let Some(cut) = body(part, report)? else {
                    continue;
                };
                report.booleans += 1;
                match acc.combined(&cut, Combine::Difference) {
                    Ok(Some(left)) => acc = left,
                    Ok(None) => return Ok(None),
                    Err(e) => report.failed.push(e.to_string()),
                }
            }
            Ok(Some(acc))
        }
    }
}

/// The corners of a loop in millimetres: a straight edge's ends, or samples along a curved one.
fn ring(l: &Loop) -> LineString<f64> {
    let mut pts = Vec::new();
    for c in &l.0 {
        if c.degree == 1 {
            pts.extend(c.points.iter().map(|p| Coord {
                x: p[0] * MM,
                y: p[1] * MM,
            }));
        } else {
            for i in 0..=CURVE_SAMPLES {
                let p = c.point_at(f64::from(i) / f64::from(CURVE_SAMPLES));
                pts.push(Coord {
                    x: p[0] * MM,
                    y: p[1] * MM,
                });
            }
        }
    }
    LineString::new(pts)
}

/// An OPO plan area (a tree of areas, unions and differences) worked out as polygons, in
/// millimetres.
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

/// An OPO plan area as closed Curva polylines at z = 0, outer edges and holes alike, ready for a
/// hatch (which fills even-odd).
pub fn hatch_loops(p: &Profile) -> Vec<Curve> {
    let mut out = Vec::new();
    for poly in &area(p).0 {
        for ls in std::iter::once(poly.exterior()).chain(poly.interiors()) {
            let mut pts: Vec<[f64; 3]> = ls.coords().map(|c| [c.x, c.y, 0.0]).collect();
            if pts.len() > 1 && pts.first() == pts.last() {
                pts.pop();
            }
            if pts.len() >= 3
                && let Ok(c) = Curve::polyline(pts, true)
            {
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
        Loop::polygon(&[[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]])
    }

    fn block(x0: f64, y0: f64, x1: f64, y1: f64, h: f64) -> OpoBody {
        OpoBody::Extrusion {
            outer: rect(x0, y0, x1, y1),
            holes: vec![],
            direction: [0.0, 0.0, h],
        }
    }

    fn volume(b: &OpoBody) -> (f64, Report) {
        let mut r = Report::default();
        let v = body(b, &mut r)
            .expect("builds")
            .expect("not empty")
            .volume()
            .expect("volume");
        (v, r)
    }

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    #[test]
    fn a_line_keeps_its_length_in_millimetres() {
        let c = curve(&NurbsCurve::line([0.0, 0.0, 0.0], [3.0, 4.0, 0.0])).expect("curve");
        close(c.length().expect("length"), 5000.0, 1e-9);
    }

    #[test]
    fn a_circle_stays_exact() {
        // Rational arcs carried over unchanged: every point lies on the circle to rounding.
        let c = loop_curve(&Loop::circle([0.0, 0.0], 0.5, 0.0)).expect("circle");
        let pts = c.sample().expect("points");
        assert!(pts.len() > 8);
        for p in pts {
            close(p[0].hypot(p[1]), 500.0, 1e-9);
        }
        // The kernel measures length numerically, to its own accuracy.
        close(c.length().expect("length"), 2.0 * PI * 500.0, 1e-3);
    }

    #[test]
    fn an_extrusion_with_a_hole() {
        let b = OpoBody::Extrusion {
            outer: rect(0.0, 0.0, 2.0, 1.0),
            holes: vec![rect(0.5, 0.25, 1.0, 0.75)],
            direction: [0.0, 0.0, 3.0],
        };
        let (v, r) = volume(&b);
        close(v, (2.0 - 0.25) * 3.0 * 1e9, 1e3);
        assert_eq!(r.extrusions, 1);
    }

    #[test]
    fn a_round_extrusion_is_a_true_cylinder() {
        let b = OpoBody::Extrusion {
            outer: Loop::circle([0.0, 0.0], 0.1, 0.0),
            holes: vec![],
            direction: [0.0, 0.0, 1.0],
        };
        close(volume(&b).0, PI * 0.01 * 1e9, 1e3);
    }

    #[test]
    fn a_wall_with_a_door_opening_cut() {
        // 5 m × 0.2 m × 2.7 m wall, a 0.9 m × 2.1 m opening right through it.
        let wall = OpoBody::Difference {
            from: Box::new(block(0.0, 0.0, 5.0, 0.2, 2.7)),
            minus: vec![block(2.0, -0.1, 2.9, 0.3, 2.1)],
        };
        let (v, r) = volume(&wall);
        close(v, (5.0 * 0.2 * 2.7 - 0.9 * 0.2 * 2.1) * 1e9, 1e4);
        assert_eq!(r.booleans, 1);
        assert!(r.failed.is_empty());
    }

    #[test]
    fn a_union_of_overlapping_blocks() {
        let u = OpoBody::Union {
            of: vec![
                block(0.0, 0.0, 2.0, 1.0, 1.0),
                block(1.0, 0.0, 3.0, 1.0, 1.0),
            ],
        };
        close(volume(&u).0, 3.0 * 1e9, 1e4);
    }

    #[test]
    fn cutting_everything_away_leaves_nothing() {
        let d = OpoBody::Difference {
            from: Box::new(block(0.0, 0.0, 1.0, 1.0, 1.0)),
            minus: vec![OpoBody::Extrusion {
                outer: rect(-1.0, -1.0, 2.0, 2.0),
                holes: vec![],
                direction: [0.0, 0.0, 3.0],
            }],
        };
        let mut r = Report::default();
        assert!(body(&d, &mut r).expect("builds").is_none());
    }

    #[test]
    fn a_layer_area_with_the_opening_cut_out() {
        // A 5 m layer band, 0.1 m thick, with a door's 0.9 m footprint taken out: two pieces.
        let band = Profile::Difference {
            from: Box::new(Profile::Area {
                outer: rect(0.0, 0.0, 5.0, 0.1),
                holes: vec![],
            }),
            minus: vec![Profile::Area {
                outer: rect(2.0, -0.05, 2.9, 0.15),
                holes: vec![],
            }],
        };
        let loops = hatch_loops(&band);
        assert_eq!(loops.len(), 2);
        let total: f64 = loops.iter().map(|c| c.length().expect("length")).sum();
        close(total, 2.0 * (2000.0 + 100.0) + 2.0 * (2100.0 + 100.0), 1e-6);
    }
}
