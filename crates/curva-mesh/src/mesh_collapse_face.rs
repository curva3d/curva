//! CollapseMeshFace (#847): a mesh face shrinks to one of its points, which stays where it was;
//! the face goes and the faces round it close up, as Rhino 8's help describes ("moves the
//! vertices of a mesh face to a single vertex").
//!
//! Rhino's command, measured on 5 and 6 December 2026, stops one join short: it joins all but one
//! of the face's points and leaves the face as an edge, printing "Output mesh is invalid.". Curva
//! follows the help and joins that last point too (decided on 6 December 2026, as for
//! CollapseMeshEdge).
//!
//! - **Which point stays:** the last of the face's corners that is fixed (on the mesh's border, or
//!   with copies, as for CollapseMeshEdge), leaving out the face's last corner; with none, the
//!   face's last corner. Rhino keeps that point on every measured grid face: an inner quad listed
//!   from each of its corners, a border quad, a corner quad and an inner triangle. On its own
//!   unwelded box Rhino joined two pairs instead, keeping that point and one more.
//! - **The others go** one at a time, round the face from the point that stays, each as
//!   CollapseMeshEdge collapses the edge to it with that point staying: their copies, the faces
//!   round them and the numbering change as there. A point that only the face used goes with it,
//!   and its copies (on an unwelded box's other sides) go as its edge to the point that stays
//!   takes them. Short of the last point, this gives exactly the mesh Rhino leaves on the inner
//!   and border quads and the inner triangle. On the corner quad and the box Rhino joins others,
//!   and collapsing the edge it leaves gives Curva's mesh, as on every measured face.
//! - **Refused** as CollapseMeshEdge refuses: when no face would be left, as for a lone face, with
//!   Rhino's "Cannot collapse last mesh face." (On a lone quad, Rhino asks for a face again.)

use crate::check::Topology;
use crate::mesh::index;
use crate::mesh_collapse_edge::{CollapseRefusal, fixed};
use crate::{Mesh, Point};

/// A point's place, as [`Mesh::places`] compares them.
fn key(p: Point) -> [u64; 3] {
    p.map(|c| (c + 0.0).to_bits())
}

impl Mesh {
    /// Face `face` collapsed into one of its points (see the module notes), with each old point's
    /// new number: for the face's corners, the point that stays; for the others, as
    /// [`Mesh::with_edge_collapsed`] numbers them.
    ///
    /// # Errors
    /// When there is no such face, or it cannot be collapsed, saying why.
    // CUSTOM MESH OPERATION: collapse-mesh-face
    pub fn with_face_collapsed(
        &self,
        face: usize,
    ) -> Result<(Self, Vec<Option<u32>>), CollapseRefusal> {
        self.face_joined(face, 0)
    }

    /// Face `face` collapsed, but with the last `short` of the points that go left where they
    /// are, as Rhino's own command leaves one.
    fn face_joined(
        &self,
        face: usize,
        short: usize,
    ) -> Result<(Self, Vec<Option<u32>>), CollapseRefusal> {
        let corners: Vec<u32> = self
            .faces()
            .nth(face)
            .ok_or(CollapseRefusal::NotAFace)?
            .to_vec();
        let n = corners.len();
        let topology = Topology::of(self);
        let at = (0..n - 1)
            .rev()
            .find(|&k| fixed(&topology, topology.place[corners[k] as usize]))
            .unwrap_or(n - 1);
        let stays = corners[at];
        let joined: Vec<u32> = (1..n.saturating_sub(short))
            .map(|k| corners[(at + k) % n])
            .collect();
        let mut mesh = self.clone();
        let mut number: Vec<Option<u32>> =
            (0..self.vertex_count()).map(|v| Some(index(v))).collect();
        for &goes in &joined {
            let s = number[stays as usize].ok_or(CollapseRefusal::Pinched)?;
            // The point that goes or, once only the face used it and it went, a copy of it, so
            // that its copies follow, as along an unwelded box's edges.
            let here = key(self.vertices()[goes as usize]);
            let Some(g) = number[goes as usize].or_else(|| {
                let copy = mesh.vertices().iter().position(|&p| key(p) == here);
                copy.map(index)
            }) else {
                continue;
            };
            let place = mesh.places();
            if place[s as usize] == place[g as usize] {
                continue;
            }
            let (next, step) = match mesh.with_edge_collapsed_onto(s, g) {
                Ok(done) => done,
                // Still used, but with no edge to the point that stays.
                Err(CollapseRefusal::NotAnEdge) => return Err(CollapseRefusal::Pinched),
                Err(refusal) => return Err(refusal),
            };
            for v in &mut number {
                *v = v.and_then(|v| step[v as usize]);
            }
            mesh = next;
        }
        // Every corner went into the point that stays, even one that only the face used.
        let kept = number[stays as usize];
        for &c in &joined {
            number[c as usize] = kept;
        }
        Ok((mesh, number))
    }
}

#[cfg(test)]
#[path = "mesh_collapse_face_tests.rs"]
mod tests;
