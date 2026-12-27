//! Changing a wall's thickness from one of its faces. The core layer changes, and the path moves by
//! half the change toward the dragged face, so the face that is not dragged stays put.

use curva_document::Document;
use curva_document::opo::PATH;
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

/// Makes the wall `thickness_mm` thick by changing its core layer, with its path moved so the face
/// that is not dragged stays put. `left` says the left face is the one dragged. One undo step. False,
/// and nothing changes, when there is no path, no layer that changes, or the core would be no thicker
/// than nothing.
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
    let sign = if left { 1.0 } else { -1.0 };
    let shifted = shift_path(&path, sign * delta / 2.0);
    doc.edit_opo(wall, |o| {
        if let Some(points) = o.inputs.get_mut(PATH) {
            *points = shifted;
        }
        if let Some(array) = o.values.get_mut("layers").and_then(Value::as_array_mut) {
            array[core]["thickness"] = json!(new_core / 1000.0);
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::{core_layer, set_thickness_from_face, shift_path};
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
        // The left face is at y = 100. Drag the right face out to make the wall 250 thick.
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
    fn several_layers_with_no_core_change_nothing() {
        let mut doc = Document::default();
        let straight = vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let layers = json!([{"thickness": 0.1}, {"thickness": 0.1}]);
        let id = wall(&mut doc, straight.clone(), layers);
        assert_eq!(
            core_layer(
                &doc.opo_object(id).unwrap().values["layers"]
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
    fn a_corner_moves_along_its_bisector_so_both_sides_move_together() {
        let l = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
        let shifted = shift_path(&l, 10.0);
        assert!((shifted[0][0] - 0.0).abs() < 1e-9 && (shifted[0][1] - 10.0).abs() < 1e-9);
        assert!((shifted[1][0] - 990.0).abs() < 1e-9 && (shifted[1][1] - 10.0).abs() < 1e-9);
        assert!((shifted[2][0] - 990.0).abs() < 1e-9 && (shifted[2][1] - 1000.0).abs() < 1e-9);
    }
}
