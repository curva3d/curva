//! OPO objects' picked points, moved with the other picked parts: Move, the gumball and scale.
//!
//! A picked point of an OPO object is one of its inputs' points, numbered in the order `points_of`
//! lists them. Its change goes into the input and the object is replaced, so the refresh rebuilds
//! it. Walls share a corner by place: the joined walls' corner points move once, however many of
//! them are picked, and every wall that has that corner moves with it. A change that leaves a wall
//! with no length, or a slab boundary crossing itself, is refused with a message and nothing moves.

use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::{Document, Grip, Shape};
use curva_kernel::{KernelError, Point};
use std::collections::BTreeMap;

/// The wall type, as `curva_architecture::walls::WALL_TYPE` names it.
const WALL: &str = "IfcWall";

/// A point's place, as its bit pattern, so that points in the same place share a key.
fn place(p: Point) -> [u64; 3] {
    p.map(f64::to_bits)
}

/// The input key and index of the `grip`th point of an object, in `points_of` order.
fn slot(object: &OpoObject, grip: usize) -> Option<(String, usize)> {
    let mut before = 0;
    for (name, points) in &object.inputs {
        if grip < before + points.len() {
            return Some((name.clone(), grip - before));
        }
        before += points.len();
    }
    None
}

/// Whether two segments cross inside both of them: a proper crossing, not a touch at an end.
fn crosses(a: (Point, Point), b: (Point, Point)) -> bool {
    fn side(o: Point, p: Point, q: Point) -> f64 {
        (p[0] - o[0]) * (q[1] - o[1]) - (p[1] - o[1]) * (q[0] - o[0])
    }
    let (d1, d2) = (side(b.0, b.1, a.0), side(b.0, b.1, a.1));
    let (d3, d4) = (side(a.0, a.1, b.0), side(a.0, a.1, b.1));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// Whether a closed boundary crosses itself, between two edges that are not neighbours.
fn crosses_itself(points: &[Point]) -> bool {
    let n = points.len();
    let edges: Vec<(Point, Point)> = (0..n).map(|i| (points[i], points[(i + 1) % n])).collect();
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            if crosses(edges[i], edges[j]) {
                return true;
            }
        }
    }
    false
}

/// Refuses a change that would leave an object unbuildable.
fn check(object: &OpoObject) -> Result<(), KernelError> {
    if let Some(path) = object.inputs.get(PATH).filter(|p| p.len() >= 2) {
        let (a, b) = (path[0], path[path.len() - 1]);
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6 {
            return Err(KernelError(format!(
                "{} would have no length",
                object.opo_type
            )));
        }
    }
    if let Some(boundary) = object.inputs.get(BOUNDARY)
        && crosses_itself(boundary)
    {
        return Err(KernelError(
            "a slab's boundary would cross itself".to_owned(),
        ));
    }
    Ok(())
}

impl Document {
    /// The OPO objects that change when the picked points move by `change`, each as its new shape.
    /// Refused when a result cannot be built.
    pub(crate) fn opo_points_reshaped(
        &self,
        grips: &[Grip],
        change: &dyn Fn(Point) -> Point,
    ) -> Result<Vec<(u64, Shape)>, KernelError> {
        // The picked points of walls, by place: each corner moves once, however many walls share it.
        let mut corners: BTreeMap<[u64; 3], Point> = BTreeMap::new();
        // The other picked points, by object: their input, index and new place.
        let mut own: BTreeMap<u64, Vec<(String, usize, Point)>> = BTreeMap::new();
        for &(id, grip) in grips {
            let Some(object) = self.opo_object(id) else {
                continue;
            };
            let Some((input, index)) = slot(object, grip) else {
                continue;
            };
            let Some(&from) = object.inputs.get(&input).and_then(|p| p.get(index)) else {
                continue;
            };
            let to = change(from);
            if object.opo_type == WALL && input == PATH {
                corners.entry(place(from)).or_insert(to);
            } else {
                own.entry(id).or_default().push((input, index, to));
            }
        }
        let mut made = Vec::new();
        for entry in &self.state().objects {
            let Shape::Opo(object) = &entry.shape else {
                continue;
            };
            let mut next = object.clone();
            let mut changed = false;
            if object.opo_type == WALL {
                if let Some(path) = object.inputs.get(PATH) {
                    let moved: Vec<Point> = path
                        .iter()
                        .map(|p| corners.get(&place(*p)).copied().unwrap_or(*p))
                        .collect();
                    if &moved != path {
                        next.inputs.insert(PATH.to_owned(), moved);
                        changed = true;
                    }
                }
            }
            if let Some(edits) = own.get(&entry.id) {
                for (input, index, to) in edits {
                    if let Some(points) = next.inputs.get_mut(input)
                        && let Some(point) = points.get_mut(*index)
                    {
                        *point = *to;
                        changed = true;
                    }
                }
            }
            if changed {
                check(&next)?;
                made.push((entry.id, Shape::Opo(next)));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(opo_type: &str, input: &str, points: Vec<Point>) -> OpoObject {
        let mut object = OpoObject::new(opo_type);
        object.inputs.insert(input.to_owned(), points);
        object
    }

    /// Picks the given points of the given objects and moves them by `by` mm in y.
    fn move_picks(
        doc: &mut Document,
        picks: &[(u64, usize)],
        by: f64,
    ) -> Result<Vec<(u64, Shape)>, KernelError> {
        doc.points_on(&picks.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        doc.select_grips(picks);
        doc.picked_parts_reshaped(|p| [p[0], p[1] + by, p[2]])
    }

    fn path_of(shape: &Shape) -> Vec<Point> {
        match shape {
            Shape::Opo(o) => o.inputs.get(PATH).cloned().unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_column_s_point_moves_with_its_object() {
        let mut doc = Document::default();
        let column = doc.add_opo(object("IfcColumn", PATH, vec![[0.0, 0.0, 0.0]]));
        let made = move_picks(&mut doc, &[(column, 0)], 700.0).expect("moves");
        assert_eq!(path_of(&made[0].1), vec![[0.0, 700.0, 0.0]]);
    }

    #[test]
    fn a_beam_end_and_a_railing_point_move_on_their_own_path() {
        let mut doc = Document::default();
        let beam = doc.add_opo(object(
            "IfcBeam",
            PATH,
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        ));
        let railing = doc.add_opo(object(
            "railing-guard",
            PATH,
            vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]],
        ));
        let made = move_picks(&mut doc, &[(beam, 1), (railing, 0)], 300.0).expect("moves");
        let beam_path = made
            .iter()
            .find(|(id, _)| *id == beam)
            .map(|(_, s)| path_of(s));
        let rail_path = made
            .iter()
            .find(|(id, _)| *id == railing)
            .map(|(_, s)| path_of(s));
        assert_eq!(beam_path, Some(vec![[0.0, 0.0, 0.0], [5000.0, 300.0, 0.0]]));
        assert_eq!(rail_path, Some(vec![[0.0, 300.0, 0.0], [2000.0, 0.0, 0.0]]));
    }

    #[test]
    fn a_slab_corner_moves_and_a_boundary_that_crosses_itself_is_refused() {
        let square = vec![
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
        ];
        let mut doc = Document::default();
        let slab = doc.add_opo(object("IfcSlab", BOUNDARY, square.clone()));
        let made = move_picks(&mut doc, &[(slab, 2)], 2.0).expect("a small move");
        assert!(matches!(&made[0].1, Shape::Opo(o) if o.inputs[BOUNDARY][2] == [10.0, 12.0, 0.0]));
        // Pulling the corner at (10, 10) across to (-5, 5) makes the edges cross.
        doc.select_grips(&[(slab, 2)]);
        let refused = doc.picked_parts_reshaped(|_| [-5.0, 5.0, 0.0]);
        assert!(refused.is_err(), "nothing moves when the boundary crosses");
    }

    #[test]
    fn two_joined_walls_with_their_shared_corner_picked_move_it_once() {
        let mut doc = Document::default();
        let first = doc.add_opo(object(
            "IfcWall",
            PATH,
            vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]],
        ));
        let second = doc.add_opo(object(
            "IfcWall",
            PATH,
            vec![[6000.0, 0.0, 0.0], [6000.0, 4000.0, 0.0]],
        ));
        let made = move_picks(&mut doc, &[(first, 1), (second, 0)], 500.0).expect("moves");
        let of = |id: u64| made.iter().find(|(m, _)| *m == id).map(|(_, s)| path_of(s));
        assert_eq!(of(first), Some(vec![[0.0, 0.0, 0.0], [6000.0, 500.0, 0.0]]));
        assert_eq!(
            of(second),
            Some(vec![[6000.0, 500.0, 0.0], [6000.0, 4000.0, 0.0]])
        );
    }

    #[test]
    fn a_corner_where_three_walls_meet_moves_once_and_all_three_move_together() {
        let mut doc = Document::default();
        let a = doc.add_opo(object("IfcWall", PATH, vec![[0.0; 3], [6000.0, 0.0, 0.0]]));
        let b = doc.add_opo(object(
            "IfcWall",
            PATH,
            vec![[6000.0, 0.0, 0.0], [6000.0, 4000.0, 0.0]],
        ));
        let c = doc.add_opo(object(
            "IfcWall",
            PATH,
            vec![[6000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]],
        ));
        let made = move_picks(&mut doc, &[(a, 1), (b, 0), (c, 0)], 500.0).expect("moves");
        assert_eq!(made.len(), 3, "all three walls change in one result");
        for (_, shape) in &made {
            assert_eq!(path_of(shape).iter().filter(|p| p[1] == 500.0).count(), 1);
        }
    }

    #[test]
    fn a_wall_moved_onto_its_own_start_is_refused_and_nothing_is_returned() {
        let mut doc = Document::default();
        let wall = doc.add_opo(object("IfcWall", PATH, vec![[0.0; 3], [6000.0, 0.0, 0.0]]));
        doc.points_on(&[wall]);
        doc.select_grips(&[(wall, 1)]);
        let refused = doc.picked_parts_reshaped(|_| [0.0, 0.0, 0.0]);
        assert!(refused.is_err());
    }
}
