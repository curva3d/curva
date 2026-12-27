//! Shifts, placements and measures of an import's geometry, in millimetres.

use super::{Outline, Point, Prism};
use crate::body::{Face, Profile};
use crate::model::Frame;
use std::f64::consts::PI;

/// A face with its loops placed in the root frame.
pub(super) fn place_face(face: &Face, frame: &Frame) -> Face {
    Face {
        outer: face.outer.iter().map(|p| frame.apply(*p)).collect(),
        holes: face
            .holes
            .iter()
            .map(|h| h.iter().map(|p| frame.apply(*p)).collect())
            .collect(),
    }
}

/// An extrusion in the root frame: its profile as outlines, and its direction as a unit vector in the
/// root frame. `local` is the position of the profile in the root frame.
pub(super) fn prism_of(
    local: &Frame,
    direction: [f64; 3],
    depth: f64,
    profile: &Profile,
) -> Result<Prism, String> {
    let length = dot(direction, direction).sqrt();
    if length < 1e-12 {
        return Err("an extrusion has a zero direction".to_owned());
    }
    let unit = direction.map(|c| c / length);
    let world = sub(local.apply(unit), local.apply([0.0; 3]));
    let simplified = match profile {
        Profile::Polygon { simplified, .. } => simplified.clone(),
        Profile::Circle { .. } => None,
    };
    let (outer, holes) = match profile {
        Profile::Polygon { outline, holes, .. } => (
            Outline::Polygon(
                outline
                    .iter()
                    .map(|p| local.apply([p[0], p[1], 0.0]))
                    .collect(),
            ),
            holes
                .iter()
                .map(|h| {
                    Outline::Polygon(h.iter().map(|p| local.apply([p[0], p[1], 0.0])).collect())
                })
                .collect(),
        ),
        Profile::Circle { radius, inner } => {
            let centre = local.apply([0.0; 3]);
            let round = |r: f64| Outline::Circle {
                centre,
                radius: r,
                x: local.x,
                y: local.y,
            };
            (round(*radius), inner.iter().map(|r| round(*r)).collect())
        }
    };
    Ok(Prism {
        outer,
        holes,
        direction: world,
        depth,
        simplified,
        clips: Vec::new(),
        cuts: Vec::new(),
    })
}

/// A point moved by `shift` (model units, if any) and scaled to millimetres.
pub(super) fn place_point(p: Point, shift: Option<Point>, to_mm: f64) -> Point {
    let s = shift.unwrap_or([0.0; 3]);
    [
        (p[0] + s[0]) * to_mm,
        (p[1] + s[1]) * to_mm,
        (p[2] + s[2]) * to_mm,
    ]
}

/// Moves and scales a prism to millimetres. The direction is a unit vector and is not scaled.
pub(super) fn move_prism(prism: &mut Prism, shift: Option<Point>, to_mm: f64) {
    move_outline(&mut prism.outer, shift, to_mm);
    for hole in &mut prism.holes {
        move_outline(hole, shift, to_mm);
    }
    prism.depth *= to_mm;
    for clip in &mut prism.clips {
        clip.origin = place_point(clip.origin, shift, to_mm);
        for p in clip.boundary.iter_mut().flatten() {
            *p = place_point(*p, shift, to_mm);
        }
    }
    for cut in &mut prism.cuts {
        cut.corner = place_point(cut.corner, shift, to_mm);
        cut.size = cut.size.map(|c| c * to_mm);
    }
}

/// Moves and scales a face's loops to millimetres.
pub(super) fn move_face(face: &mut Face, shift: Option<Point>, to_mm: f64) {
    for p in face.outer.iter_mut().chain(face.holes.iter_mut().flatten()) {
        *p = place_point(*p, shift, to_mm);
    }
}

pub(super) fn move_outline(outline: &mut Outline, shift: Option<Point>, to_mm: f64) {
    match outline {
        Outline::Polygon(points) => {
            for p in points {
                *p = place_point(*p, shift, to_mm);
            }
        }
        Outline::Circle { centre, radius, .. } => {
            *centre = place_point(*centre, shift, to_mm);
            *radius *= to_mm;
        }
    }
}

/// The area of an outline in square millimetres.
pub(super) fn outline_area(outline: &Outline) -> f64 {
    match outline {
        Outline::Circle { radius, .. } => PI * radius * radius,
        Outline::Polygon(points) => polygon_area(points),
    }
}

/// The area of a planar polygon: half the length of the sum of its corners' cross products.
pub(super) fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    let mut sum = [0.0_f64; 3];
    for i in 0..n {
        let c = cross(points[i], points[(i + 1) % n]);
        sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
    }
    dot(sum, sum).sqrt() / 2.0
}

pub(super) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

