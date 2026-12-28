//! The drawing the viewports share, made again only when the model or the selection changed.

use crate::*;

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
        let selection = self.doc.selection();
        // While ShowSelected asks, the hidden objects are drawn alone, as in Rhino (#851).
        let hidden_only = self
            .processor
            .current_request()
            .is_some_and(|request| request.hidden_only);
        let places = self.sheet_snap_places();
        let (model_same, selection_same) =
            self.drawn
                .as_ref()
                .map_or((false, false), |(state, chosen, alone)| {
                    (
                        state.same_as(self.doc.state())
                            && *alone == hidden_only
                            && self.sheet_places == places
                            && self.drawn_revision == self.doc.revision(),
                        chosen == &selection,
                    )
                });
        // A changed model is drawn again, reusing what unchanged objects drew as; a changed
        // selection only goes to the graphics card's selection table (spec
        // `display-pipeline.md` step 4).
        if !model_same {
            // Text fields read the file and the time as well as the model.
            self.drawing.meshes.fields =
                curva_document::fields::FieldContext::now(self.doc.path()).with_sheets(&self.doc);
            let ink = self.standard_ink();
            let seen = self.state_to_draw().into_owned();
            let mut outlines = self.outlines_of(&seen, hidden_only).inked(ink);
            let (corners, middles) = crate::sheets::corners_and_middles(&places);
            outlines.add_snap_places(curva_viewport::SnapKind::End, corners);
            outlines.add_snap_places(curva_viewport::SnapKind::Mid, middles);
            self.outlines = outlines;
            self.sheet_places = places;
            self.drawn_revision = self.doc.revision();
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
        // What the active pane cuts away is neither picked nor snapped to.
        let planes = self.pick_cut_planes();
        self.outlines.set_cut(&planes);
    }

    /// What picks and snaps read of `seen`, with the hidden objects alone while ShowSelected asks.
    fn outlines_of(&mut self, seen: &State, hidden_only: bool) -> Outlines {
        let space = self.doc.space();
        if hidden_only {
            // A cache of their own, so the model's meshes are still held when the step ends: the
            // model's cache drops every object missing from the state it is given.
            let mut meshes = MeshCache::default();
            meshes.fields = self.drawing.meshes.fields.clone();
            return Outlines::of_space(&only_hidden(&self.doc, seen), space, &mut meshes);
        }
        Outlines::of_space(seen, space, &mut self.drawing.meshes)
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
