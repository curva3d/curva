//! Face ties on the faces that a picked move does not pick. Such a face is found again by its place
//! in the world, not by its pose from the solid's centroid, which a picked move can shift. A face
//! no moved point is on keeps its centre too (its plane and centre, within the file's tolerance).
//! A face with some moved points keeps only its plane, since its centre moves with them.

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

/// A face tie on a face that a picked move does not pick: the tie's object and slot, the solid,
/// the face's number before the move, the face's place before the move, and whether some of its
/// corners moved (then only its plane is kept).
#[derive(Clone, Copy, Debug)]
pub(crate) struct UntouchedFaceTie {
    object: u64,
    slot: usize,
    solid: u64,
    face: usize,
    place: WorldFace,
    in_plane: bool,
}

/// `a` · `b`.
fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

/// The place in the world of face `face` of `body`: its centre is the mean of its corners. `None`
/// when it has no corners.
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
/// (the same offset along the normal) and, unless `plane_only`, its centre within `tolerance`.
fn same_place(now: WorldFace, held: WorldFace, tolerance: f64, plane_only: bool) -> bool {
    let alike = dot(now.normal, held.normal) >= SAME_DIRECTION;
    let same_plane =
        (dot(held.normal, now.centre) - dot(held.normal, held.centre)).abs() <= tolerance;
    let same_centre = plane_only || curva_kernel::gap(now.centre, held.centre) <= tolerance;
    alike && same_plane && same_centre
}

/// The face to keep among `matches` (face number and distance of its centre from the kept one).
/// A face kept by its plane alone is kept only when it is the one face in that plane, or the one
/// with the old number. A face kept by its centre too is the old number, else the nearest.
fn pick_face(matches: &[(usize, f64)], held: &UntouchedFaceTie) -> Option<usize> {
    let old = matches
        .iter()
        .find(|(face, _)| *face == held.face)
        .map(|(face, _)| *face);
    match (held.in_plane, matches) {
        (true, [(only, _)]) => Some(*only),
        (true, _) => old,
        (false, _) => old.or_else(|| {
            matches
                .iter()
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(face, _)| *face)
        }),
    }
}

/// The face of `body` that `held` is now, with its pose taken now. `None` when no face of `body`
/// is in the place `held` was (or, for a face with moved points, in its plane, uniquely).
fn face_in_place(
    body: &Body,
    held: &UntouchedFaceTie,
    tolerance: f64,
) -> Option<(usize, FacePose)> {
    let count = body.face_count().ok()?;
    let mut matches: Vec<(usize, f64)> = Vec::new();
    for face in 0..count {
        let Some(now) = world_face(body, face) else {
            continue;
        };
        if same_place(now, held.place, tolerance, held.in_plane) {
            matches.push((face, curva_kernel::gap(now.centre, held.place.centre)));
        }
    }
    let face = pick_face(&matches, held)?;
    Some((face, face_pose(body, face)?))
}

impl Document {
    /// The face ties, on solids that the `moving` points belong to, whose face is not one of the
    /// `picked` faces (`(solid, face number)`, which `carry_picked_face_marks` moves). `moving`
    /// pairs each solid with the numbers of its corners that a picked move moves, as the solid is
    /// before the move.
    pub(crate) fn untouched_face_ties(
        &self,
        moving: &[(u64, Vec<usize>)],
        picked: &[(u64, usize)],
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
                if picked.contains(&(tie.object, face)) {
                    continue;
                }
                let corners = body.corners_of_faces(&[face]).unwrap_or_default();
                let in_plane = corners.iter().any(|corner| moved.contains(corner));
                let Some(place) = world_face(body, face) else {
                    continue;
                };
                held.push(UntouchedFaceTie {
                    object: object.id,
                    slot,
                    solid: tie.object,
                    face,
                    place,
                    in_plane,
                });
            }
        }
        held
    }

    /// Gives each of `held` its face again, after a picked move: the face in its place, with its
    /// pose taken now, so the tie holds. A tie whose face is in no such place is untied, with the
    /// notice a lost tie gets.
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
