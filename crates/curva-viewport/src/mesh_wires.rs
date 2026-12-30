//! Meshes' wires as the graphics card draws them in a window: each mesh's points once, and each wire
//! as two point numbers, instead of every wire's two ends written out with its colour and object
//! (32 bytes an end). The *meshes* scene's 23.5 million wires took 1.5 GB that way, read every frame.
//!
//! Pictures and prints keep drawing wires as ordinary lines (`lines.rs`). So does a mesh whose own
//! linetype dashes its wires.

use std::sync::Arc;

use curva_kernel::Point;

/// A mesh's wires.
#[derive(Debug, PartialEq)]
pub struct MeshWires {
    /// What `points` are measured from, so they keep their precision far from the origin.
    pub(crate) middle: Point,
    /// The mesh's vertices.
    pub(crate) points: Vec<[f32; 3]>,
    /// Each wire once, as two numbers into `points`.
    pub(crate) wires: Vec<[u32; 2]>,
}

/// A mesh's wires as a view draws them.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedWires {
    /// The wires, shared with the cache of what each object drew as.
    pub(crate) wires: Arc<MeshWires>,
    /// Where their middle is, measured from the scene's origin.
    pub(crate) offset: [f32; 3],
    /// The object's colour when not selected.
    pub(crate) colour: [f32; 3],
    /// The object's number in [`crate::SceneParts::objects`].
    pub(crate) object: u32,
    /// The kind of line they draw as: a mesh's wires, or as given for a locked object.
    pub(crate) kind: crate::LineKind,
}

impl MeshWires {
    /// `mesh`'s wires, each once: the sides of its faces, an unwelded edge's two sides as one, as
    /// [`crate::meshes::wires`] joins them for picking. `None` for a mesh without any.
    pub(crate) fn of(mesh: &curva_mesh::Mesh) -> Option<Self> {
        let vertices = mesh.vertices();
        let (low, high) = crate::snap::box_around(vertices)?;
        let middle = std::array::from_fn(|k| f64::midpoint(low[k], high[k]));
        let wires: Vec<[u32; 2]> = crate::meshes::unique_edges(mesh, vertices.len())
            .into_iter()
            .filter_map(|(a, b)| Some([u32::try_from(a).ok()?, u32::try_from(b).ok()?]))
            .collect();
        (!wires.is_empty()).then(|| Self {
            middle,
            points: vertices
                .iter()
                .map(|p| crate::narrow_from(*p, middle))
                .collect(),
            wires,
        })
    }
}

/// The wires of every mesh in `outlines` drawn apart, numbered by `numbers` and measured from
/// `origin`.
pub(crate) fn wires_of(
    outlines: &crate::Outlines,
    numbers: &std::collections::HashMap<u64, u32>,
    origin: Point,
) -> Vec<PlacedWires> {
    let placed = |faces: &crate::outlines::Faces| {
        let wires = Arc::clone(faces.wires.as_ref()?);
        Some(PlacedWires {
            offset: crate::narrow_from(wires.middle, origin),
            wires,
            colour: if faces.locked {
                crate::LOCKED_COLOUR
            } else {
                outlines.line_colour(faces)
            },
            object: numbers.get(&faces.id).copied().unwrap_or(crate::NO_OBJECT),
            kind: if faces.locked {
                crate::LineKind::Given
            } else {
                crate::LineKind::MeshWire
            },
        })
    };
    outlines.faces.iter().filter_map(placed).collect()
}

/// The objects whose meshes' wires are drawn apart, so their wire lines are left out of the scene's
/// ordinary lines.
pub(crate) fn drawn_apart(outlines: &crate::Outlines) -> std::collections::HashSet<u64> {
    outlines
        .faces
        .iter()
        .filter(|faces| faces.wires.is_some())
        .map(|faces| faces.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring() -> curva_mesh::Mesh {
        let frame = curva_mesh::Frame {
            origin: [5000.0, 0.0, 0.0],
            ..curva_mesh::Frame::world()
        };
        curva_mesh::Mesh::mesh_torus(&frame, 10.0, 3.0, (12, 24))
    }

    /// The wires are the mesh's edges, each once, held as numbers into its points, measured from
    /// its middle.
    #[test]
    fn a_meshs_wires_are_its_edges_each_once() {
        let mesh = ring();
        let wires = MeshWires::of(&mesh).unwrap();
        // A ring of 12 by 24 quads has two edges a quad, and no diagonals.
        assert_eq!(wires.wires.len(), 2 * 12 * 24);
        assert_eq!(wires.middle, [5000.0, 0.0, 0.0]);
        assert_eq!(wires.points.len(), mesh.vertices().len());
        assert!(
            wires
                .points
                .iter()
                .all(|p| p.iter().all(|c| c.abs() < 14.0))
        );
    }

    /// A shared scene draws a mesh's wires apart, not among its lines, unless its linetype dashes
    /// them; the mesh's outline edges stay among the lines.
    #[test]
    fn a_shared_scene_draws_a_meshs_wires_apart_unless_they_are_dashed() {
        let mut doc = curva_document::Document::default();
        let id = doc.add_shape(curva_document::Shape::Mesh(ring()));
        let wire_ends = |parts: &crate::SceneParts| {
            parts
                .lines
                .iter()
                .filter(|v| v.width == crate::WIRE_WIDTH)
                .count()
        };
        let outlines = crate::Outlines::of(doc.state());
        let (shared, of) = (
            crate::SceneParts::shared(&outlines),
            crate::SceneParts::of(&outlines),
        );
        assert_eq!(shared.mesh_wires.len(), 1);
        assert_eq!(wire_ends(&shared), 0);
        assert!(wire_ends(&of) > 0, "pictures keep them as lines");
        assert!(of.mesh_wires.is_empty());
        doc.set_linetype(&[id], curva_document::Linetype::Dashed);
        let dashed = crate::SceneParts::shared(&crate::Outlines::of(doc.state()));
        assert!(dashed.mesh_wires.is_empty());
        assert!(wire_ends(&dashed) > 0);
    }
}
