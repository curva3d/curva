//! The viewports: their panes and views, drawing the model in them, and the Display menu.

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

/// What the viewports draw, kept between frames.
#[derive(Default)]
pub(crate) struct ViewportCache {
    /// The objects' lines for shaded views, where edges on faces are dark.
    pub(crate) shaded_scene: Arc<Vec<curva_viewport::Vertex>>,
    /// The faces of surfaces and solids not drawn from shared shapes (annotation's fills), for
    /// shaded views.
    pub(crate) faces: Arc<Vec<MeshVertex>>,
    /// Surfaces and solids, each shape held once and drawn at every copy's placement.
    pub(crate) shapes: Arc<Vec<curva_viewport::PlacedShape>>,
    /// Whole circles, drawn by the graphics card from their centre and axes, out of the lines.
    pub(crate) circles: Arc<Vec<curva_viewport::PlacedCircle>>,
    /// The turns of curved faces, drawing their silhouettes where a style's faces hide nothing.
    pub(crate) turns: Arc<Vec<curva_viewport::PlacedTurn>>,
    /// Big meshes' turns, held once each.
    pub(crate) big_turns: Arc<Vec<curva_viewport::PlacedBigTurns>>,
    /// Meshes' wires, each mesh's points held once.
    pub(crate) mesh_wires: Arc<Vec<curva_viewport::PlacedWires>>,
    /// What the mesh panel's settings would make, while it is open (#407).
    pub(crate) mesh_preview: mesh_preview::MeshPreview,
    /// What the scene's positions are measured from ([`curva_viewport::SceneParts::origin`]).
    pub(crate) origin: Point,
    /// Meshes of solids, kept until they change.
    pub(crate) meshes: MeshCache,
    /// The faces and shapes with those a preview replaces left out, and which those are.
    pub(crate) faces_without: (
        Vec<u64>,
        Arc<Vec<MeshVertex>>,
        Arc<Vec<curva_viewport::PlacedShape>>,
    ),
    /// Which object each number in the scene's lines and faces stands for
    /// ([`curva_viewport::SceneParts`]).
    pub(crate) objects: Arc<Vec<u64>>,
    /// The selection as the viewport draws it: the graphics card colours the selected objects,
    /// so a new selection is all a selection change sends.
    pub(crate) selection: Arc<Vec<u64>>,
}

/// One viewport: what it looks at and what it is tracking.
pub(crate) struct Pane {
    pub(crate) view: StandardView,
    pub(crate) plane: CPlane,
    pub(crate) camera: Camera,
    pub(crate) grid: Arc<Vec<curva_viewport::Vertex>>,
    /// What the grid's positions are measured from: the scene's origin when it was made (#225).
    pub(crate) grid_origin: Point,
    /// How the grid is drawn: its colours for the display mode, and its spacing for the unit.
    pub(crate) grid_look: curva_viewport::GridLook,
    pub(crate) gestures: LeftGestures,
    /// The saved view it shows, whose name becomes its title.
    pub(crate) named: Option<String>,
    /// How it draws surfaces and solids: by their edges, filled in and lit, or see-through.
    pub(crate) display: DisplayMode,
    /// The style it draws with, by name ([`Pane::set_style`]); `None` draws `display`'s.
    pub(crate) style: Option<String>,
    /// Views to step back to with `UndoView`, newest last, and the view they were left from.
    pub(crate) views_back: Vec<Camera>,
    /// Views stepped back from, for `RedoView`, newest last.
    pub(crate) views_ahead: Vec<Camera>,
    /// Planes to step back to with CPlane Undo, newest last, and those stepped back from.
    pub(crate) planes_back: Vec<CPlane>,
    pub(crate) planes_ahead: Vec<CPlane>,
    /// The view as it last stood still, which a camera move leaves behind.
    pub(crate) settled: Camera,
}

impl Pane {
    pub(crate) fn set_plane(&mut self, plane: CPlane) {
        self.plane = plane;
        self.grid = Arc::new(grid_lines_in(&plane, &self.grid_look, self.grid_origin));
    }

    /// Draws the grid in `look` from now on, made afresh if it changed.
    pub(crate) fn restyle_grid(&mut self, look: curva_viewport::GridLook) {
        if look != self.grid_look {
            self.grid_look = look;
            self.set_plane(self.plane);
        }
    }

    /// Keeps the view history: once the camera has moved and stands still again, the view it
    /// left goes on the list `UndoView` steps back through.
    pub(crate) fn track_view(&mut self, moving: bool) {
        if moving || self.camera == self.settled {
            return;
        }
        self.views_back.push(self.settled);
        if self.views_back.len() > MOST_VIEWS_KEPT {
            self.views_back.remove(0);
        }
        self.views_ahead.clear();
        self.settled = self.camera;
    }

    /// Steps back, or with `forward` forward, through the view history.
    pub(crate) fn step_view(&mut self, forward: bool) {
        let (from, to) = if forward {
            (&mut self.views_ahead, &mut self.views_back)
        } else {
            (&mut self.views_back, &mut self.views_ahead)
        };
        if let Some(view) = from.pop() {
            to.push(self.camera);
            self.camera = view;
            self.settled = view;
        }
    }

    pub(crate) fn new(view: StandardView) -> Self {
        let look = curva_viewport::GridLook::new(theme::current().viewport);
        Self {
            view,
            views_back: Vec::new(),
            views_ahead: Vec::new(),
            planes_back: Vec::new(),
            planes_ahead: Vec::new(),
            settled: view.camera(),
            camera: view.camera(),
            plane: view.plane(),
            grid: Arc::new(grid_lines_in(&view.plane(), &look, [0.0; 3])),
            grid_origin: [0.0; 3],
            grid_look: look,
            gestures: LeftGestures::default(),
            named: None,
            style: None,
            // As in Rhino, the perspective view starts shaded and the flat views in wireframe.
            display: if view == StandardView::Perspective {
                DisplayMode::Shaded
            } else {
                DisplayMode::Wireframe
            },
        }
    }
}

/// The four viewports, in the order of [`pane_rects`].
pub(crate) fn standard_panes() -> [Pane; VIEW_SLOTS] {
    [
        Pane::new(StandardView::Top),
        Pane::new(StandardView::Perspective),
        Pane::new(StandardView::Front),
        Pane::new(StandardView::Right),
    ]
}

pub(crate) fn standard_view(name: ViewName) -> StandardView {
    match name {
        ViewName::Top => StandardView::Top,
        ViewName::Front => StandardView::Front,
        ViewName::Right => StandardView::Right,
        ViewName::Perspective => StandardView::Perspective,
    }
}

pub(crate) fn view_label(view: StandardView) -> &'static str {
    match view {
        StandardView::Top => "ui.view.top",
        StandardView::Front => "ui.view.front",
        StandardView::Right => "ui.view.right",
        StandardView::Perspective => "ui.view.perspective",
        StandardView::Bottom => "ui.view.bottom",
        StandardView::Left => "ui.view.left",
        StandardView::Back => "ui.view.back",
        StandardView::TwoPoint => "ui.view.two_point",
    }
}

/// Where each viewport goes: Top and Perspective above Front and Right, as in Rhino, or just the
/// maximised one filling the whole area.
pub(crate) fn pane_rects(area: egui::Rect, maximised: Option<usize>) -> Vec<(usize, egui::Rect)> {
    if let Some(pane) = maximised {
        return vec![(pane, area)];
    }
    let half = PANE_GAP / 2.0;
    let centre = area.center();
    vec![
        (
            0,
            egui::Rect::from_min_max(area.min, centre - egui::Vec2::splat(half)),
        ),
        (
            1,
            egui::Rect::from_min_max(
                egui::pos2(centre.x + half, area.top()),
                egui::pos2(area.right(), centre.y - half),
            ),
        ),
        (
            2,
            egui::Rect::from_min_max(
                egui::pos2(area.left(), centre.y + half),
                egui::pos2(centre.x - half, area.bottom()),
            ),
        ),
        (
            3,
            egui::Rect::from_min_max(centre + egui::Vec2::splat(half), area.max),
        ),
    ]
}

/// A viewport stretched from `area` out to `reach` on each side where it touches the edge of
/// `area`, so it carries on under a glass panel there.
pub(crate) fn reaching(rect: egui::Rect, area: egui::Rect, reach: egui::Rect) -> egui::Rect {
    let touches = |a: f32, b: f32| (a - b).abs() < 1.0;
    let mut stretched = rect;
    if touches(rect.min.x, area.min.x) {
        stretched.min.x = reach.min.x;
    }
    if touches(rect.max.x, area.max.x) {
        stretched.max.x = reach.max.x;
    }
    if touches(rect.min.y, area.min.y) {
        stretched.min.y = reach.min.y;
    }
    if touches(rect.max.y, area.max.y) {
        stretched.max.y = reach.max.y;
    }
    stretched
}

/// A viewport's size for the camera, never zero even while the window is being squashed.
pub(crate) fn pane_size(rect: egui::Rect) -> [f64; 2] {
    [
        f64::from(rect.width()).max(1.0),
        f64::from(rect.height()).max(1.0),
    ]
}

/// Drops the bodies and ghosted triangles of the solid preview when the origin they are measured
/// from moves: the triangles are made again from the new origin, and a preview that has ended
/// leaves none behind. A still origin keeps them.
fn forget_ghosts_on_move(
    ghosted: &mut (Vec<curva_kernel::Body>, Arc<Vec<MeshVertex>>),
    from: Point,
    to: Point,
) {
    if from != to {
        *ghosted = (Vec::new(), Arc::default());
    }
}

/// The ghosted triangles of the bodies a command would make, measured from `origin`. They are made
/// again only when the bodies change, so a still preview costs nothing.
fn ghost_faces_of(
    ghosted: &mut (Vec<curva_kernel::Body>, Arc<Vec<MeshVertex>>),
    bodies: Vec<curva_kernel::Body>,
    origin: Point,
) -> Arc<Vec<MeshVertex>> {
    if bodies != ghosted.0 {
        let meshes: Vec<curva_kernel::BodyMesh> =
            bodies.iter().filter_map(|body| body.mesh().ok()).collect();
        *ghosted = (bodies, Arc::new(ghost_faces(&meshes, origin)));
    }
    Arc::clone(&ghosted.1)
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
            self.redraw_outlines(hidden_only);
            self.upload_scene();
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

    /// Draws the model's outlines again from its state, with the shown view's hidden layers out
    /// of sight, and the trees snapping searches use.
    fn redraw_outlines(&mut self, hidden_only: bool) {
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
        self.outlines = if hidden_only {
            // A cache of their own, so the model's meshes are still held when the step ends:
            // the model's cache drops every object missing from the state it is given.
            let mut meshes = MeshCache::default();
            meshes.fields = self.drawing.meshes.fields.clone();
            Outlines::of_space_in_view(
                &only_hidden(&self.doc, &seen),
                self.doc.space(),
                self.current_scene.0.shown,
                &mut meshes,
            )
        } else {
            Outlines::of_space_in_view(
                &seen,
                self.doc.space(),
                self.current_scene.0.shown,
                &mut self.drawing.meshes,
            )
        }
        .inked(ink);
        // The trees snapping searches, made away from the frame (#130).
        self.outlines.prepare_snapping();
        curva_document::OPENING_SHOWN.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Hands the outlines to the drawing: the scene's parts, and with them the objects and the
    /// origin they were drawn from.
    fn upload_scene(&mut self) {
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

    /// The surfaces and solids the running command would make, as ghosted triangles. The meshes
    /// are kept while the previewed bodies stay the same, so a still preview costs nothing.
    pub(crate) fn ghosted_preview(
        &mut self,
        cursor: Option<Point>,
        extra: Vec<curva_kernel::Body>,
    ) -> Arc<Vec<MeshVertex>> {
        let mut bodies = self
            .processor
            .preview_bodies(&self.doc, cursor, &self.typed);
        bodies.extend(extra);
        ghost_faces_of(&mut self.ghosted, bodies, self.drawing.origin)
    }

    /// Tells the document which plane flat objects go on: the last-used viewport's.
    pub(crate) fn share_work_plane(&mut self) {
        let plane = self.panes[self.active].plane;
        self.doc.set_work_plane([plane.x, plane.y]);
        self.doc.set_work_origin(plane.origin);
        let look = self.panes[self.active].camera.look();
        self.doc.set_view(look);
        // The view a new clipping plane cuts (#813).
        let view = self.clip_view();
        self.doc.set_drawing_in(view);
    }

    /// Carries out the changes of view commands asked for, oldest first.
    pub(crate) fn apply_view_request(&mut self) {
        while let Some(request) = self.processor.take_view_request() {
            if !self.keeps_flat(&request) {
                self.apply_view(request);
            }
        }
    }

    /// Carries out one change of view.
    pub(crate) fn apply_view(&mut self, request: ViewRequest) {
        match request {
            ViewRequest::UpdateView(name) => self.update_view(&name),
            ViewRequest::UndoView => self.panes[self.active].step_view(false),
            ViewRequest::RedoView => self.panes[self.active].step_view(true),
            ViewRequest::ZoomBy(factor) => {
                self.panes[self.active].camera.zoom(1.0 / factor);
            }
            ViewRequest::PanBy(step) => self.pan_step(step),
            ViewRequest::ZoomWindow(a, b) => {
                let low = std::array::from_fn(|axis| a[axis].min(b[axis]));
                let high = std::array::from_fn(|axis| a[axis].max(b[axis]));
                self.panes[self.active].camera.frame(low, high);
            }
            ViewRequest::ZoomTarget(at) => {
                self.panes[self.active].camera.target = at;
            }
            ViewRequest::SelectInBox(a, b, mode) => self.select_typed_box(a, b, mode),
            ViewRequest::SelectVisible => self.select_visible(),
            ViewRequest::SelectInBoundary {
                points,
                boundary,
                window,
                precise,
            } => self.select_in_boundary(&points, boundary, window, precise),
            ViewRequest::SaveView(name) => self.save_view_as(name),
            ViewRequest::SaveCPlane(name) => self.save_cplane_as(name),
            ViewRequest::RestoreView(name) => self.restore_view(&name),
            ViewRequest::ZoomExtents => {
                self.refresh_scene();
                if let Some((low, high)) = self.outlines.bounds() {
                    self.frame_all(low, high);
                }
            }
            ViewRequest::OpenedViews => self.show_opened_views(),
            ViewRequest::ZoomSelected => {
                self.refresh_scene();
                if let Some((low, high)) = self.outlines.bounds_of(&self.doc.selection()) {
                    self.frame_all(low, high);
                }
            }
            ViewRequest::FourViews => {
                self.panes = standard_panes();
                self.maximised = None;
            }
            request @ (ViewRequest::SetCPlane { .. }
            | ViewRequest::ResetCPlane
            | ViewRequest::UndoCPlane
            | ViewRequest::RedoCPlane) => self.apply_plane_request(request),
            ViewRequest::Show(name) => {
                let drawn = self.panes[self.active].drawn();
                self.panes[self.active] = Pane::new(standard_view(name));
                self.panes[self.active].set_drawn(drawn);
            }
            ViewRequest::ClipIn(frames, on) => self.clip_in(&frames, on),
            ViewRequest::Plan => {
                let pane = &mut self.panes[self.active];
                let plane = pane.plane;
                pane.camera.plan(&plane);
            }
            ViewRequest::Display(mode) => self.panes[self.active].set_display(mode),
            request @ (ViewRequest::ShowBlocks
            | ViewRequest::ShowLayouts
            | ViewRequest::ShowViews
            | ViewRequest::ShowAnnotationStyles
            | ViewRequest::ShowStyles
            | ViewRequest::Print(_)
            | ViewRequest::ShowPrint
            | ViewRequest::ShowNotes
            | ViewRequest::ShowLevels
            | ViewRequest::DraftAnalysis
            | ViewRequest::Zebra
            | ViewRequest::ShowSelectionFilter
            | ViewRequest::ToggleSelectionFilter) => self.apply_panel_request(request),
        }
    }

    /// The requests that open a panel or print, set a command aside, or show or hide the
    /// selection filter. `apply_view` sends only these here.
    fn apply_panel_request(&mut self, request: ViewRequest) {
        match request {
            ViewRequest::ShowBlocks => self.open_piece(layout::Piece::Blocks),
            ViewRequest::ShowLayouts => self.open_piece(layout::Piece::Layouts),
            ViewRequest::ShowViews => self.open_piece(layout::Piece::Views),
            ViewRequest::ShowAnnotationStyles => self.open_piece(layout::Piece::AnnotationStyles),
            ViewRequest::ShowStyles => self.open_piece(layout::Piece::Styles),
            ViewRequest::Print(job) => self.print(&job),
            ViewRequest::ShowPrint => self.open_piece(layout::Piece::Print),
            ViewRequest::ShowNotes => self.open_piece(layout::Piece::Notes),
            ViewRequest::ShowLevels => self.open_piece(layout::Piece::Levels),
            // Zebra and Draft angle are set aside while the display moves to Bevy (the owner's
            // decision B, `docs/specs/display-on-bevy.md` §5); they come back as their own work.
            ViewRequest::DraftAnalysis | ViewRequest::Zebra => self
                .processor
                .note(self.text.render(&Message::new("ui.analysis.set-aside"))),
            ViewRequest::ShowSelectionFilter => self.filter_row = !self.filter_row,
            ViewRequest::ToggleSelectionFilter => {
                self.pick_filter.disable = !self.pick_filter.disable;
            }
            _ => {}
        }
    }

    /// One viewport's title, and an outline if it is the one view commands act on.
    /// Frames a box in every viewport: where a viewport reaches under floating panels, in the
    /// part they leave free, so what is framed is not hidden behind them.
    pub(crate) fn frame_all(&mut self, low: Point, high: Point) {
        for pane in 0..VIEW_SLOTS {
            // Inside a detail what is framed is the model's, and the sheet stays where it is.
            if self.inside_detail().is_some() && self.shows_sheet(pane) {
                continue;
            }
            self.panes[pane].camera.frame(low, high);
            let Some((rect, visible)) = self.pane_areas[pane] else {
                continue;
            };
            // A perspective view's size on screen does not follow its distance exactly, so the
            // fit is repeated until it settles.
            for _ in 0..4 {
                self.fit_once(pane, low, high, rect, visible);
            }
        }
    }

    /// One step of [`Self::frame_all`]: zooms the box to fill `visible` and moves it there.
    fn fit_once(
        &mut self,
        pane: usize,
        low: Point,
        high: Point,
        rect: egui::Rect,
        visible: egui::Rect,
    ) {
        {
            let size = pane_size(rect);
            let camera = &self.panes[pane].camera;
            let corners: Vec<[f64; 2]> = (0..8)
                .filter_map(|i| {
                    let corner = [
                        if i & 1 == 0 { low[0] } else { high[0] },
                        if i & 2 == 0 { low[1] } else { high[1] },
                        if i & 4 == 0 { low[2] } else { high[2] },
                    ];
                    camera.project(corner, size)
                })
                .collect();
            if corners.len() < 8 || visible.width() < 1.0 || visible.height() < 1.0 {
                return;
            }
            let extent = |k: usize| {
                let values = corners.iter().map(|c| c[k]);
                values.clone().fold(f64::MIN, f64::max) - values.fold(f64::MAX, f64::min)
            };
            let fill = (extent(0) / f64::from(visible.width()))
                .max(extent(1) / f64::from(visible.height()))
                * 1.1;
            let camera = &mut self.panes[pane].camera;
            // Zooming multiplies the distance, so the box's size on screen divides by it.
            if fill > 0.0 {
                camera.zoom(fill);
            }
            // Then the box's middle on screen goes to the middle of the free part. Panning moves
            // what is shown the way the mouse would drag it.
            let after: Vec<[f64; 2]> = (0..8)
                .filter_map(|i| {
                    let corner = [
                        if i & 1 == 0 { low[0] } else { high[0] },
                        if i & 2 == 0 { low[1] } else { high[1] },
                        if i & 4 == 0 { low[2] } else { high[2] },
                    ];
                    camera.project(corner, size)
                })
                .collect();
            if after.len() == 8 {
                let middle = |k: usize| {
                    let values = after.iter().map(|c| c[k]);
                    (values.clone().fold(f64::MIN, f64::max) + values.fold(f64::MAX, f64::min))
                        / 2.0
                };
                let shift_x = f64::from(visible.center().x - rect.min.x) - middle(0);
                let shift_y = f64::from(visible.center().y - rect.min.y) - middle(1);
                camera.pan(shift_x, shift_y, size[1]);
            }
        }
    }

    pub(crate) fn paint_frame(&self, ui: &egui::Ui, pane: usize, rect: egui::Rect) {
        let painter = ui.painter_at(rect);
        if pane == self.active && self.maximised.is_none() {
            painter.rect_stroke(
                rect,
                0.0,
                egui::Stroke::new(1.0, theme::ACCENT),
                egui::StrokeKind::Inside,
            );
        }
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

    pub(crate) fn viewports(&mut self, ui: &mut egui::Ui, area: egui::Rect, reach: egui::Rect) {
        self.drop_stale_picks();
        let shown = self.lay_out_panes(ui, area, reach);
        let active = self.scene_id_of(self.active);
        self.use_scene(active);
        self.refresh_scene();
        let hovered = shown
            .iter()
            .find_map(|(pane, rect, response)| response.hover_pos().map(|at| (*pane, *rect, at)));
        self.mouse.over = hovered.map(|(pane, ..)| pane);
        let aimed = self.aim_pointer(ui, hovered);
        let cursor = aimed.map(|(at, _)| at);
        self.paint_pointer_tags(ui, hovered, cursor);
        let mut previewed = self.processor.preview(&self.doc, cursor, &self.typed);
        previewed.extend(self.gumball_preview());
        // A wall corner being dragged shows the walls as they would be (spec §4, live preview).
        let (drag_lines, drag_bodies) =
            wall_edit::drag_preview(&self.doc, self.corner_drag.as_ref());
        previewed.extend(drag_lines);
        // The previews and the faces they replace are made for each pane's own scene, since each
        // scene has its own origin: see `pane_frame`.
        for (pane, rect, _) in &shown {
            if self.inside_detail().is_some() && self.shows_sheet(*pane) {
                self.paint_still_sheet(ui, *pane, *rect);
                continue;
            }
            // This pane's own scene: its view and hidden layers, drawn again only if it changed.
            let id = self.scene_id_of(*pane);
            self.use_scene(id);
            self.refresh_scene();
            let frame = self.pane_frame(cursor, &previewed, drag_bodies.clone(), hovered, aimed);
            let drawing = self.pane_drawing(ui, *pane, *rect, &frame);
            let painter = ui.painter().with_clip_rect(rect.intersect(area));
            painter.add(egui_wgpu_callback(*rect, drawing));
            self.paint_pane_marks(ui, *pane, *rect, &frame);
            if self.inside_detail().is_some() {
                self.mark_inside(ui, area, *rect);
            }
        }
        // Picking and snapping read the active pane's scene, so it is held again once every pane
        // is drawn; scenes no pane shows any more are let go.
        let active = self.scene_id_of(self.active);
        self.use_scene(active);
        let live: Vec<SceneId> = shown
            .iter()
            .map(|(pane, _, _)| self.scene_id_of(*pane))
            .collect();
        self.scenes.retain(|id, _| live.contains(id));
    }

    /// Picked edges and faces stay picked, as Ctrl+Shift picks them for the gumball and the
    /// commands that follow (they were cleared every frame no command asked for them, so a
    /// Ctrl+Shift pick on a solid vanished at once). They go when the object they belong to
    /// changes, as its numbered edges and faces may then be other ones.
    fn drop_stale_picks(&mut self) {
        let picked = !self.doc.edge_selection().is_empty() || !self.doc.face_selection().is_empty();
        if picked && self.picked_parts_stale() {
            self.doc.select_edges(&[]);
            self.doc.select_faces(&[]);
            self.mouse.parts_on.clear();
        }
    }

    /// Places the viewports in `area`, each reaching to `reach` where it meets its edge, and
    /// handles the mouse in each: the panes shown, their rectangles and their responses.
    fn lay_out_panes(
        &mut self,
        ui: &mut egui::Ui,
        area: egui::Rect,
        reach: egui::Rect,
    ) -> Vec<(usize, egui::Rect, egui::Response)> {
        let mut shown = Vec::new();
        self.pane_areas = [None; VIEW_SLOTS];
        for (pane, visible) in pane_rects(area, self.maximised) {
            let rect = reaching(visible, area, reach);
            self.pane_areas[pane] = Some((rect, visible));
            self.frame_sheet(pane, rect, visible);
            let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            if self.shows_sheet(pane) {
                self.drop_view_on_sheet(ui, pane, rect, pane_size(rect), &response);
            }
            if self.inside_detail().is_some() && self.shows_sheet(pane) {
                // Around a detail being worked in, only moving the sheet and leaving the detail.
                if !self.sheet_double_click(pane, &response, pane_size(rect)) {
                    self.navigate(ui, pane, &response, pane_size(rect));
                }
                if self.inside_detail().is_some() {
                    self.active = crate::inside_detail::DETAIL_PANE;
                }
            } else {
                self.handle_mouse(ui, pane, &response, pane_size(rect));
            }
            shown.push((pane, rect, response));
        }
        // The detail worked in lies on top of its sheet.
        if let Some(&(_, rect, _)) = shown.first() {
            shown.extend(self.lay_out_detail(ui, rect));
        }
        shown
    }

    /// Where the pointer over `hovered` aims, and what it snaps to: while the view is being
    /// turned or slid, the aim holds where it was, so a height or a preview does not jump with
    /// the view.
    fn aim_pointer(&mut self, ui: &egui::Ui, hovered: Hovered) -> Aimed {
        let navigating =
            ui.input(|input| input.pointer.secondary_down() || input.pointer.middle_down());
        let held = self.held_aim;
        let aimed = hovered.and_then(|(pane, rect, position)| {
            let local = position - rect.min;
            let screen = [f64::from(local.x), f64::from(local.y)];
            let size = pane_size(rect);
            if self.takes_position() {
                self.aim(ui, pane, screen, size)
            } else {
                let plane = self.panes[pane].plane;
                let camera = &self.panes[pane].camera;
                camera
                    .plane_point(screen, size, &plane)
                    .map(|at| (at, None))
            }
        });
        let aimed = if navigating { held } else { aimed };
        self.held_aim = aimed;
        self.last_aim = aimed.map(|(at, _)| at);
        self.rest_on(ui.ctx(), aimed.and_then(|(_, hit)| hit));
        aimed
    }

    /// Beside the pointer: picking a point shows a crosshair and what the step measures; picking
    /// objects, edges or faces shows a small box.
    fn paint_pointer_tags(&self, ui: &egui::Ui, hovered: Hovered, cursor: Option<Point>) {
        let Some((.., position)) = hovered else {
            return;
        };
        if self.takes_position() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            // A rectangle's far corner shows width × depth.
            let corner = cursor.and_then(|at| self.processor.corner_size(&self.doc, at));
            if let Some((wide, deep)) = corner {
                let text = format!(
                    "{} × {}",
                    self.doc.length_text(wide),
                    self.doc.length_text(deep)
                );
                paint_cursor_tag(ui, position, &text);
            }
            // A number being typed for a size shows in the tag, as it drives the command.
            let typed = curva_document::units::parse_length(&self.typed, self.doc.state().unit);
            if corner.is_none()
                && let Some(value) =
                    typed.or_else(|| cursor.and_then(|at| self.processor.measure(&self.doc, at)))
            {
                paint_cursor_tag(ui, position, &self.doc.length_text(value));
            }
        }
        let picking = self.processor.current_request().is_some_and(|request| {
            matches!(
                request.kind,
                Kind::Objects | Kind::Edges | Kind::Faces | Kind::MeshParts
            )
        });
        if picking {
            let corner = position + egui::vec2(10.0, 10.0);
            ui.painter().rect_stroke(
                egui::Rect::from_min_size(corner, egui::Vec2::splat(8.0)),
                1.0,
                egui::Stroke::new(1.5, theme::current().text),
                egui::StrokeKind::Middle,
            );
        }
    }

    /// The frame one pane is drawn with: the previews, and the faces they replace, made for the
    /// scene that pane draws, so they sit where that scene's origin puts them.
    fn pane_frame(
        &mut self,
        cursor: Option<Point>,
        previewed: &[Curve],
        drag_bodies: Vec<curva_kernel::Body>,
        hovered: Hovered,
        aimed: Aimed,
    ) -> PaneFrame {
        let origin = self.drawing.origin;
        let edges = self.drawing.mesh_preview.edges(origin);
        let overlay = mesh_preview::with_edges(ghost_lines(previewed, origin), edges);
        // The ghost faces are kept for one origin; another pane's origin makes them again.
        if self.ghosted_origin != origin {
            self.ghosted.0.clear();
            self.ghosted_origin = origin;
        }
        let preview_faces = self.ghosted_preview(cursor, drag_bodies);
        let (faces, shapes) = self.faces_shown(cursor);
        PaneFrame {
            overlay,
            preview_faces,
            previewed: previewed.to_vec(),
            faces,
            shapes,
            hovered,
            aimed,
        }
    }

    /// The faces and shared shapes to draw: a solid the preview changes in place is left out, so
    /// the changed one shows in its place.
    fn faces_shown(
        &mut self,
        cursor: Option<Point>,
    ) -> (Arc<Vec<MeshVertex>>, Arc<Vec<curva_viewport::PlacedShape>>) {
        let replaced = self
            .processor
            .preview_replaces(&self.doc, cursor, &self.typed);
        if replaced.is_empty() {
            return (
                Arc::clone(&self.drawing.faces),
                Arc::clone(&self.drawing.shapes),
            );
        }
        if self.drawing.faces_without.0 != replaced {
            let origin = self.drawing.origin;
            let objects = &self.drawing.objects;
            let made =
                curva_viewport::scene_faces_without(&self.outlines, objects, &replaced, origin);
            let shapes =
                curva_viewport::scene_shapes_without(&self.drawing.shapes, objects, &replaced);
            self.drawing.faces_without = (replaced, Arc::new(made), Arc::new(shapes));
        }
        (
            Arc::clone(&self.drawing.faces_without.1),
            Arc::clone(&self.drawing.faces_without.2),
        )
    }
}

/// `seen` with only the hidden objects that can be shown, each drawn as if shown, so they alone
/// are drawn and picked while ShowSelected asks (#851).
fn only_hidden(doc: &curva_document::Document, seen: &State) -> State {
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

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{pos2, vec2};

    #[test]
    fn showselected_draws_the_hidden_objects_alone_as_if_shown() {
        let mut doc = curva_document::Document::default();
        let line = |y: f64| curva_kernel::Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap();
        let shown = doc.add(line(0.0));
        let hidden = doc.add(line(1.0));
        let off_layer = doc.add(line(2.0));
        let off = doc.add_layer("Off".to_owned());
        doc.move_to_layer(&[off_layer], off);
        doc.hide(&[hidden, off_layer]);
        doc.set_layer_visible(off, false);
        let alone = only_hidden(&doc, doc.state());
        let ids: Vec<(u64, bool)> = alone.objects.iter().map(|o| (o.id, o.hidden)).collect();
        assert_eq!(ids, vec![(hidden, false)]);
        assert!(doc.state().objects.iter().any(|o| o.id == shown));
    }

    fn area() -> egui::Rect {
        egui::Rect::from_min_size(pos2(10.0, 20.0), vec2(800.0, 600.0))
    }

    #[test]
    fn four_viewports_fill_the_area_without_overlapping() {
        let rects = pane_rects(area(), None);
        assert_eq!(rects.len(), VIEW_SLOTS);
        for (index, (_, one)) in rects.iter().enumerate() {
            assert!(area().contains_rect(*one));
            for (_, other) in &rects[index + 1..] {
                assert!(!one.intersects(*other));
            }
        }
    }

    #[test]
    fn viewports_are_arranged_as_in_rhino() {
        let panes = standard_panes();
        let rects = pane_rects(area(), None);
        let at = |view: StandardView| {
            let index = panes.iter().position(|pane| pane.view == view).unwrap();
            rects
                .iter()
                .find(|(pane, _)| *pane == index)
                .unwrap()
                .1
                .center()
        };
        let (top, perspective) = (at(StandardView::Top), at(StandardView::Perspective));
        let (front, right) = (at(StandardView::Front), at(StandardView::Right));
        assert!(top.x < perspective.x && top.y < front.y);
        assert!(front.x < right.x && perspective.y < right.y);
        assert_eq!(panes[PERSPECTIVE].view, StandardView::Perspective);
    }

    #[test]
    fn a_maximised_viewport_fills_the_area_alone() {
        assert_eq!(pane_rects(area(), Some(2)), [(2, area())]);
    }

    #[test]
    fn a_viewport_size_is_never_zero() {
        let squashed = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(0.0, 0.0));
        assert_eq!(pane_size(squashed), [1.0, 1.0]);
    }

    #[test]
    fn a_viewport_can_take_a_plane_of_its_own_and_lose_it_again() {
        let mut pane = Pane::new(StandardView::Top);
        let raised = CPlane {
            origin: [0.0, 0.0, 5.0],
            ..CPlane::WORLD_XY
        };
        pane.set_plane(raised);
        assert_eq!(pane.plane, raised);
        assert_eq!(
            pane.grid.len(),
            grid_lines_in(&raised, &pane.grid_look, [0.0; 3]).len()
        );
        assert!(pane.grid.iter().all(|v| v.position[2] == 5.0));
        pane.set_plane(pane.view.plane());
        assert_eq!(pane.plane, CPlane::WORLD_XY);
    }

    #[test]
    fn ghosts_do_not_outlive_a_preview_that_ended_when_the_origin_moves() {
        let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
        let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
        let drawn = ghost_faces_of(&mut ghosted, vec![body], [0.0; 3]);
        assert!(!drawn.is_empty());
        // The command ends in the same refresh that moves the origin, so no body is previewed.
        let moved = [3000.0, 0.0, 1000.0];
        forget_ghosts_on_move(&mut ghosted, [0.0; 3], moved);
        let after = ghost_faces_of(&mut ghosted, Vec::new(), moved);
        assert!(
            after.is_empty(),
            "{} ghosted corners are still drawn",
            after.len()
        );
    }

    #[test]
    fn ghosts_of_a_still_preview_are_measured_again_from_a_moved_origin() {
        let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
        let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
        let (from, to) = ([0.0; 3], [3000.0, 0.0, 1000.0]);
        ghost_faces_of(&mut ghosted, vec![body.clone()], from);
        forget_ghosts_on_move(&mut ghosted, from, to);
        let moved = ghost_faces_of(&mut ghosted, vec![body.clone()], to);
        let meshes = vec![body.mesh().unwrap()];
        assert_eq!(moved.as_slice(), ghost_faces(&meshes, to).as_slice());
        assert_ne!(moved.as_slice(), ghost_faces(&meshes, from).as_slice());
    }

    #[test]
    fn ghosts_stay_while_the_origin_stays() {
        let mut ghosted = (Vec::new(), Arc::new(Vec::new()));
        let body = curva_kernel::Body::cuboid([0.0; 3], [1000.0; 3]).unwrap();
        let origin = [0.0; 3];
        let first = ghost_faces_of(&mut ghosted, vec![body.clone()], origin);
        forget_ghosts_on_move(&mut ghosted, origin, origin);
        let again = ghost_faces_of(&mut ghosted, vec![body], origin);
        assert!(Arc::ptr_eq(&first, &again));
    }

    #[test]
    fn curva_opens_on_the_perspective_viewport_alone() {
        let rects = pane_rects(area(), STARTING_LAYOUT);
        assert_eq!(rects.len(), 1);
        assert_eq!(standard_panes()[rects[0].0].view, StandardView::Perspective);
        assert_eq!(rects[0].1, area());
    }
}
