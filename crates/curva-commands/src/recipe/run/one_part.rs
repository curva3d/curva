//! A mesh-parts step that takes one part, as Rhino 8's SwapMeshEdge, FillMeshHole,
//! DupMeshHoleBoundary and CollapseMeshEdge ask for one edge (#936). Measured on 5 December 2026:
//! SwapMeshEdge with one edge picked beforehand runs at once; with two picked beforehand, it
//! ignores them and asks again.

#[allow(clippy::wildcard_imports)]
use super::*;

/// Whether `count` parts of meshes picked answer `step`: picking nothing never does, and at a
/// mesh-parts step there must be at least `least` and at most `most`, as for objects
/// ([`StepDef::one`]); otherwise the step asks again.
pub(super) fn answers(step: Option<&StepDef>, count: usize) -> bool {
    count > 0
        && step.is_none_or(|s| s.kind != Kind::MeshParts || (s.least..=s.most).contains(&count))
}

impl<R: Recipe> RecipeCommand<R> {
    /// What parts of meshes picked beforehand do at the first step when it takes one part: one
    /// answers it at once, as in Rhino; two or more are let go of, and the step asks for one.
    /// Returns what follows when it answered. Steps that take several parts are left as they
    /// were: what was picked answers them at Enter.
    pub(super) fn take_one_part(&mut self, doc: &mut Document, step: &StepDef) -> Option<Step> {
        if step.kind != Kind::MeshParts || step.most != 1 || !self.values.is_empty() {
            return None;
        }
        let mut parts = doc.mesh_part_selection();
        // A step that takes faces only counts the faces, as at Enter (#819).
        if step.faces_only {
            parts.retain(|(_, part)| matches!(part, curva_document::MeshPart::Face(_)));
        }
        if parts.is_empty() {
            return None;
        }
        doc.select_mesh_parts(&[]);
        if parts.len() == 1 {
            return Some(self.step(doc, Some(Answer::MeshParts(parts))));
        }
        None
    }
}
