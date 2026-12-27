//! The meshes the model's bodies, annotations and SubD surfaces are drawn with, kept from one
//! change to the next, so that only what changed is meshed again (#1190).

use super::{INSTANCE_KEYS, Outlines};
use curva_document::{Layer, Object, State};
use curva_kernel::Curve;

/// Turns worked out for each mesh, keyed by its address, with the mesh itself (#1190).
type TurnsMemo = std::collections::HashMap<
    *const curva_kernel::BodyMesh,
    (
        std::sync::Arc<curva_kernel::BodyMesh>,
        Option<std::sync::Arc<Vec<[u32; 4]>>>,
    ),
>;

/// Meshes of bodies already worked out, so a body is meshed again only when it changes.
#[derive(Debug, Default)]
pub struct MeshCache {
    /// Turns worked out for meshes by [`MeshCache::turns_of_mesh`], keyed by the mesh's address;
    /// the entry holds the mesh too, so that address cannot be reused while the entry lives.
    pub(crate) turns: TurnsMemo,
    /// Each body as last meshed, its mesh, and whether it is a closed solid.
    pub(crate) held: std::collections::HashMap<
        u64,
        (
            curva_kernel::Body,
            std::sync::Arc<curva_kernel::BodyMesh>,
            bool,
        ),
    >,
    /// What text fields read besides the model: the file and the time. The interface sets it.
    pub fields: curva_document::fields::FieldContext,
    /// Each architecture object's snap places, with the object and the unit they were worked out
    /// for, so an object that has not changed is not read again.
    pub(crate) places: std::collections::HashMap<
        u64,
        (
            curva_document::opo::OpoObject,
            f64,
            std::sync::Arc<curva_document::snap_places::SnapPlaces>,
        ),
    >,
    /// Annotation's filled letters, with the annotation they were made for.
    pub(crate) annotations:
        std::collections::HashMap<u64, (Vec<Vec<Curve>>, std::sync::Arc<curva_kernel::BodyMesh>)>,
    /// Each object as last drawn, with its layer and that layer's parents then (spec
    /// `sublayers.md`) and what it drew as, so an object that
    /// has not changed is not sampled again (`docs/reviews/code-health-2026-11-14.md`, fix 3).
    pub(crate) drawn:
        std::collections::HashMap<u64, (std::sync::Arc<Object>, Vec<Layer>, Outlines)>,
    /// The model as last drawn, without its objects: what blocks draw from besides themselves,
    /// so unchanged instances are not drawn again while it stays the same.
    pub(crate) context: Option<State>,
    /// Each smooth SubD's live surface, so dragging its cage points redraws it with no
    /// subdivision (#334).
    pub(crate) live: std::collections::HashMap<u64, Option<crate::subd_live::Held>>,
}

/// Whether a body the cache holds has changed in the model. The same faces and placement have not;
/// a body that already has its drawing mesh has (one healed in the background, #1205), and is taken
/// without comparing its text; any other is compared by its native text, as before.
fn changed_since(held: &curva_kernel::Body, body: &curva_kernel::Body) -> bool {
    if held.is_same_as(body) {
        return false;
    }
    if body.has_mesh() {
        return true;
    }
    held != body
}

impl MeshCache {
    /// The turns of `mesh`, worked out once per mesh while this cache lives (#1190): copies of a
    /// block share one mesh, so each copy's faces take the same turns.
    pub(crate) fn turns_of_mesh(
        &mut self,
        mesh: &std::sync::Arc<curva_kernel::BodyMesh>,
    ) -> Option<std::sync::Arc<Vec<[u32; 4]>>> {
        self.turns
            .entry(std::sync::Arc::as_ptr(mesh))
            .or_insert_with(|| {
                (
                    std::sync::Arc::clone(mesh),
                    crate::turns::turns_if_small(mesh),
                )
            })
            .1
            .clone()
    }

    /// The body's mesh as made, shared with its copies ([`curva_kernel::Body::shared_mesh`]),
    /// and whether it is a closed solid.
    pub(crate) fn mesh(
        &mut self,
        id: u64,
        body: &curva_kernel::Body,
    ) -> Option<(std::sync::Arc<curva_kernel::BodyMesh>, bool)> {
        if let Some((held, mesh, solid)) = self.held.get(&id)
            && held == body
        {
            return Some((std::sync::Arc::clone(mesh), *solid));
        }
        let mesh = body.shared_mesh().ok()?;
        let solid = body.is_solid();
        self.held
            .insert(id, (body.clone(), std::sync::Arc::clone(&mesh), solid));
        Some((mesh, solid))
    }

    /// An annotation's filled shapes (letters, arrowheads): each one's contours filled in their
    /// plane ([`crate::fills`]), all in one mesh, made once while the shapes are unchanged.
    pub(crate) fn annotation_mesh(
        &mut self,
        id: u64,
        fills: &[Vec<Curve>],
    ) -> Option<std::sync::Arc<curva_kernel::BodyMesh>> {
        if let Some((held, mesh)) = self.annotations.get(&id)
            && held == fills
        {
            return Some(std::sync::Arc::clone(mesh));
        }
        let mut all = curva_kernel::BodyMesh::default();
        for glyph in fills {
            crate::fills::add_filled(glyph, &mut all);
        }
        if all.triangles.is_empty() {
            return None;
        }
        let mesh = std::sync::Arc::new(all);
        self.annotations
            .insert(id, (fills.to_vec(), std::sync::Arc::clone(&mesh)));
        Some(mesh)
    }

    /// Forgets bodies that are gone, and meshes new or changed ones all at once, on every
    /// core, so that opening a model of many solids does not mesh them one by one.
    pub(crate) fn refresh(&mut self, state: &State) {
        use rayon::prelude::*;
        // Keys at or above INSTANCE_KEYS are the parts of instances, keyed by their object.
        let present: std::collections::HashSet<u64> =
            state.objects.iter().map(|object| object.id).collect();
        self.held.retain(|key, _| {
            let id = if *key >= INSTANCE_KEYS {
                (*key - INSTANCE_KEYS) >> 12
            } else {
                *key
            };
            present.contains(&id)
        });
        self.live.retain(|id, _| present.contains(id));
        let wanted: Vec<(u64, &curva_kernel::Body)> = state
            .objects
            .iter()
            .filter(|object| !object.hidden)
            .filter_map(|object| Some((object.id, object.shape.body()?)))
            .filter(|(id, body)| {
                self.held
                    .get(id)
                    .is_none_or(|(held, ..)| changed_since(held, body))
            })
            .collect();
        // Runs of bodies, each on an engine of its own, as drawn_at_once does: on the process's one
        // engine the bodies' meshes wait for one another (#1190).
        let run_len = (wanted.len() / (rayon::current_num_threads().max(1) * 2)).max(1);
        let made: Vec<_> = wanted
            .par_chunks(run_len)
            .flat_map_iter(|run| {
                curva_kernel::parallel::on_own_engine(|| {
                    run.iter()
                        .filter_map(|(id, body)| {
                            Some((
                                *id,
                                (*body).clone(),
                                body.shared_mesh().ok()?,
                                body.is_solid(),
                            ))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for (id, body, mesh, solid) in made {
            self.held.insert(id, (body, mesh, solid));
        }
    }
}

#[cfg(test)]
mod changed_since_tests {
    use super::changed_since;

    #[test]
    fn the_same_faces_and_placement_are_unchanged() {
        let body = curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        assert!(!changed_since(&body, &body.clone()));
    }

    #[test]
    fn a_body_with_its_mesh_is_changed_without_comparing_text() {
        let held = curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let healed = curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        healed.shared_mesh().unwrap();
        // The text is the same, so the text comparison would have called it unchanged.
        assert!(held == healed);
        assert!(changed_since(&held, &healed));
    }

    #[test]
    fn an_identical_rebuild_without_a_mesh_is_unchanged_as_before() {
        let held = curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let rebuilt = curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        assert!(!rebuilt.has_mesh());
        assert!(!changed_since(&held, &rebuilt));
    }
}
