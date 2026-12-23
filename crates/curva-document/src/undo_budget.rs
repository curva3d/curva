//! How much undo keeps, and how much each undo step is counted to hold (#undo budget).

use crate::{Object, Shape, State};
use curva_kernel::Body;
use serde::{Deserialize, Serialize};

/// How much undo keeps, as Rhino's two Undo options: at least `min_steps`, and older steps are
/// dropped once the steps hold more than `max_bytes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoLimits {
    /// Steps kept whatever they hold.
    pub min_steps: usize,
    /// About how many bytes the steps may hold together beyond that.
    pub max_bytes: usize,
}

impl Default for UndoLimits {
    fn default() -> Self {
        Self {
            min_steps: 10,
            max_bytes: 256 * 1024 * 1024,
        }
    }
}

/// About how many bytes a mesh holds: its points and its faces' corners.
fn mesh_bytes(mesh: &curva_mesh::Mesh) -> usize {
    std::mem::size_of_val(mesh.vertices()) + mesh.faces().map(|f| f.len() * 4 + 16).sum::<usize>()
}

/// About how many bytes `state` holds that `beside` does not share with it: the objects it
/// does not have in common (solids counted only if their faces are not shared too), and the
/// list of objects itself.
pub(crate) fn weigh(state: &State, beside: &State) -> usize {
    let objects: std::collections::HashSet<*const Object> =
        beside.objects.iter().map(std::sync::Arc::as_ptr).collect();
    let faces: std::collections::HashSet<usize> = beside
        .objects
        .iter()
        .filter_map(|o| o.shape.body().map(Body::faces_key))
        .collect();
    let object_bytes = |o: &Object| {
        std::mem::size_of::<Object>()
            + o.name.len()
            + o.user_text
                .iter()
                .map(|(k, v)| k.len() + v.len())
                .sum::<usize>()
            + match &o.shape {
                Shape::Curve(curve) => curve.heap_bytes(),
                Shape::Body(body) if !faces.contains(&body.faces_key()) => body.held_bytes(),
                Shape::Mesh(mesh) => mesh_bytes(mesh),
                Shape::SubD(subd) => mesh_bytes(subd.cage()),
                Shape::Opo(opo) => (opo.inputs.values())
                    .map(|points| std::mem::size_of_val(points.as_slice()))
                    .sum(),
                Shape::Body(_) | Shape::Instance(_) | Shape::Annotation(_) => 0,
            }
    };
    let own: usize = state
        .objects
        .iter()
        .filter(|o| !objects.contains(&std::sync::Arc::as_ptr(o)))
        .map(|o| object_bytes(o))
        .sum();
    let blocks: usize = state
        .blocks
        .iter()
        .flat_map(|b| &b.objects)
        .map(object_bytes)
        .sum();
    own + blocks + state.objects.len() * std::mem::size_of::<std::sync::Arc<Object>>()
}
