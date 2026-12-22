//! What each view's drawing is made of: one scene for every view that shows the same things, made
//! again only when the model or the selection changed.

use crate::viewports::ViewportCache;
use crate::*;

/// What a pane's model drawing is made of. Panes that show the same view with the same hidden
/// layers share one scene, and the plain model is shared by every pane that shows it. The active
/// pane's scene sits in the fields of [`Curva`] that picking and snapping read; the others wait
/// in `Curva::scenes` until their pane is drawn.
#[derive(Default)]
pub(crate) struct Scene {
    pub(crate) outlines: Outlines,
    pub(crate) lines: Arc<Vec<curva_viewport::Vertex>>,
    pub(crate) drawing: ViewportCache,
    pub(crate) drawn: Option<(State, Vec<u64>, bool)>,
}

/// What a scene is drawn for: the view it shows, its hidden layers, and whether the hidden objects
/// are drawn alone. The origin is not part of it; each scene keeps the origin it was drawn from.
pub(crate) type SceneId = (curva_viewport::scene_numbers::SceneKey, bool);

/// The scene of the plain model, as no view in particular shows it.
pub(crate) fn plain_model() -> SceneId {
    let key = curva_viewport::scene_numbers::SceneKey::new(None, Vec::new(), [0.0; 3]);
    (key, false)
}

/// Drops the bodies and ghosted triangles of the solid preview when the origin they are measured
/// from moves: the triangles are made again from the new origin, and a preview that has ended
/// leaves none behind. A still origin keeps them.
pub(crate) fn forget_ghosts_on_move(
    ghosted: &mut (Vec<curva_kernel::Body>, Arc<Vec<MeshVertex>>),
    from: Point,
    to: Point,
) {
    if from != to {
        *ghosted = (Vec::new(), Arc::default());
    }
}

/// `seen` with only the hidden objects that can be shown, each drawn as if shown, so they alone
/// are drawn and picked while ShowSelected asks (#851).
pub(crate) fn only_hidden(doc: &curva_document::Document, seen: &State) -> State {
    let mut alone = seen.clone();
    alone.objects = seen
        .objects
        .iter()
        .filter(|object| doc.can_show(object))
        .map(|object| {
            let mut shown = Arc::clone(object);
            Arc::make_mut(&mut shown).hidden = false;
            shown
        })
        .collect();
    alone
}

impl Curva {
    /// Rebuilds the drawing only when the model or selection changed, as sampling is the slow part.
    pub(crate) fn refresh_scene(&mut self) {
        self.sync_active_view();
        let selection = self.doc.selection();
        // While ShowSelected asks, the hidden objects are drawn alone, as in Rhino (#851).
        let hidden_only = self
            .processor
            .current_request()
            .is_some_and(|request| request.hidden_only);
        let (model_same, selection_same) =
            self.drawn
                .as_ref()
                .map_or((false, false), |(state, chosen, alone)| {
                    (
                        state.same_as(self.doc.state()) && *alone == hidden_only,
                        chosen == &selection,
                    )
                });
        // A changed model is drawn again, reusing what unchanged objects drew as; a changed
        // selection only goes to the graphics card's selection table (spec
        // `display-pipeline.md` step 4).
        if !model_same {
            // Text fields read the file and the time as well as the model.
            self.drawing.meshes.fields = curva_document::fields::FieldContext::now(self.doc.path());
            let ink = self.standard_ink();
            let mut seen = self.state_to_draw().into_owned();
            // The shown view's hidden layers are out of sight in its own pane only.
            for layer in &mut seen.layers {
                if self.current_scene.0.hidden_layers.contains(&layer.id) {
                    layer.visible = false;
                }
            }
            self.outlines = self.outlines_of(&seen, hidden_only).inked(ink);
            // The trees snapping searches, made away from the frame (#130).
            self.outlines.prepare_snapping();
            self.take_parts();
            curva_document::OPENING_SHOWN.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if !model_same || !selection_same {
            self.drawing.selection = Arc::new(selection.clone());
            self.drawn = Some((self.doc.state().clone(), selection, hidden_only));
        }
        // The filter can change without the model changing, so it is passed on every frame.
        // Rhino's selection filter is applied to what a pick finds (`filtered_picks`).
        // While UnlockSelected asks, only locked objects can be picked (#715).
        let locked_only = self
            .processor
            .current_request()
            .is_some_and(|request| request.locked_only);
        self.outlines.set_filter(PickFilter {
            on: false,
            locked_only,
            ..PickFilter::default()
        });
    }

    /// What picks and snaps read of `seen` for the current scene, with the hidden objects alone
    /// while ShowSelected asks.
    fn outlines_of(&mut self, seen: &State, hidden_only: bool) -> Outlines {
        let (space, shown) = (self.doc.space(), self.current_scene.0.shown);
        if hidden_only {
            // A cache of their own, so the model's meshes are still held when the step ends: the
            // model's cache drops every object missing from the state it is given.
            let mut meshes = MeshCache::default();
            meshes.fields = self.drawing.meshes.fields.clone();
            let alone = only_hidden(&self.doc, seen);
            return Outlines::of_space_in_view(&alone, space, shown, &mut meshes);
        }
        Outlines::of_space_in_view(seen, space, shown, &mut self.drawing.meshes)
    }

    /// The scene a pane draws: the view it shows with that view's hidden layers, and whether the
    /// hidden objects are drawn alone (the same for every pane).
    pub(crate) fn scene_id_of(&self, pane: usize) -> SceneId {
        let view = self.panes[pane]
            .named
            .as_deref()
            .and_then(|name| self.doc.saved_view(name));
        let shown = view.map(|saved| saved.id);
        let hidden = view
            .and_then(|saved| saved.hidden_layers.clone())
            .unwrap_or_default();
        let hidden_only = self
            .processor
            .current_request()
            .is_some_and(|request| request.hidden_only);
        (
            curva_viewport::scene_numbers::SceneKey::new(shown, hidden, [0.0; 3]),
            hidden_only,
        )
    }

    /// Makes `id` the scene the fields hold, keeping the one they held in `scenes`.
    pub(crate) fn use_scene(&mut self, id: SceneId) {
        if self.current_scene == id {
            return;
        }
        let held = Scene {
            outlines: std::mem::take(&mut self.outlines),
            lines: std::mem::replace(&mut self.scene, Arc::new(Vec::new())),
            drawing: std::mem::take(&mut self.drawing),
            drawn: self.drawn.take(),
        };
        let next = self.scenes.remove(&id).unwrap_or_default();
        self.outlines = next.outlines;
        self.scene = next.lines;
        self.drawing = next.drawing;
        self.drawn = next.drawn;
        let previous = std::mem::replace(&mut self.current_scene, id);
        self.scenes.insert(previous, held);
    }

    /// Hands what the outlines draw as to the viewports.
    fn take_parts(&mut self) {
        let parts = curva_viewport::SceneParts::shared(&self.outlines);
        self.scene = Arc::new(parts.lines);
        self.drawing.shaded_scene = Arc::new(parts.shaded_lines);
        self.drawing.faces = Arc::new(parts.faces);
        self.drawing.shapes = Arc::new(parts.shapes);
        self.drawing.circles = Arc::new(parts.circles);
        self.drawing.turns = Arc::new(parts.turns);
        self.drawing.big_turns = Arc::new(parts.big_turns);
        self.drawing.mesh_wires = Arc::new(parts.mesh_wires);
        forget_ghosts_on_move(&mut self.ghosted, self.drawing.origin, parts.origin);
        self.drawing.origin = parts.origin;
        self.drawing.objects = Arc::new(parts.objects);
        self.drawing.faces_without.0.clear();
    }

    /// The model's lines a view drawn in `style` draws: dark edges suit solid faces (and Hidden
    /// draws every line in black ink, from the same lines, seams left out); ghosted and
    /// wireframe views keep the light wireframe edges.
    pub(crate) fn scene_for(
        &self,
        style: &curva_viewport::Style,
    ) -> Arc<Vec<curva_viewport::Vertex>> {
        Arc::clone(if style.solid() {
            &self.drawing.shaded_scene
        } else {
            &self.scene
        })
    }
}
