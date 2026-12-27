//! A wall that keeps solids, in plan: its layers' hatches clipped to the wall as it stands after its
//! openings and its solids are cut, and the part of that wall outside the layers hatched in the outer
//! layer's material. Walls with no kept solids keep their layers as they are; this is only used for
//! them when they keep solids (see `builder`).

use curva_document::plan::PlanHatch;
use curva_kernel::{Body, Curve, Point};
use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};

/// The plan cut above a wall's base, in millimetres: the height a plan is drawn at (the same as the
/// plan viewpoint of 1200 mm).
pub const PLAN_CUT_MM: f64 = 1200.0;

/// The even-odd region of closed loops in plan (z is dropped).
fn region_of(loops: &[Curve]) -> MultiPolygon<f64> {
    let mut region = MultiPolygon(Vec::new());
    for curve in loops {
        let Ok(points) = curve.sample() else {
            continue;
        };
        if points.len() < 3 {
            continue;
        }
        let ring: Vec<Coord<f64>> = points.iter().map(|p| Coord { x: p[0], y: p[1] }).collect();
        let shape = MultiPolygon(vec![Polygon::new(LineString::from(ring), Vec::new())]);
        region = region.xor(&shape);
    }
    region
}

/// The loops of a region, each exterior and hole as a closed polyline at height `z`.
fn loops_of(region: &MultiPolygon<f64>, z: f64) -> Vec<Curve> {
    let mut loops = Vec::new();
    for polygon in &region.0 {
        for ring in std::iter::once(polygon.exterior()).chain(polygon.interiors()) {
            let points: Vec<Point> = ring.0.iter().map(|c| [c.x, c.y, z]).collect();
            if points.len() >= 4 {
                if let Ok(curve) = Curve::polyline(points, true) {
                    loops.push(curve);
                }
            }
        }
    }
    loops
}

/// The plan hatches of a wall that keeps solids, given its layers' hatches and its final bodies
/// (openings and solids already cut). Each layer keeps only the part the wall still has; the wall
/// outside all the layers is hatched in the first layer's material. The cut is at `PLAN_CUT_MM` above
/// the wall's lowest point. With no section to clip by, the layers are returned as they are.
#[must_use]
pub fn clipped_hatches(hatches: Vec<PlanHatch>, bodies: &[Body], unit: f64) -> Vec<PlanHatch> {
    // A wall whose solids took all of it has no plan left.
    if bodies.is_empty() {
        return Vec::new();
    }
    let low = bodies
        .iter()
        .filter_map(|b| b.bounds().ok())
        .map(|(lo, _)| lo[2])
        .fold(f64::MAX, f64::min);
    let cut_z = low + PLAN_CUT_MM / unit;
    let sections: Vec<Curve> = bodies
        .iter()
        .flat_map(|b| {
            b.section([0.0, 0.0, cut_z], [0.0, 0.0, 1.0])
                .unwrap_or_default()
        })
        .collect();
    if sections.is_empty() {
        return hatches;
    }
    let wall = region_of(&sections);
    let Some(outer) = hatches.first().cloned() else {
        return hatches;
    };
    let mut out = Vec::new();
    let mut layers = MultiPolygon(Vec::new());
    for hatch in hatches {
        let z = hatch
            .loops
            .first()
            .and_then(|c| c.sample().ok())
            .and_then(|p| p.first().map(|q| q[2]))
            .unwrap_or(cut_z);
        let layer = region_of(&hatch.loops);
        layers = layers.union(&layer);
        let kept = layer.intersection(&wall);
        let loops = loops_of(&kept, z);
        if !loops.is_empty() {
            out.push(PlanHatch { loops, ..hatch });
        }
    }
    let outside = wall.difference(&layers);
    let rest = loops_of(&outside, cut_z);
    if !rest.is_empty() {
        out.push(PlanHatch {
            loops: rest,
            ..outer
        });
    }
    out
}
