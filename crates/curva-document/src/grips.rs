//! Control points shown on curves, and the points of meshes and SubD cages, picked for editing. Which curves show them, and which
//! points are picked, is not saved and not part of undo; moving points is.

use crate::Document;
use crate::annotation::Annotation;
use curva_kernel::{Curve, KernelError, Point};
use std::collections::BTreeSet;

/// One control point: the object it belongs to and its place in
/// [`Curve::control_points`].
pub type Grip = (u64, usize);

/// The points an object shows with PointsOn: a curve's control points, a mesh's points, a SubD's
/// cage points (#563); none for other objects.
fn points_of(shape: &crate::Shape) -> Vec<Point> {
    match shape {
        crate::Shape::Curve(curve) => curve.control_points().unwrap_or_default(),
        crate::Shape::Mesh(mesh) => mesh.vertices().to_vec(),
        crate::Shape::SubD(subd) => subd.cage().vertices().to_vec(),
        // A one-face surface's control net, row by row, as Rhino 8 shows it (#768).
        crate::Shape::Body(body) => body
            .control_net()
            .map(|(_, _, points)| points)
            .unwrap_or_default(),
        crate::Shape::Annotation(annotation) => annotation_points(annotation),
        _ => Vec::new(),
    }
}

/// The grip points of an annotation: a linear dimension's two measured points and its line point
/// (grips 0, 1 and 2), a text's origin (0), a leader's points in order. Others have none.
fn annotation_points(annotation: &Annotation) -> Vec<Point> {
    match annotation {
        Annotation::Dimension(d) => vec![d.first, d.second, d.line],
        Annotation::Text(t) => {
            let mut points = vec![t.origin];
            // A table's column edges, after its origin: each one moves its column's width.
            points.extend(column_edges(t));
            points
        }
        Annotation::Leader(l) => l.points.clone(),
        _ => Vec::new(),
    }
}

/// The right edge of each column of a table text, along its first line, from the origin.
fn column_edges(text: &crate::annotation::Text) -> Vec<Point> {
    let mut at = 0.0_f64;
    text.columns
        .iter()
        .map(|column| {
            at += column.width;
            std::array::from_fn(|i| text.origin[i] + text.x[i] * at)
        })
        .collect()
}

/// The annotation with the grips in `moves` (grip index, new point) put at their new points, or
/// `None` for an annotation that has no grips.
fn annotation_moved(annotation: &Annotation, moves: &[(usize, Point)]) -> Option<Annotation> {
    let moved = |index: usize| {
        moves
            .iter()
            .rev()
            .find(|(i, _)| *i == index)
            .map(|(_, p)| *p)
    };
    let mut made = annotation.clone();
    match &mut made {
        Annotation::Dimension(d) => {
            if let Some(p) = moved(0) {
                d.first = p;
            }
            if let Some(p) = moved(1) {
                d.second = p;
            }
            if let Some(p) = moved(2) {
                d.line = p;
            }
        }
        Annotation::Text(t) => {
            if let Some(p) = moved(0) {
                t.origin = p;
            }
            // A column edge moves its own column: its width becomes the distance to the edge from
            // the column's start, along the text.
            for index in 1..=t.columns.len() {
                if let Some(p) = moved(index) {
                    let before: f64 = t.columns[..index - 1].iter().map(|c| c.width).sum();
                    let reach: f64 = (0..3).map(|i| (p[i] - t.origin[i]) * t.x[i]).sum();
                    t.columns[index - 1].width = (reach - before).max(1e-6);
                }
            }
        }
        Annotation::Leader(l) => {
            for (i, point) in l.points.iter_mut().enumerate() {
                if let Some(p) = moved(i) {
                    *point = p;
                }
            }
        }
        _ => return None,
    }
    Some(made)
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
                points_of(&o.shape)
                    .into_iter()
                    .enumerate()
                    .map(move |(index, at)| ((o.id, index), at))
            })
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

    /// The curves as they would be with each picked control point passed through `change`.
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
                let mut points = curve.control_points()?;
                for (index, point) in points.iter_mut().enumerate() {
                    if grips.contains(&(id, index)) {
                        *point = change(*point);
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
        for (id, indices) in Self::by_owner(grips) {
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
                crate::Shape::Body(body) => {
                    // Grip i of a surface is row i / columns, column i % columns of its net.
                    let (_, cols, points) = body.control_net()?;
                    let moves: Vec<((usize, usize), Point)> = indices
                        .iter()
                        .filter_map(|&i| Some(((i / cols, i % cols), change(*points.get(i)?))))
                        .collect();
                    made.push((id, crate::Shape::Body(body.with_net_moved(&moves)?)));
                }
                crate::Shape::Annotation(annotation) => {
                    let current = annotation_points(annotation);
                    let moves: Vec<(usize, Point)> = indices
                        .iter()
                        .filter_map(|&i| Some((i, change(*current.get(i)?))))
                        .collect();
                    if let Some(changed) = annotation_moved(annotation, &moves) {
                        made.push((id, crate::Shape::Annotation(changed)));
                    }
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
        Self::by_owner(grips)
            .into_iter()
            .filter_map(|(id, indices)| self.curve(id).map(|curve| (id, curve, indices)))
            .map(|(id, curve, indices)| Ok((id, curve.smoothed_along(&indices, factor, axes)?)))
            .collect()
    }

    /// The curves as they would be without the picked control points.
    pub fn grips_removed(&self, grips: &[Grip]) -> Result<Vec<(u64, Curve)>, KernelError> {
        Self::by_owner(grips)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shape;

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

    #[test]
    fn a_table_column_edge_moves_only_its_own_column() {
        use crate::annotation::{Column, Text, TextAlign};
        let mut doc = Document::default();
        let text = Text {
            content: "a\tb".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            columns: vec![
                Column {
                    width: 20.0,
                    align: TextAlign::Left,
                },
                Column {
                    width: 30.0,
                    align: TextAlign::Left,
                },
            ],
            heading_rows: 0,
            total_rows: 0,
            style: 0,
        };
        let id = doc.add_shape(crate::Shape::Annotation(Annotation::Text(text)));
        assert_eq!(doc.points_on(&[id]), 1);
        // Grip 1 is the first column's edge at 20; grip 2 the second's at 50.
        let shown = doc.shown_grips();
        assert_eq!(shown.len(), 3);
        assert!((shown[1].1[0] - 20.0).abs() < 1e-9);
        assert!((shown[2].1[0] - 50.0).abs() < 1e-9);
        let made = doc
            .grips_reshaped(&[(id, 1)], |p| [p[0] + 5.0, p[1], p[2]])
            .unwrap();
        let Shape::Annotation(Annotation::Text(moved)) = &made[0].1 else {
            panic!("a text");
        };
        assert!(
            (moved.columns[0].width - 25.0).abs() < 1e-9,
            "the first column widened"
        );
        assert!(
            (moved.columns[1].width - 30.0).abs() < 1e-9,
            "the second is kept"
        );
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

#[cfg(test)]
mod annotation_grip_tests {
    use crate::Document;
    use crate::Shape;
    use crate::annotation::{Annotation, Dimension, DimensionKind};

    fn dimension_document() -> (Document, u64) {
        let mut doc = Document::default();
        let style = doc.current_annotation_style();
        let id = doc.add_annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0, 0.0, 0.0],
            second: [30.0, 0.0, 0.0],
            line: [15.0, 10.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style,
            text: None,
        }));
        (doc, id)
    }

    #[test]
    fn a_dimension_shows_its_two_measured_points_and_its_line_point() {
        let (mut doc, id) = dimension_document();
        assert_eq!(doc.points_on(&[id]), 1);
        let shown = doc.shown_grips();
        assert_eq!(
            shown.iter().filter(|((owner, _), _)| *owner == id).count(),
            3
        );
    }

    #[test]
    fn moving_the_line_grip_moves_only_the_dimension_line() {
        let (doc, id) = dimension_document();
        let made = doc
            .grips_reshaped(&[(id, 2)], |p| [p[0], p[1] + 5.0, p[2]])
            .unwrap();
        assert_eq!(made.len(), 1);
        let Shape::Annotation(Annotation::Dimension(d)) = &made[0].1 else {
            panic!("not a dimension");
        };
        assert!((d.line[1] - 15.0).abs() < 1e-9);
        assert!(d.first[0].abs() < 1e-9);
        assert!((d.second[0] - 30.0).abs() < 1e-9);
    }
}
