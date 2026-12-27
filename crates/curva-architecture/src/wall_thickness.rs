//! Changing a wall's thickness from one of its faces. Only the core layer changes. The path moves
//! with the dragged face, so the face that is not dragged stays put; a wall aligned to the face
//! that stays keeps its path where it is. Walls joined to this wall's ends on the same storey have
//! those ends moved along with it, as a corner drag moves them.

use crate::walls::WALL_TYPE;
use crate::walls::{Alignment, move_corner};
use curva_document::opo::PATH;
use curva_document::{Document, Shape};
use curva_kernel::Point;
use serde_json::{Value, json};

/// The layer that changes: the only one, or else the one marked `core`. None when there are several
/// and none is marked, so nothing says which layer to change.
pub fn core_layer(layers: &[Value]) -> Option<usize> {
    if layers.len() == 1 {
        return Some(0);
    }
    layers
        .iter()
        .position(|layer| layer.get("core").and_then(Value::as_bool) == Some(true))
}

/// How far the left face and the right face are from the path, in millimetres, from the alignment and
/// the layers (the first layer is on the left). None when no one layer is the core.
pub fn face_distances(alignment: Option<Alignment>, layers: &[Value]) -> Option<(f64, f64)> {
    let core = core_layer(layers)?;
    let thick = |layer: &Value| {
        layer
            .get("thickness")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            * 1000.0
    };
    let left: f64 = layers[..core].iter().map(thick).sum();
    let middle = thick(&layers[core]);
    let right: f64 = layers[core + 1..].iter().map(thick).sum();
    let total = left + middle + right;
    Some(match alignment {
        Some(Alignment::LeftFace) => (0.0, total),
        Some(Alignment::RightFace) => (total, 0.0),
        Some(Alignment::LeftCore) => (left, middle + right),
        Some(Alignment::RightCore) => (left + middle, right),
        Some(Alignment::CoreCentre) => (left + middle / 2.0, right + middle / 2.0),
        _ => (total / 2.0, total / 2.0),
    })
}

/// How far the path moves along its left normal when the thickness changes by `delta` (millimetres)
/// from the face `left` or the right one. A centre-aligned path moves half, so both faces move by
/// half. A path on a face moves with that face when it is the one dragged, and stays put when it is
/// the one that stays.
pub fn path_shift(alignment: Option<Alignment>, left: bool, delta: f64) -> f64 {
    let sign = if left { 1.0 } else { -1.0 };
    match alignment {
        Some(Alignment::LeftFace | Alignment::LeftCore) => {
            if left {
                delta
            } else {
                0.0
            }
        }
        Some(Alignment::RightFace | Alignment::RightCore) => {
            if left {
                0.0
            } else {
                -delta
            }
        }
        _ => sign * delta / 2.0,
    }
}

/// The path moved sideways by `distance` along its left side in plan. Where two sides meet, the
/// corner moves along their bisector, so both sides move by the same distance.
pub fn shift_path(path: &[Point], distance: f64) -> Vec<Point> {
    let normals: Vec<[f64; 2]> = path
        .windows(2)
        .map(|pair| left_normal(pair[0], pair[1]))
        .collect();
    let mut out = Vec::with_capacity(path.len());
    for (i, p) in path.iter().enumerate() {
        let before = i.checked_sub(1).and_then(|j| normals.get(j)).copied();
        let after = normals.get(i).copied();
        let offset = match (before, after) {
            (Some(a), Some(b)) => {
                let dot = a[0] * b[0] + a[1] * b[1];
                if 1.0 + dot > 1e-9 {
                    [(a[0] + b[0]) / (1.0 + dot), (a[1] + b[1]) / (1.0 + dot)]
                } else {
                    a
                }
            }
            (None, Some(b)) => b,
            (Some(a), None) => a,
            (None, None) => [0.0, 0.0],
        };
        out.push([
            p[0] + offset[0] * distance,
            p[1] + offset[1] * distance,
            p[2],
        ]);
    }
    out
}

/// The unit left normal of the segment from `a` to `b` in plan; zero for a segment with no length.
fn left_normal(a: Point, b: Point) -> [f64; 2] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len <= 1e-12 {
        [0.0, 0.0]
    } else {
        [-dy / len, dx / len]
    }
}

/// The other walls on the same storey that share one of the moved ends, with their new paths.
fn followers_of(
    doc: &Document,
    wall: u64,
    level: Option<u64>,
    ends: &[(Point, Point)],
) -> Vec<(u64, Vec<Point>)> {
    doc.state()
        .objects
        .iter()
        .filter_map(|object| {
            let Shape::Opo(opo) = &object.shape else {
                return None;
            };
            if object.id == wall || opo.opo_type != WALL_TYPE || opo.level.map(|l| l.id) != level {
                return None;
            }
            let mut runs = vec![opo.inputs.get(PATH)?.clone()];
            let moved: usize = ends
                .iter()
                .map(|(from, to)| move_corner(&mut runs, *from, *to))
                .sum();
            (moved > 0).then(|| (object.id, runs.remove(0)))
        })
        .collect()
}

/// Makes the wall `thickness_mm` thick by changing its core layer, from the face `left` or the right
/// one, as one undo step. The path moves as `path_shift` says, and the ends of walls joined to it on
/// the same storey follow. False, and nothing changes, when there is no path, no layer that changes,
/// or the core would be no thicker than nothing.
pub fn set_thickness_from_face(
    doc: &mut Document,
    wall: u64,
    left: bool,
    thickness_mm: f64,
) -> bool {
    let Some(object) = doc.opo_object(wall) else {
        return false;
    };
    let Some(path) = object.inputs.get(PATH).cloned() else {
        return false;
    };
    let alignment = object
        .values
        .get("location_line")
        .and_then(Value::as_str)
        .and_then(Alignment::from_opo);
    let level = object.level.map(|l| l.id);
    let Some(layers) = object
        .values
        .get("layers")
        .and_then(Value::as_array)
        .cloned()
    else {
        return false;
    };
    let Some(core) = core_layer(&layers) else {
        return false;
    };
    let metres = |layer: &Value| layer.get("thickness").and_then(Value::as_f64);
    let Some(old_core) = metres(&layers[core]).map(|m| m * 1000.0) else {
        return false;
    };
    let total: f64 = layers.iter().filter_map(metres).sum::<f64>() * 1000.0;
    let delta = thickness_mm - total;
    let new_core = old_core + delta;
    if !thickness_mm.is_finite() || new_core <= 0.0 {
        return false;
    }

    let shift = path_shift(alignment, left, delta);
    let new_path = shift_path(&path, shift);
    // The ends that move, and where they go. Joined walls on this storey that share an end follow.
    let mut ends: Vec<(Point, Point)> = Vec::new();
    if shift != 0.0 && path.len() >= 2 {
        ends.push((path[0], new_path[0]));
        let last = path.len() - 1;
        ends.push((path[last], new_path[last]));
    }
    let followers = followers_of(doc, wall, level, &ends);

    let mark = doc.undo_mark();
    let before = doc.state().clone();
    doc.edit_opo(wall, |o| {
        o.inputs.insert(PATH.to_owned(), new_path);
        if let Some(array) = o.values.get_mut("layers").and_then(Value::as_array_mut) {
            array[core]["thickness"] = json!(new_core / 1000.0);
        }
    });
    for (id, followed) in followers {
        doc.edit_opo(id, |o| {
            o.inputs.insert(PATH.to_owned(), followed);
        });
    }
    doc.squash_undo(mark, before);
    true
}

#[cfg(test)]
mod tests {
    use super::{core_layer, face_distances, path_shift, set_thickness_from_face, shift_path};
    use crate::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{OpoObject, PATH};
    use serde_json::{Value, json};

    fn wall(doc: &mut Document, path: Vec<[f64; 3]>, layers: Value) -> u64 {
        doc.add_opo(
            OpoObject::new(WALL_TYPE)
                .with_input(PATH, path)
                .with_value("layers", layers),
        )
    }

    fn path_of(doc: &Document, id: u64) -> Vec<[f64; 3]> {
        doc.opo_object(id)
            .unwrap()
            .inputs
            .get(PATH)
            .unwrap()
            .clone()
    }

    fn thickness_of(doc: &Document, id: u64, layer: usize) -> f64 {
        let layers = doc.opo_object(id).unwrap().values["layers"].clone();
        layers[layer]["thickness"].as_f64().unwrap() * 1000.0
    }

    #[test]
    fn a_single_layer_changes_and_the_other_face_stays_put() {
        let mut doc = Document::default();
        let straight = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let id = wall(&mut doc, straight, json!([{"thickness": 0.2}]));
        // Centre-aligned, right face dragged out by 50 mm: the path moves 25 mm to the right.
        assert!(set_thickness_from_face(&mut doc, id, false, 250.0));
        assert!((thickness_of(&doc, id, 0) - 250.0).abs() < 1e-9);
        assert!((path_of(&doc, id)[0][1] + 25.0).abs() < 1e-9);
        assert!((path_of(&doc, id)[1][1] + 25.0).abs() < 1e-9);
    }

    #[test]
    fn only_the_core_layer_changes_and_the_left_face_moves_the_path_the_other_way() {
        let mut doc = Document::default();
        let straight = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let layers = json!([
            {"thickness": 0.05, "function": "finish"},
            {"thickness": 0.1, "function": "structure", "core": true},
            {"thickness": 0.05, "function": "finish"}
        ]);
        let id = wall(&mut doc, straight, layers);
        assert!(set_thickness_from_face(&mut doc, id, true, 240.0));
        assert!((thickness_of(&doc, id, 0) - 50.0).abs() < 1e-9);
        assert!((thickness_of(&doc, id, 1) - 140.0).abs() < 1e-9);
        assert!((thickness_of(&doc, id, 2) - 50.0).abs() < 1e-9);
        assert!((path_of(&doc, id)[0][1] - 20.0).abs() < 1e-9);
    }

    #[test]
    fn a_path_on_the_face_that_stays_does_not_move() {
        let mut doc = Document::default();
        let straight = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let id = wall(&mut doc, straight.clone(), json!([{"thickness": 0.2}]));
        doc.edit_opo(id, |o| {
            o.values
                .insert("location_line".to_owned(), json!("finish_left"));
        });
        // Left face stays, right face dragged: the path on the left face does not move.
        assert!(set_thickness_from_face(&mut doc, id, false, 300.0));
        assert!((thickness_of(&doc, id, 0) - 300.0).abs() < 1e-9);
        assert_eq!(path_of(&doc, id), straight);
    }

    #[test]
    fn a_path_on_the_face_that_is_dragged_moves_with_it() {
        assert!((path_shift(Some(super::Alignment::LeftFace), true, 100.0) - 100.0).abs() < 1e-9);
        assert!((path_shift(Some(super::Alignment::RightFace), false, 100.0) + 100.0).abs() < 1e-9);
        assert!((path_shift(Some(super::Alignment::LeftFace), false, 100.0)).abs() < 1e-9);
        assert!((path_shift(None, true, 100.0) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn several_layers_with_no_core_change_nothing() {
        let mut doc = Document::default();
        let straight = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let layers = json!([{"thickness": 0.1}, {"thickness": 0.1}]);
        let id = wall(&mut doc, straight.clone(), layers);
        assert_eq!(
            core_layer(
                doc.opo_object(id).unwrap().values["layers"]
                    .as_array()
                    .unwrap()
            ),
            None
        );
        assert!(!set_thickness_from_face(&mut doc, id, false, 300.0));
        assert_eq!(path_of(&doc, id), straight);
    }

    #[test]
    fn a_thickness_that_leaves_no_core_is_refused() {
        let mut doc = Document::default();
        let straight = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let id = wall(&mut doc, straight.clone(), json!([{"thickness": 0.2}]));
        assert!(!set_thickness_from_face(&mut doc, id, false, 0.0));
        assert!((thickness_of(&doc, id, 0) - 200.0).abs() < 1e-9);
        assert_eq!(path_of(&doc, id), straight);
    }

    #[test]
    fn a_joined_wall_at_an_l_corner_follows_the_moved_end_and_one_undo_brings_both_back() {
        let mut doc = Document::default();
        let a = wall(
            &mut doc,
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]],
            json!([{"thickness": 0.2}]),
        );
        let b = wall(
            &mut doc,
            vec![[4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]],
            json!([{"thickness": 0.2}]),
        );
        // Centre-aligned A, left face dragged out by 100 mm: its end moves 50 mm up, and B's end with it.
        assert!(set_thickness_from_face(&mut doc, a, true, 300.0));
        assert!((path_of(&doc, a)[1][1] - 50.0).abs() < 1e-9);
        assert!((path_of(&doc, b)[0][1] - 50.0).abs() < 1e-9);
        assert!((path_of(&doc, b)[1][1] - 3000.0).abs() < 1e-9);
        doc.undo();
        assert!((path_of(&doc, b)[0][1]).abs() < 1e-9);
        assert!((thickness_of(&doc, a, 0) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn a_wall_on_another_storey_is_not_moved() {
        let mut doc = Document::default();
        let a = wall(
            &mut doc,
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]],
            json!([{"thickness": 0.2}]),
        );
        let b = wall(
            &mut doc,
            vec![[4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]],
            json!([{"thickness": 0.2}]),
        );
        let upper = doc.add_level("Upper", 3000.0).unwrap();
        assert!(doc.put_on_level(b, Some(upper)));
        assert!(set_thickness_from_face(&mut doc, a, true, 300.0));
        assert!((path_of(&doc, b)[0][1]).abs() < 1e-9);
    }

    #[test]
    fn the_faces_sit_where_the_alignment_puts_them() {
        use super::Alignment;
        fn rounded(d: Option<(f64, f64)>) -> Option<(i64, i64)> {
            d.map(|(l, r)| (l.round() as i64, r.round() as i64))
        }
        let layers = [
            json!({"thickness": 0.05}),
            json!({"thickness": 0.1, "core": true}),
            json!({"thickness": 0.05}),
        ];
        assert_eq!(rounded(face_distances(None, &layers)), Some((100, 100)));
        assert_eq!(
            rounded(face_distances(Some(Alignment::LeftFace), &layers)),
            Some((0, 200))
        );
        assert_eq!(
            rounded(face_distances(Some(Alignment::RightFace), &layers)),
            Some((200, 0))
        );
        assert_eq!(
            rounded(face_distances(Some(Alignment::LeftCore), &layers)),
            Some((50, 150))
        );
        assert_eq!(
            rounded(face_distances(Some(Alignment::RightCore), &layers)),
            Some((150, 50))
        );
        assert_eq!(
            rounded(face_distances(Some(Alignment::CoreCentre), &layers)),
            Some((100, 100))
        );
        assert_eq!(
            rounded(face_distances(None, &[json!({"thickness": 0.1})])),
            Some((50, 50))
        );
        assert_eq!(
            face_distances(
                None,
                &[json!({"thickness": 0.1}), json!({"thickness": 0.1})]
            ),
            None
        );
    }

    #[test]
    fn a_corner_moves_along_its_bisector_so_both_sides_move_together() {
        let l = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
        let shifted = shift_path(&l, 10.0);
        assert!((shifted[0][0] - 0.0).abs() < 1e-9 && (shifted[0][1] - 10.0).abs() < 1e-9);
        assert!((shifted[1][0] - 990.0).abs() < 1e-9 && (shifted[1][1] - 10.0).abs() < 1e-9);
        assert!((shifted[2][0] - 990.0).abs() < 1e-9 && (shifted[2][1] - 1000.0).abs() < 1e-9);
    }
}
