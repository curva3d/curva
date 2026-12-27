//! Face ties on the faces that a picked move leaves where they are. Such a face keeps its place in
//! the world, so it is found again by that place (its plane and its centre, within the file's
//! tolerance), not by its pose from the solid's centroid, which a picked move can shift.

use super::face::{FacePose, face_of_tie, face_pose};
use super::{Place, Tie, is_mark, say_lost};
use crate::{Document, Shape};
use curva_kernel::{Body, Point};

/// How nearly two face normals must agree (their cosine) to be the same direction.
const SAME_DIRECTION: f64 = 1.0 - 1e-6;

/// A face's place in the world: its centre, the mean of its corners, and its outward normal there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WorldFace {
    centre: Point,
    normal: Point,
}

/// A face tie on a face that a picked move leaves where it is: the tie's object and slot, the
/// solid, the face's number before the move, and the face's place before the move.
#[derive(Clone, Copy, Debug)]
pub(crate) struct UntouchedFaceTie {
    object: u64,
    slot: usize,
    solid: u64,
    face: usize,
    place: WorldFace,
}

/// `a` · `b`.
fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// The place in the world of face `face` of `body`: its centre is the mean of its corners, which
/// no picked move other than one that moves the face changes. `None` when it has no corners.
fn world_face(body: &Body, face: usize) -> Option<WorldFace> {
    let corners = body.corners_of_faces(&[face]).ok()?;
    if corners.is_empty() {
        return None;
    }
    let points = body.corner_points().ok()?;
    let mut sum = [0.0; 3];
    for corner in &corners {
        let point = points.get(*corner)?;
        for (total, value) in sum.iter_mut().zip(point) {
            *total += *value;
        }
    }
    let centre = sum.map(|total| total / corners.len() as f64);
    let normal = body.face_normal_near(face, centre).ok()?;
    Some(WorldFace { centre, normal })
}

/// Whether `now` is the face `held` was, by place: the same normal direction, the same plane
/// (the same offset along the normal) and its centre within `tolerance`.
fn same_place(now: WorldFace, held: WorldFace, tolerance: f64) -> bool {
    let alike = dot(now.normal, held.normal) >= SAME_DIRECTION;
    let same_plane =
        (dot(held.normal, now.centre) - dot(held.normal, held.centre)).abs() <= tolerance;
    let same_centre = curva_kernel::gap(now.centre, held.centre) <= tolerance;
    alike && same_plane && same_centre
}

/// The face of `body` that `held` is now, with its pose taken now. Among the faces in the same
/// place as `held`, the one with its old number is kept, else the nearest centre. `None` when no
/// face of `body` is in that place.
fn face_in_place(
    body: &Body,
    held: &UntouchedFaceTie,
    tolerance: f64,
) -> Option<(usize, FacePose)> {
    let count = body.face_count().ok()?;
    let matches: Vec<(usize, f64)> = (0..count)
        .filter_map(|face| {
            let now = world_face(body, face)?;
            same_place(now, held.place, tolerance)
                .then(|| (face, curva_kernel::gap(now.centre, held.place.centre)))
        })
        .collect();
    let (face, _) = matches
        .iter()
        .copied()
        .find(|(face, _)| *face == held.face)
        .or_else(|| matches.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)))?;
    Some((face, face_pose(body, face)?))
}

impl Document {
    /// The face ties, on solids that the `moving` points belong to, whose face none of those points
    /// is on. `moving` pairs each solid with the numbers of its corners that a picked move moves,
    /// as the solid is before the move. Such a face stays where it is.
    pub(crate) fn untouched_face_ties(
        &self,
        moving: &[(u64, Vec<usize>)],
    ) -> Vec<UntouchedFaceTie> {
        let mut held = Vec::new();
        for object in &self.state.objects {
            for (slot, tie) in object.ties.iter().enumerate() {
                let Some(tie) = *tie else {
                    continue;
                };
                if tie.place != Place::Face {
                    continue;
                }
                let Some(Shape::Body(body)) = self.state.object(tie.object).map(|o| &o.shape)
                else {
                    continue;
                };
                let Some((_, moved)) = moving.iter().find(|(id, _)| *id == tie.object) else {
                    continue;
                };
                let Some(face) = face_of_tie(body, &tie) else {
                    continue;
                };
                let corners = body.corners_of_faces(&[face]).unwrap_or_default();
                if corners.iter().any(|corner| moved.contains(corner)) {
                    continue;
                }
                let Some(place) = world_face(body, face) else {
                    continue;
                };
                held.push(UntouchedFaceTie {
                    object: object.id,
                    slot,
                    solid: tie.object,
                    face,
                    place,
                });
            }
        }
        held
    }

    /// Gives each of `held` its face again, after a picked move: the face in the same place, with
    /// its pose taken now, so the tie holds. A tie whose face is in no such place is untied, with
    /// the notice a lost tie gets.
    pub(crate) fn repose_untouched_face_ties(&mut self, held: &[UntouchedFaceTie]) {
        let tolerance = self.state.unit.tolerance();
        let (mut lost, mut marks) = (0, 0);
        for tie in held {
            let found = match self.state.object(tie.solid).map(|o| &o.shape) {
                Some(Shape::Body(body)) => face_in_place(body, tie, tolerance),
                _ => None,
            };
            let mark = self
                .state
                .object(tie.object)
                .is_some_and(|o| matches!(&o.shape, Shape::Annotation(a) if is_mark(a)));
            let Some(current) = self.ties_of(tie.object).get(tie.slot).copied().flatten() else {
                continue;
            };
            let new = match found {
                Some((face, pose)) => Some(Tie {
                    part: Some(face),
                    face: Some(pose),
                    ..current
                }),
                None => {
                    if mark {
                        marks += 1;
                    } else {
                        lost += 1;
                    }
                    None
                }
            };
            let mut ties = self.ties_of(tie.object);
            if let Some(slot) = ties.get_mut(tie.slot) {
                *slot = new;
            }
            self.set_ties(tie.object, ties);
        }
        say_lost(lost, marks);
    }
}
