//! The model as a sheet's details draw it (#911): its lines, faces and turns, made from the
//! document with some layers out of sight. This is the part of a sheet's screen path that needs
//! no window or app state, so the sheet's picture and its PDF can be compared on the same model.

use crate::{MeshCache, MeshVertex, Outlines, PlacedBigTurns, PlacedTurn, PlacedWires, Vertex};
use curva_kernel::Point;

/// The model's parts for a sheet's details, measured from `origin` (#225).
pub struct DetailModel {
    /// The objects' lines, for wireframe and ghosted details.
    pub lines: Vec<Vertex>,
    /// The objects' lines for shaded details, with dark edges on faces.
    pub shaded_lines: Vec<Vertex>,
    /// The faces, as triangles.
    pub faces: Vec<MeshVertex>,
    /// The turns of curved solids, which draw their silhouettes where faces hide nothing.
    pub turns: Vec<PlacedTurn>,
    /// The same of big meshes, held once each (#824).
    pub big_turns: Vec<PlacedBigTurns>,
    /// The wires of meshes.
    pub mesh_wires: Vec<PlacedWires>,
    /// What the positions are measured from: the middle of the model (#225).
    pub origin: Point,
}

/// The model in `state` with the layers `hidden` out of sight, drawn in `ink` on paper. `meshes`
/// keeps what it drew, so it belongs to one set of hidden layers: each set needs its own.
#[must_use]
pub fn detail_model(
    state: &curva_document::State,
    hidden: &[u64],
    ink: [f32; 3],
    meshes: &mut MeshCache,
) -> DetailModel {
    let mut seen = state.clone();
    for layer in &mut seen.layers {
        if hidden.contains(&layer.id) {
            layer.visible = false;
        }
    }
    let outlines = Outlines::of_space(&seen, None, meshes).inked(ink);
    let origin = outlines.drawing_origin();
    let parts = crate::SceneParts::shared(&outlines);
    DetailModel {
        lines: crate::object_lines_from(&outlines, &[], origin),
        shaded_lines: crate::shaded_object_lines_from(&outlines, &[], origin),
        faces: crate::face_vertices_from(&outlines, &[], origin),
        turns: parts.turns,
        big_turns: parts.big_turns,
        mesh_wires: parts.mesh_wires,
        origin,
    }
}

#[cfg(test)]
mod tests {
    use super::detail_model;

    /// A polyline on its own layer: shown, the detail draws its lines; hidden, it
    /// draws none.
    #[test]
    fn a_hidden_layer_draws_no_lines_of_its_own() {
        let mut doc = curva_document::Document::default();
        let layer = doc.add_layer("Hidden".to_owned());
        doc.set_current_layer(layer);
        let line = curva_kernel::Curve::polyline(
            vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]],
            false,
        )
        .unwrap();
        doc.add(line);
        let shown = detail_model(doc.state(), &[], [0.0; 3], &mut crate::MeshCache::default());
        let hidden = detail_model(
            doc.state(),
            &[layer],
            [0.0; 3],
            &mut crate::MeshCache::default(),
        );
        assert!(!shown.lines.is_empty());
        assert!(hidden.lines.is_empty());
    }
}
