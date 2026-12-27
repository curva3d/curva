//! Ties to a face of a solid. A face is tied by its number and also by its centre and direction,
//! so a rebuild that renumbers the faces still finds the tied one, and a tie whose face is gone
//! is untied (with the notice `refresh_ties` gives).

use super::{Place, Tie, is_mark, say_lost, tied_points, with_tied_points};
use crate::Document;
use crate::Object;
use crate::Shape;
use curva_kernel::{Body, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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

/// How far a face's centre may be from the kept one: a fraction of the solid's size.
fn reach_of(body: &Body) -> f64 {
    let size = body
        .bounds()
        .map_or(0.0, |(low, high)| curva_kernel::gap(low, high));
    CENTRE_REACH * size
}

/// How a face's pose matches the one a tie kept, as `(distance, cosine)`, when its centre is
/// within `reach` of the kept centre (both measured from the solid's centroid) and its direction
/// within 45 degrees of the kept direction; `None` otherwise.
fn likeness(pose: &FacePose, centroid: Point, want: FacePose, reach: f64) -> Option<(f64, f64)> {
    let distance = curva_kernel::gap(
        offset(pose.centre, centroid),
        offset(want.centre, want.origin),
    );
    let alike = cosine(pose.direction, want.direction);
    (distance <= reach && alike >= DIRECTION_COSINE).then_some((distance, alike))
}

/// Whether face `face` of `body` still has the pose a tie kept.
fn kept_face(body: &Body, face: usize, want: FacePose) -> bool {
    let (Ok(centroid), Some(pose)) = (body.centroid(), face_pose(body, face)) else {
        return false;
    };
    likeness(&pose, centroid, want, reach_of(body)).is_some()
}

/// The face of `body` that a tie with `want` is on now: among the faces whose centre is within
/// reach of `want`'s and whose direction is within 45 degrees of it, the one with the nearest
/// centre, then the closest direction. `None` when no face is that near and that alike.
fn matching_face(body: &Body, want: FacePose) -> Option<usize> {
    let centroid = body.centroid().ok()?;
    let reach = reach_of(body);
    let count = body.face_count().ok()?;
    let mut best: Option<(usize, f64, f64)> = None;
    for face in 0..count {
        let Some(pose) = face_pose(body, face) else {
            continue;
        };
        let Some((distance, alike)) = likeness(&pose, centroid, want, reach) else {
            continue;
        };
        if best.is_none_or(|(_, d, c)| (distance, -alike) < (d, -c)) {
            best = Some((face, distance, alike));
        }
    }
    best.map(|(face, _, _)| face)
}

/// The face of `body` a tie is on now. A tie whose face number still has its kept pose keeps
/// that number (a move or a turn keeps the numbers, and the pose was carried through it); when
/// the number has a different face, as after a rebuild, the face is found by its pose. A tie
/// made before poses were kept uses the face's number. `None` when there is no such face.
#[must_use]
pub fn face_of_tie(body: &Body, tie: &Tie) -> Option<usize> {
    match (tie.face, tie.part) {
        (Some(want), Some(part)) if kept_face(body, part, want) => Some(part),
        (Some(want), _) => matching_face(body, want),
        (None, part) => part,
    }
}

/// `pose` taken through `map`, which moves a point: the centre and origin move, and the direction
/// is what `map` makes of a unit step from the origin.
fn carried_pose(pose: FacePose, map: &dyn Fn(Point) -> Point) -> FacePose {
    let origin = map(pose.origin);
    let stepped = map(std::array::from_fn(|i| pose.origin[i] + pose.direction[i]));
    FacePose {
        centre: map(pose.centre),
        direction: std::array::from_fn(|i| stepped[i] - origin[i]),
        origin,
    }
}

/// Whether `tie` is a face tie to a solid that is among the `moved` objects.
fn carries(tie: &Tie, moved: &BTreeSet<u64>) -> bool {
    tie.place == Place::Face && moved.contains(&tie.object)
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

    /// Replaces object `id`'s shape with `shape`, which is its shape taken through `map` (a
    /// stretch): its face ties are carried through `map` as a move's are, so a tie stays on its face.
    pub fn replace_shape_mapped(&mut self, id: u64, shape: Shape, map: &dyn Fn(Point) -> Point) {
        self.replace_shape(id, shape);
        self.carry_face_ties(&BTreeSet::from([id]), map);
    }

    /// Gives each copy the face ties its original had. A tie to a face of a solid that was copied
    /// too points at that solid's copy, its pose taken through `map` as the copy is. A tie to a
    /// solid that was not copied is dropped, with the notice a tie whose object is gone gets. Other
    /// ties are not given to copies, as before. `made` pairs each original with its copy.
    pub(crate) fn copy_face_ties(&mut self, made: &[(u64, u64)], map: &dyn Fn(Point) -> Point) {
        let (mut lost, mut marks) = (0, 0);
        for &(original, copy) in made {
            let Some(source) = self.state.object(original) else {
                continue;
            };
            let ties = source.ties.clone();
            let mark = matches!(&source.shape, Shape::Annotation(a) if is_mark(a));
            if ties.iter().all(Option::is_none) {
                continue;
            }
            let mut kept: Vec<Option<Tie>> = Vec::with_capacity(ties.len());
            for tie in &ties {
                let face_tie = tie.filter(|tie| tie.place == Place::Face);
                kept.push(face_tie.and_then(|tie| {
                    let solid = made
                        .iter()
                        .find(|(old, _)| *old == tie.object)
                        .map(|(_, new)| *new);
                    if solid.is_none() {
                        if mark { marks += 1 } else { lost += 1 }
                    }
                    solid.map(|solid| Tie {
                        object: solid,
                        at: map(tie.at),
                        face: tie.face.map(|pose| carried_pose(pose, map)),
                        ..tie
                    })
                }));
            }
            self.set_ties(copy, kept);
        }
        say_lost(lost, marks);
    }

    /// Carries the face ties to the solids in `moved` through a move or turn, which `map` makes
    /// of a point. The tie keeps its face's number and its pose moves with the solid. A tied point
    /// that is not itself moved is moved here, so the tie holds and the point stays on the face.
    pub(crate) fn carry_face_ties(&mut self, moved: &BTreeSet<u64>, map: &dyn Fn(Point) -> Point) {
        for object in &mut self.state.objects {
            if !object.ties.iter().flatten().any(|tie| carries(tie, moved)) {
                continue;
            }
            let owner_moved = moved.contains(&object.id);
            let object = std::sync::Arc::make_mut(object);
            if !owner_moved {
                move_tied_points(object, moved, map);
            }
            for tie in object.ties.iter_mut().flatten() {
                if carries(tie, moved) {
                    tie.at = map(tie.at);
                    tie.face = tie.face.map(|pose| carried_pose(pose, map));
                }
            }
        }
    }
}

/// A mark whose face tie is to a face that was picked: the mark's object, the slot of its tied
/// point, and the solid and face it is on, as the solid is before the picked points move.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PickedFaceMark {
    mark: u64,
    slot: usize,
    solid: u64,
    face: usize,
}

impl Document {
    /// The marks tied to a face among `picked` (object id and face number), found on the solids as
    /// they are now, so before picked points move. Only marks (level and slope marks) are found;
    /// dimensions and other ties are left as they are.
    pub(crate) fn picked_face_marks(&self, picked: &[(u64, usize)]) -> Vec<PickedFaceMark> {
        let mut found = Vec::new();
        for object in &self.state.objects {
            let Shape::Annotation(annotation) = &object.shape else {
                continue;
            };
            if !is_mark(annotation) {
                continue;
            }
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
                let Some(face) = face_of_tie(body, &tie) else {
                    continue;
                };
                if picked.contains(&(tie.object, face)) {
                    found.push(PickedFaceMark {
                        mark: object.id,
                        slot,
                        solid: tie.object,
                        face,
                    });
                }
            }
        }
        found
    }

    /// Moves each mark in `marks` with its face, after the picked points of its solid moved by
    /// `change`: the mark's tied point and its tie go through `change`, and the tie's pose is the
    /// face's pose on the solid as it is now. Other marks are not touched.
    pub(crate) fn carry_picked_face_marks(
        &mut self,
        marks: &[PickedFaceMark],
        change: &dyn Fn(Point) -> Point,
    ) {
        for held in marks {
            let Some(Shape::Body(body)) = self.state.object(held.solid).map(|o| &o.shape) else {
                continue;
            };
            let Some(pose) = face_pose(body, held.face) else {
                continue;
            };
            let Some(object) = self.state.object_mut(held.mark) else {
                continue;
            };
            let object = std::sync::Arc::make_mut(object);
            let Shape::Annotation(annotation) = &object.shape else {
                continue;
            };
            let mut points = tied_points(annotation);
            let Some(point) = points.get_mut(held.slot) else {
                continue;
            };
            *point = change(*point);
            let changed = with_tied_points(annotation, &points);
            object.shape = Shape::Annotation(changed);
            if let Some(Some(tie)) = object.ties.get_mut(held.slot) {
                tie.at = change(tie.at);
                tie.face = Some(pose);
            }
        }
    }
}

/// Moves the points of `object` that are tied to a moved solid, through `map`.
fn move_tied_points(object: &mut Object, moved: &BTreeSet<u64>, map: &dyn Fn(Point) -> Point) {
    let slots: Vec<usize> = object
        .ties
        .iter()
        .enumerate()
        .filter(|(_, tie)| tie.as_ref().is_some_and(|tie| carries(tie, moved)))
        .map(|(slot, _)| slot)
        .collect();
    let Shape::Annotation(annotation) = &object.shape else {
        return;
    };
    let mut points = tied_points(annotation);
    for slot in slots {
        if let Some(point) = points.get_mut(slot) {
            *point = map(*point);
        }
    }
    let changed = with_tied_points(annotation, &points);
    object.shape = Shape::Annotation(changed);
}
