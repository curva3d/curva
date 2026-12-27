//! Ties to a face of a solid. A face is tied by its number and also by its centre and direction,
//! so a rebuild that renumbers the faces still finds the tied one, and a tie whose face is gone
//! is untied (with the notice `refresh_ties` gives).

use super::{Place, Tie};
use crate::Document;
use crate::Shape;
use curva_kernel::{Body, Point};
use serde::{Deserialize, Serialize};

/// A face's centre and outward direction, kept with a tie to it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacePose {
    /// The point of the face nearest the solid's centroid: its centre for a box.
    pub centre: Point,
    /// The face's outward direction at that point.
    pub direction: Point,
    /// The solid's centroid when the pose was taken. The centre is matched relative to it, so a
    /// solid that moved still has its face found.
    pub origin: Point,
}

/// How far a face's centre may be from the one a tie kept, as a fraction of the solid's size
/// (its diagonal), and still be that face.
const CENTRE_REACH: f64 = 0.01;

/// The least cosine between a face's direction and the one a tie kept for it to be that face:
/// 45 degrees.
const DIRECTION_COSINE: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// The pose of face `face` of `body`, `None` when there is no such face.
#[must_use]
pub fn face_pose(body: &Body, face: usize) -> Option<FacePose> {
    let centroid = body.centroid().ok()?;
    let centre = body.face_closest_point(face, centroid).ok()?;
    let direction = body.face_normal_near(face, centre).ok()?;
    Some(FacePose {
        centre,
        direction,
        origin: centroid,
    })
}

/// `p` moved so that `from` is the origin.
fn offset(p: Point, from: Point) -> Point {
    std::array::from_fn(|i| p[i] - from[i])
}

/// The cosine of the angle between `a` and `b`; 0 when either is zero.
fn cosine(a: Point, b: Point) -> f64 {
    let dot: f64 = (0..3).map(|i| a[i] * b[i]).sum();
    let norms = a.iter().map(|v| v * v).sum::<f64>() * b.iter().map(|v| v * v).sum::<f64>();
    if norms > 0.0 { dot / norms.sqrt() } else { 0.0 }
}

/// The face of `body` that a tie with `want` is on now: among the faces whose centre is within
/// reach of `want`'s and whose direction is within 45 degrees of it, the one with the nearest
/// centre, then the closest direction. `None` when no face is that near and that alike.
fn matching_face(body: &Body, want: FacePose) -> Option<usize> {
    let centroid = body.centroid().ok()?;
    let wanted = offset(want.centre, want.origin);
    let size = body
        .bounds()
        .map_or(0.0, |(low, high)| curva_kernel::gap(low, high));
    let reach = CENTRE_REACH * size;
    let count = body.face_count().ok()?;
    let mut best: Option<(usize, f64, f64)> = None;
    for face in 0..count {
        let Some(pose) = face_pose(body, face) else {
            continue;
        };
        let distance = curva_kernel::gap(offset(pose.centre, centroid), wanted);
        let alike = cosine(pose.direction, want.direction);
        if distance > reach || alike < DIRECTION_COSINE {
            continue;
        }
        if best.is_none_or(|(_, d, c)| (distance, -alike) < (d, -c)) {
            best = Some((face, distance, alike));
        }
    }
    best.map(|(face, _, _)| face)
}

/// The face of `body` a tie is on now: the face its kept pose matches, or, for a tie made before
/// poses were kept, the face its number names. `None` when there is no such face.
#[must_use]
pub fn face_of_tie(body: &Body, tie: &Tie) -> Option<usize> {
    match tie.face {
        Some(want) => matching_face(body, want),
        None => tie.part,
    }
}

impl Document {
    /// A tie to face `face` of the solid `object`, at `at`, with the face's pose kept. `None` when
    /// the object is not a solid.
    #[must_use]
    pub fn face_tie(&self, object: u64, face: usize, at: Point) -> Option<Tie> {
        let Shape::Body(body) = &self.state.object(object)?.shape else {
            return None;
        };
        Some(Tie {
            object,
            part: Some(face),
            place: Place::Face,
            at,
            face: face_pose(body, face),
        })
    }

    /// The tie with its face pose taken again from the face it is on now, so the pose follows the
    /// face as the solid changes. Other ties come back as they are.
    #[must_use]
    pub(crate) fn reposed_tie(&self, tie: Tie) -> Tie {
        let Some(Shape::Body(body)) = self.state.object(tie.object).map(|o| &o.shape) else {
            return tie;
        };
        match (
            tie.place,
            face_of_tie(body, &tie).and_then(|f| face_pose(body, f)),
        ) {
            (Place::Face, Some(pose)) => Tie {
                face: Some(pose),
                ..tie
            },
            _ => tie,
        }
    }
}
