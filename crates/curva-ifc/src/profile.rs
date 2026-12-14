//! A wall's outline as its IFC profile: straight outlines as one closed polyline, outlines with
//! arcs as a composite of B-spline curves.

use super::*;

/// A footprint extruded up: its outer boundary as a composite of exact B-spline curves (rational
/// where they are arcs), in the wall's frame, which the wall's placement already sets.
pub(crate) fn extruded_outline(w: &mut Writer, footprint: &Footprint, height: f64) -> u32 {
    let boundary = match straight_loop(&footprint.curves) {
        Some(points) => {
            let points: Vec<Arg> = points.iter().map(|p| Arg::Ref(point(w, p))).collect();
            w.add("IFCPOLYLINE", &[Arg::List(points)])
        }
        None => composite_boundary(w, footprint),
    };
    let profile = w.add(
        "IFCARBITRARYCLOSEDPROFILEDEF",
        &[Arg::Enum("AREA"), Arg::Nil, Arg::Ref(boundary)],
    );
    let origin = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let up = direction(w, &[0.0, 0.0, 1.0]);
    w.add(
        "IFCEXTRUDEDAREASOLID",
        &[
            Arg::Ref(profile),
            Arg::Ref(origin),
            Arg::Ref(up),
            Arg::Real(height),
        ],
    )
}

/// The outline as straight segments, closed: its corners in order, the first one again at the end.
/// None when any curve is not a straight segment, or the segments do not join into one loop.
fn straight_loop(curves: &[Nurbs]) -> Option<Vec<[f64; 2]>> {
    let mut corners: Vec<[f64; 2]> = Vec::new();
    for curve in curves {
        let straight = curve.degree == 1
            && curve.points.len() == 2
            && curve.weights.iter().all(|wt| (wt - 1.0).abs() <= 1e-12);
        if !straight {
            return None;
        }
        let (a, b) = (curve.points[0], curve.points[1]);
        match corners.last() {
            None => corners.push(a),
            Some(last) => {
                if (last[0] - a[0]).abs() > 1e-6 || (last[1] - a[1]).abs() > 1e-6 {
                    return None;
                }
            }
        }
        corners.push(b);
    }
    let (first, last) = (corners.first()?, corners.last()?);
    let closed = corners.len() >= 4
        && (first[0] - last[0]).abs() <= 1e-6
        && (first[1] - last[1]).abs() <= 1e-6;
    closed.then_some(corners)
}

/// The outline as a composite of its curves (for outlines with arcs).
fn composite_boundary(w: &mut Writer, footprint: &Footprint) -> u32 {
    let segments: Vec<Arg> = footprint
        .curves
        .iter()
        .map(|curve| {
            let parent = nurbs_curve(w, curve);
            let segment = w.add(
                "IFCCOMPOSITECURVESEGMENT",
                &[Arg::Enum("CONTINUOUS"), Arg::Enum("T"), Arg::Ref(parent)],
            );
            Arg::Ref(segment)
        })
        .collect();
    w.add("IFCCOMPOSITECURVE", &[Arg::List(segments), Arg::Enum("F")])
}
