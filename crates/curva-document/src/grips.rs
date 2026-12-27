//! Control points shown on curves, and the points of meshes and SubD cages, picked for editing. Which curves show them, and which
//! points are picked, is not saved and not part of undo; moving points is.

use crate::Document;
use curva_kernel::{Curve, KernelError, Point};
use std::collections::BTreeSet;

/// One control point: the object it belongs to and its place in
/// [`Curve::control_points`].
pub type Grip = (u64, usize);

/// The first place of a detail frame's side grips: four of them, after its four corners, the
/// `k`th at the middle of the side from corner `k` to corner `k + 1`. Picking one moves that side.
pub const FRAME_SIDE: usize = 4;

/// The points an object shows with PointsOn: a curve's control points, a mesh's points, a SubD's
/// cage points (#563); none for other objects.
fn points_of(shape: &crate::Shape) -> Vec<Point> {
    match shape {
        crate::Shape::Curve(curve) => curve.control_points().unwrap_or_default(),
        crate::Shape::Mesh(mesh) => mesh.vertices().to_vec(),
        crate::Shape::SubD(subd) => subd.cage().vertices().to_vec(),
        // A text label's origin, so a space's label can be dragged and keeps where it was put.
        crate::Shape::Annotation(crate::annotation::Annotation::Text(text)) => vec![text.origin],
        // A one-face surface's control net, row by row, as Rhino 8 shows it (#768).
        crate::Shape::Body(body) => body
            .control_net()
            .map(|(_, _, points)| points)
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

impl Document {
    /// Shows the control points of these objects, leaving out those that have none.
    /// Returns how many objects now show them.
    pub fn points_on(&mut self, ids: &[u64]) -> usize {
        let editable: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id) && !points_of(&o.shape).is_empty())
            .map(|o| o.id)
            .collect();
        self.showing_points.extend(editable.iter().copied());
        editable.len()
    }

    /// Hides every control point and forgets which were picked.
    pub fn points_off(&mut self) {
        self.showing_points.clear();
        self.grip_selection.clear();
    }

    /// The objects showing their control points that still exist, in id order.
    #[must_use]
    pub fn showing_points(&self) -> Vec<u64> {
        self.existing(&self.showing_points.iter().copied().collect::<Vec<_>>())
    }

    /// Every control point on show, with where it is.
    #[must_use]
    pub fn shown_grips(&self) -> Vec<(Grip, Point)> {
        self.state
            .objects
            .iter()
            .filter(|o| !o.hidden && self.showing_points.contains(&o.id))
            .flat_map(|o| {
                let mut shown: Vec<(Grip, Point)> = points_of(&o.shape)
                    .into_iter()
                    .chain(crate::room_spaces::room_point_of(o))
                    .enumerate()
                    .map(|(index, at)| ((o.id, index), at))
                    .collect();
                if self.detail_of(o.id).is_some() && shown.len() == FRAME_SIDE {
                    for side in 0..FRAME_SIDE {
                        let (a, b) = (shown[side].1, shown[(side + 1) % FRAME_SIDE].1);
                        let middle = std::array::from_fn(|k| (a[k] + b[k]) / 2.0);
                        shown.push(((o.id, FRAME_SIDE + side), middle));
                    }
                }
                shown
            })
            .collect()
    }

    /// Whether a grip is the middle of a detail frame's side, not one of its corners.
    #[must_use]
    pub fn is_side_grip(&self, grip: Grip) -> bool {
        grip.1 >= FRAME_SIDE && grip.1 < 2 * FRAME_SIDE && self.detail_of(grip.0).is_some()
    }

    /// The grips without the sides of detail frames, which reshape, smooth and remove no point.
    fn corner_grips(&self, grips: &[Grip]) -> Vec<Grip> {
        grips
            .iter()
            .copied()
            .filter(|grip| !self.is_side_grip(*grip))
            .collect()
    }

    /// The picked control points, leaving out any that no longer exist.
    #[must_use]
    pub fn grip_selection(&self) -> Vec<Grip> {
        let shown: BTreeSet<Grip> = self.shown_grips().into_iter().map(|(g, _)| g).collect();
        self.grip_selection
            .iter()
            .copied()
            .filter(|grip| shown.contains(grip))
            .collect()
    }

    /// Replaces the picked control points, ignoring any not on show.
    pub fn select_grips(&mut self, grips: &[Grip]) {
        let shown: BTreeSet<Grip> = self.shown_grips().into_iter().map(|(g, _)| g).collect();
        self.grip_selection = grips
            .iter()
            .copied()
            .filter(|g| shown.contains(g))
            .collect();
    }

    /// The curves as they would be with each picked control point passed through `change`. A
    /// detail frame's picked side moves its two corners across the side, so the frame stays a
    /// rectangle.
    pub fn grips_changed(
        &self,
        grips: &[Grip],
        change: impl Fn(Point) -> Point,
    ) -> Result<Vec<(u64, Curve)>, KernelError> {
        let owners: BTreeSet<u64> = grips.iter().map(|(id, _)| *id).collect();
        self.state
            .objects
            .iter()
            .filter(|o| owners.contains(&o.id))
            .filter_map(|o| o.curve().map(|curve| (o.id, curve)))
            .map(|(id, curve)| {
                let before = curve.control_points()?;
                let frame = self.detail_of(id).is_some();
                let mut points = before.clone();
                for index in 0..points.len() {
                    if grips.contains(&(id, index)) {
                        points[index] = change(before[index]);
                        if frame {
                            rectangle_corner_moved(&mut points, index, &before);
                        }
                    }
                }
                if frame && before.len() == FRAME_SIDE {
                    for side in 0..FRAME_SIDE {
                        if grips.contains(&(id, FRAME_SIDE + side)) {
                            let a = side;
                            let b = (side + 1) % FRAME_SIDE;
                            let middle: Point =
                                std::array::from_fn(|k| (before[a][k] + before[b][k]) / 2.0);
                            let moved = change(middle);
                            // Across the side only: x for a vertical side, y for a horizontal one.
                            let axis = if (before[a][0] - before[b][0]).abs() < 1e-9 {
                                0
                            } else {
                                1
                            };
                            let shift = moved[axis] - middle[axis];
                            points[a][axis] = before[a][axis] + shift;
                            points[b][axis] = before[b][axis] + shift;
                        }
                    }
                }
                Ok((id, curve.with_control_points(points)?))
            })
            .collect()
    }

    /// Every object with picked points as it would be with each passed through `change`: curves by
    /// their control points, meshes by their points and SubDs by their cage points (#563).
    pub fn grips_reshaped(
        &self,
        grips: &[Grip],
        change: impl Fn(Point) -> Point,
    ) -> Result<Vec<(u64, crate::Shape)>, KernelError> {
        let mut made: Vec<(u64, crate::Shape)> = self
            .grips_changed(grips, &change)?
            .into_iter()
            .map(|(id, curve)| (id, crate::Shape::Curve(curve)))
            .collect();
        for (id, indices) in Self::by_owner(&self.corner_grips(grips)) {
            let Some(object) = self.state.object(id) else {
                continue;
            };
            let moved = |points: &[Point]| -> Vec<(u32, Point)> {
                indices
                    .iter()
                    .filter_map(|&i| Some((u32::try_from(i).ok()?, change(*points.get(i)?))))
                    .collect()
            };
            match &object.shape {
                crate::Shape::Mesh(mesh) => {
                    // A mesh's grips move its points by place, as Rhino's do, so a mesh unwelded at
                    // its hard edges moves together rather than tearing open.
                    let all = mesh.vertices();
                    let picked = indices.iter().filter_map(|i| u32::try_from(*i).ok());
                    let moves: Vec<(u32, Point)> =
                        crate::part_moves::with_same_places(all, picked.collect())
                            .into_iter()
                            .filter_map(|i| Some((i, change(*all.get(i as usize)?))))
                            .collect();
                    made.push((id, crate::Shape::Mesh(mesh.with_points_moved(&moves))));
                }
                crate::Shape::SubD(subd) => made.push((
                    id,
                    crate::Shape::SubD(subd.with_cage_points_moved(&moved(subd.cage().vertices()))),
                )),
                crate::Shape::Annotation(crate::annotation::Annotation::Text(text))
                    if indices.contains(&0) =>
                {
                    let mut label = text.clone();
                    label.origin = change(text.origin);
                    made.push((
                        id,
                        crate::Shape::Annotation(crate::annotation::Annotation::Text(label)),
                    ));
                }
                crate::Shape::Body(body) => {
                    // Grip i of a surface is row i / columns, column i % columns of its net.
                    let (_, cols, points) = body.control_net()?;
                    let moves: Vec<((usize, usize), Point)> = indices
                        .iter()
                        .filter_map(|&i| Some(((i / cols, i % cols), change(*points.get(i)?))))
                        .collect();
                    made.push((id, crate::Shape::Body(body.with_net_moved(&moves)?)));
                }
                _ => {}
            }
        }
        Ok(made)
    }

    /// The control points of each object among `grips`, by object.
    fn by_owner(grips: &[Grip]) -> Vec<(u64, Vec<usize>)> {
        let mut owners: Vec<(u64, Vec<usize>)> = Vec::new();
        for &(id, index) in grips {
            match owners.iter_mut().find(|(owner, _)| *owner == id) {
                Some((_, indices)) => indices.push(index),
                None => owners.push((id, vec![index])),
            }
        }
        owners
    }

    /// The curves as they would be with each picked control point evened out by `factor`.
    pub fn grips_smoothed(
        &self,
        grips: &[Grip],
        factor: f64,
        axes: [bool; 3],
    ) -> Result<Vec<(u64, Curve)>, KernelError> {
        Self::by_owner(&self.corner_grips(grips))
            .into_iter()
            .filter_map(|(id, indices)| self.curve(id).map(|curve| (id, curve, indices)))
            .map(|(id, curve, indices)| Ok((id, curve.smoothed_along(&indices, factor, axes)?)))
            .collect()
    }

    /// The curves as they would be without the picked control points.
    pub fn grips_removed(&self, grips: &[Grip]) -> Result<Vec<(u64, Curve)>, KernelError> {
        Self::by_owner(&self.corner_grips(grips))
            .into_iter()
            .filter_map(|(id, indices)| self.curve(id).map(|curve| (id, curve, indices)))
            .map(|(id, mut curve, mut indices)| {
                // From the last, so that the places of those still to go do not shift.
                indices.sort_unstable();
                indices.dedup();
                for index in indices.into_iter().rev() {
                    curve = curve.without_control_point(index)?;
                }
                Ok((id, curve))
            })
            .collect()
    }

    fn curve(&self, id: u64) -> Option<Curve> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.curve().cloned())
    }

    /// The editable curve passing within `reach` of `at`, preferring one that shows its
    /// control points, for commands that pick a place on a curve.
    #[must_use]
    pub fn editable_curve_at(&self, at: Point, reach: f64) -> Option<(u64, Curve)> {
        let near: Vec<&crate::Object> = self
            .state
            .objects
            .iter()
            .filter(|o| !o.hidden && o.curve().is_some_and(|c| c.control_points().is_ok()))
            .filter(|o| {
                o.curve().is_some_and(|c| {
                    c.closest_point(at)
                        .is_ok_and(|p| curva_kernel::gap(p, at) <= reach)
                })
            })
            .map(|o| &**o)
            .collect();
        near.iter()
            .find(|o| self.showing_points.contains(&o.id))
            .or_else(|| near.first())
            .and_then(|o| Some((o.id, o.curve()?.clone())))
    }
}

/// A detail's frame stays a rectangle: when its corner `index` moves, the two
/// corners beside it follow along the sides that meet there, so the opposite corner stays put.
/// Anything other than four points is left as it is.
fn rectangle_corner_moved(points: &mut [Point], index: usize, before: &[Point]) {
    if points.len() != 4 || before.len() != 4 || index >= 4 {
        return;
    }
    let moved = points[index];
    for neighbour in [(index + 3) % 4, (index + 1) % 4] {
        // The side shared with the corner is vertical when their x is the same, else horizontal.
        // Both are compared as they were before the drag, so corners moved earlier do not count.
        if (before[neighbour][0] - before[index][0]).abs() < 1e-9 {
            points[neighbour][0] = moved[0];
        } else {
            points[neighbour][1] = moved[1];
        }
    }
}

#[cfg(test)]
mod rectangle_tests {
    use super::rectangle_corner_moved;

    #[test]
    fn pulling_a_corner_of_a_detail_frame_keeps_it_a_rectangle() {
        // Corners in order: low-left, low-right, high-right, high-left.
        let mut points = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 5.0, 0.0],
            [0.0, 5.0, 0.0],
        ];
        let original = points.clone();
        points[2] = [12.0, 7.0, 0.0];
        rectangle_corner_moved(&mut points, 2, &original);
        assert_eq!(
            points[1],
            [12.0, 0.0, 0.0],
            "the side to the right follows in x"
        );
        assert_eq!(points[3], [0.0, 7.0, 0.0], "the side on top follows in y");
        assert_eq!(points[0], [0.0, 0.0, 0.0], "the opposite corner stays put");
    }

    #[test]
    fn picking_both_corners_of_a_side_moves_that_side_alone() {
        // Corners in order: low-left, low-right, high-right, high-left; the right side moves 3 to
        // the right. Both picked corners are moved as grips_changed does, one after the other.
        let before = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 5.0, 0.0],
            [0.0, 5.0, 0.0],
        ];
        let mut points = before.clone();
        for index in [1, 2] {
            points[index] = [before[index][0] + 3.0, before[index][1], 0.0];
            rectangle_corner_moved(&mut points, index, &before);
        }
        assert_eq!(points[0], [0.0, 0.0, 0.0], "the left side stays put");
        assert_eq!(points[3], [0.0, 5.0, 0.0], "the left side stays put");
        assert_eq!(points[1], [13.0, 0.0, 0.0]);
        assert_eq!(points[2], [13.0, 5.0, 0.0]);
    }

    #[test]
    fn a_frame_that_is_not_four_points_is_left_as_it_is() {
        let mut points = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]];
        let original = points.clone();
        points[1] = [3.0, 0.0, 0.0];
        rectangle_corner_moved(&mut points, 1, &original);
        assert_eq!(points[2], [1.0, 1.0, 0.0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picked_cage_and_mesh_points_move_and_nothing_else() {
        let mut doc = Document::default();
        let frame = curva_mesh::Frame::world();
        let a = doc.add_shape(crate::Shape::SubD(curva_mesh::SubD::subd_box(
            &frame,
            [2.0; 3],
            [1, 1, 1],
        )));
        let b = doc.add_shape(crate::Shape::Mesh(curva_mesh::Mesh::mesh_box(
            &frame,
            [2.0; 3],
            [1, 1, 1],
        )));
        doc.points_on(&[a, b]);
        let made = doc
            .grips_reshaped(&[(a, 0), (b, 1)], |p| [p[0], p[1], p[2] + 5.0])
            .unwrap();
        assert_eq!(made.len(), 2);
        for (id, shape) in made {
            let (points, moved) = match &shape {
                crate::Shape::SubD(subd) => (subd.cage().vertices().to_vec(), 0),
                crate::Shape::Mesh(mesh) => (mesh.vertices().to_vec(), 1),
                _ => panic!("unexpected shape"),
            };
            let before = match &doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .unwrap()
                .shape
            {
                crate::Shape::SubD(subd) => subd.cage().vertices().to_vec(),
                crate::Shape::Mesh(mesh) => mesh.vertices().to_vec(),
                _ => unreachable!(),
            };
            let corner = before.iter().filter(|q| **q == before[moved]).count();
            assert_eq!(
                corner,
                if moved == 1 { 3 } else { 1 },
                "copies of the picked point"
            );
            for (k, (p, q)) in points.iter().zip(&before).enumerate() {
                // A mesh box is unwelded as in Rhino 8, so its corner has a vertex per side: all
                // of them move together, as Rhino moves the corner whole.
                let lift = if q == &before[moved] { 5.0 } else { 0.0 };
                assert!((p[2] - q[2] - lift).abs() < 1e-12, "point {k} of {id}");
            }
        }
    }

    #[test]
    fn a_subd_shows_its_cage_points_and_a_mesh_its_points() {
        let mut doc = Document::default();
        let frame = curva_mesh::Frame::world();
        let subd = curva_mesh::SubD::subd_box(&frame, [2.0; 3], [1, 1, 1]);
        let cage = subd.cage().vertices().len();
        let a = doc.add_shape(crate::Shape::SubD(subd));
        let mesh = curva_mesh::Mesh::mesh_box(&frame, [2.0; 3], [1, 1, 1]);
        let points = mesh.vertices().len();
        let b = doc.add_shape(crate::Shape::Mesh(mesh));
        assert_eq!(doc.points_on(&[a, b]), 2);
        let shown = doc.shown_grips();
        assert_eq!(shown.iter().filter(|((id, _), _)| *id == a).count(), cage);
        assert_eq!(shown.iter().filter(|((id, _), _)| *id == b).count(), points);
        doc.select_grips(&[(a, 0)]);
        assert_eq!(doc.grip_selection(), vec![(a, 0)]);
    }

    fn square() -> Curve {
        Curve::polyline(
            vec![[0.0; 3], [4.0, 0.0, 0.0], [4.0, 4.0, 0.0], [0.0, 4.0, 0.0]],
            true,
        )
        .unwrap()
    }

    #[test]
    fn points_show_only_on_curves_that_have_them() {
        let mut doc = Document::default();
        let a = doc.add(square());
        let dot = doc.add(Curve::Point { at: [1.0; 3] });
        assert_eq!(doc.points_on(&[a, dot]), 1);
        assert_eq!(doc.shown_grips().len(), 4);
        doc.select_grips(&[(a, 2), (dot, 0), (a, 9)]);
        assert_eq!(doc.grip_selection(), [(a, 2)]);
        doc.points_off();
        assert!(doc.shown_grips().is_empty() && doc.grip_selection().is_empty());
    }

    #[test]
    fn moving_picked_points_changes_only_them() {
        let mut doc = Document::default();
        let a = doc.add(square());
        doc.points_on(&[a]);
        let changed = doc
            .grips_changed(&[(a, 2)], |p| [p[0] + 1.0, p[1], p[2]])
            .unwrap();
        let points = changed[0].1.control_points().unwrap();
        assert_eq!(points[2], [5.0, 4.0, 0.0]);
        assert_eq!(points[1], [4.0, 0.0, 0.0]);
    }
}
