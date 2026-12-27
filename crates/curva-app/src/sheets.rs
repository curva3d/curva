//! Layouts in the window (spec `layouts.md` §1): tabs along the bottom of the viewport area for the
//! model and each layout, and a layout shown as its sheet of paper in one view from above, with
//! pan and zoom as in any viewport. The model's viewports are kept aside while a sheet is open
//! and come back as they were.

use crate::*;

use theme::SHEET;
pub(crate) use theme::{MASSING_SKY, PAPER_INK};

/// A display mode's background, shading from the first colour at the top to the second at the
/// bottom, as its built-in style says: white paper in Hidden and Technical, the sky in Massing,
/// else the theme's.
pub(crate) fn mode_background(mode: DisplayMode) -> (egui::Color32, egui::Color32) {
    crate::styles::style_background(crate::styles::built_in_style(mode))
}

/// A layout open in the viewport area.
pub(crate) struct OpenSheet {
    /// The layout shown.
    pub(crate) layout: u64,
    /// The model's viewports, put back when the model is shown again.
    pub(crate) model: Option<crate::open_views::ModelViews>,
    /// Whether the sheet has been framed in the part of its pane the panels leave free.
    framed: bool,
}

/// The model as details draw it: its own outlines, meshes and lines, in paper ink, kept while it
/// does not change.
#[derive(Default)]
pub(crate) struct ModelForDetails {
    /// The state they were made from, compared quickly with `State::same_as`.
    made_from: Option<State>,
    /// For each set of layers hidden in details (most details hide none), the model drawn so.
    by_hidden: std::collections::HashMap<Vec<u64>, ModelScene>,
}

/// The model's lines and faces with some layers hidden, as details draw it.
#[derive(Default)]
pub(crate) struct ModelScene {
    meshes: MeshCache,
    scene: Arc<Vec<curva_viewport::Vertex>>,
    shaded_scene: Arc<Vec<curva_viewport::Vertex>>,
    faces: Arc<Vec<curva_viewport::MeshVertex>>,
    /// The turns of curved solids, which draw their silhouettes where faces hide nothing.
    turns: Arc<Vec<curva_viewport::PlacedTurn>>,
    /// The same of big meshes, held once each (#824).
    big_turns: Arc<Vec<curva_viewport::PlacedBigTurns>>,
    mesh_wires: Arc<Vec<curva_viewport::PlacedWires>>,
    /// What its positions are measured from: the middle of the model (#225).
    origin: Point,
    made: bool,
}

impl ModelScene {
    /// The model's lines a detail draws: with dark edges over `solid` faces (seams left out, as
    /// the Hidden and Technical modes draw them too), else the light wireframe ones.
    fn lines(&self, solid: bool) -> Arc<Vec<curva_viewport::Vertex>> {
        Arc::clone(if solid {
            &self.shaded_scene
        } else {
            &self.scene
        })
    }
}

/// Which sheet, if any, the viewport area shows.
#[derive(Default)]
pub(crate) struct Sheets {
    pub(crate) open: Option<OpenSheet>,
    /// The model drawn in details.
    pub(crate) model: ModelForDetails,
    /// The detail being worked in, by its frame (#873).
    pub(crate) entered: Option<u64>,
    /// The sheet's own drawing, kept while a detail on it is worked in.
    pub(crate) still: Option<Box<crate::inside_detail::StillSheet>>,
}

/// A layout's name as its tab shows it: its own, or "Layout 2" and so on when it has none.
pub(crate) fn layout_title(
    text: &Translations,
    layout: &curva_document::layouts::Layout,
    index: usize,
) -> String {
    if layout.name.is_empty() {
        text.render(&Message::with(
            "ui.layout.unnamed",
            vec![(index + 1).to_string()],
        ))
    } else {
        layout.name.clone()
    }
}

impl Curva {
    /// Shows whatever the document is working on: the model's viewports, or a layout's sheet.
    pub(crate) fn follow_space(&mut self) {
        let wanted = self.doc.space();
        let showing = self.open_layout();
        // Inside a detail the document works on the model, and its sheet stays open.
        if self.inside_detail().is_some() {
            if wanted.is_none() {
                return;
            }
            self.leave_detail();
            self.doc.set_space(wanted);
        }
        if wanted == showing {
            return;
        }
        let model = match self.sheets.open.take() {
            Some(open) => open.model,
            None => Some(self.swap_views(crate::open_views::ModelViews {
                panes: standard_panes(),
                shown: Shown::One(PERSPECTIVE),
                split: Split::HALVES,
                active: PERSPECTIVE,
            })),
        };
        let sheet = wanted.and_then(|id| self.doc.layout(id).cloned());
        match sheet {
            None => {
                if let Some(model) = model {
                    self.swap_views(model);
                }
            }
            Some(layout) => {
                let mut pane = Pane::new(StandardView::Top);
                pane.grid = Arc::default();
                // Its own name, where the model's views say Top or Perspective.
                let index = self.doc.layouts().iter().position(|l| l.id == layout.id);
                pane.named = Some(layout_title(&self.text, &layout, index.unwrap_or(0)));
                self.panes[PERSPECTIVE] = pane;
                self.sheets.open = Some(OpenSheet {
                    layout: layout.id,
                    model,
                    framed: false,
                });
            }
        }
        self.drawn = None;
    }

    /// The first time a sheet is shown, frames it in `visible`, the part of the pane's `rect` the
    /// panels leave free, with a little room around it.
    pub(crate) fn frame_sheet(&mut self, pane: usize, rect: egui::Rect, visible: egui::Rect) {
        if !self.shows_sheet(pane) || visible.width() < 1.0 || visible.height() < 1.0 {
            return;
        }
        let Some(open) = self.sheets.open.as_mut().filter(|o| !o.framed) else {
            return;
        };
        let Some([w, h]) = self.doc.layout(open.layout).map(|l| l.size) else {
            return;
        };
        open.framed = true;
        // World units per point, so the sheet and a margin fit the free part.
        let margin = 1.08;
        let per_point =
            (w * margin / f64::from(visible.width())).max(h * margin / f64::from(visible.height()));
        let offset = rect.center() - visible.center();
        let centre = [
            w / 2.0 + f64::from(offset.x) * per_point,
            h / 2.0 - f64::from(offset.y) * per_point,
        ];
        let half_height = f64::from(rect.height()) * per_point / 2.0;
        self.panes[pane]
            .camera
            .show_exactly([centre[0], centre[1], 0.0], half_height);
        self.panes[pane].settled = self.panes[pane].camera;
    }

    /// Draws each detail on the open sheet, then the sheet's own objects again over them, as Rhino
    /// draws a layout's objects on top of its details (#826).
    pub(crate) fn paint_sheet_over_details(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        frame: &PaneFrame,
    ) {
        let frames = self.paint_details(ui, pane, rect, pane_size(rect));
        if !frames.is_empty() {
            let mut over = self.pane_drawing(ui, pane, rect, frame);
            over.over = frames;
            ui.painter()
                .with_clip_rect(rect)
                .add(egui_wgpu_callback(rect, over));
        }
    }

    /// Draws a sheet behind the detail being worked in, from its own kept drawing: its objects, its
    /// other details and its page, with nothing of what the pointer is doing.
    pub(crate) fn paint_still_sheet(&mut self, ui: &egui::Ui, pane: usize, rect: egui::Rect) {
        self.with_still_sheet(|app| {
            let frame = PaneFrame {
                overlay: Arc::default(),
                preview_faces: Arc::default(),
                previewed: Vec::new(),
                faces: Arc::clone(&app.drawing.faces),
                shapes: Arc::clone(&app.drawing.shapes),
                hovered: None,
                aimed: None,
            };
            let drawing = app.pane_drawing(ui, pane, rect, &frame);
            ui.painter().add(egui_wgpu_callback(rect, drawing));
            app.paint_sheet_over_details(ui, pane, rect, &frame);
            app.paint_page(ui, pane, rect);
        });
    }

    /// Draws the frame of the detail being worked in, shown at `shown` in the view `area`, thicker,
    /// as Rhino 8 does (measured 6 December 2026, #1003). Rhino's frame goes from one pixel to
    /// two, inward from its edge, in the frame's own colour; here it is two points, in the colour
    /// the frame has on the paper.
    pub(crate) fn mark_inside(&self, ui: &egui::Ui, area: egui::Rect, shown: egui::Rect) {
        let ink = self
            .inside_detail()
            .and_then(|frame| self.sheets.still.as_ref()?.colour_of(frame))
            .unwrap_or(PAPER_INK);
        let [r, g, b] = ink.map(|c| (c * 255.0) as u8);
        ui.painter().with_clip_rect(area).rect_stroke(
            shown,
            0.0,
            egui::Stroke::new(2.0, egui::Color32::from_rgb(r, g, b)),
            egui::StrokeKind::Inside,
        );
    }

    /// Draws each detail on the open sheet: the model, seen through the detail's own camera, in
    /// the detail's frame (spec `layouts.md` §2). A scaled detail shows exactly as much model as
    /// its scale and frame allow. Returns the frames drawn, on screen, for the sheet's own objects
    /// to go over (#826).
    pub(crate) fn paint_details(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) -> Vec<egui::Rect> {
        let Some(layout) = self
            .sheets
            .open
            .as_ref()
            .filter(|_| self.shows_sheet(pane))
            .and_then(|open| self.doc.layout(open.layout).cloned())
        else {
            return Vec::new();
        };
        // Each detail draws as its view says, with its own frame, scale and pan.
        let details: Vec<_> = self
            .doc
            .details_on(layout.id)
            .into_iter()
            .map(|(detail, extent)| (self.doc.detail_as_drawn(&detail), extent))
            .collect();
        if details.is_empty() {
            return Vec::new();
        }
        self.refresh_model_for_details();
        let sheet_camera = self.panes[pane].camera;
        let mut frames = Vec::new();
        for (slot, (detail, [low, high])) in details
            .iter()
            .take(curva_viewport::DETAIL_SLOTS)
            .enumerate()
        {
            let corner = |x: f64, y: f64| {
                sheet_camera
                    .project([x, y, 0.0], size)
                    .map(|[sx, sy]| rect.min + egui::vec2(sx as f32, sy as f32))
            };
            let (Some(a), Some(b)) = (corner(low[0], low[1]), corner(high[0], high[1])) else {
                continue;
            };
            let shown = egui::Rect::from_two_pos(a, b);
            let on_screen = shown.intersect(rect);
            if on_screen.width() < 2.0 || on_screen.height() < 2.0 {
                continue;
            }
            // How much model the frame's height shows, at the detail's scale if it has one.
            let model_height = self.detail_model_height(detail, high[1] - low[1]);
            // The detail clips to its frame and its crop, as the print does.
            let to_mm = layout.unit.millimetres();
            let model_mm = self.doc.state().unit.millimetres();
            let clip = curva_viewport::print::detail_clip_mm(
                detail,
                [*low, *high],
                model_height,
                to_mm,
                model_mm,
            );
            let (Some(c0), Some(c1)) = (
                corner(clip[0][0] / to_mm, clip[0][1] / to_mm),
                corner(clip[1][0] / to_mm, clip[1][1] / to_mm),
            ) else {
                continue;
            };
            let on_screen = on_screen.intersect(egui::Rect::from_two_pos(c0, c1));
            if on_screen.width() < 2.0 || on_screen.height() < 2.0 {
                continue;
            }
            // The one worked in is drawn live over the sheet, as a pane of its own.
            if self.inside_detail() != Some(detail.frame) {
                let slot = VIEW_SLOTS + slot;
                let drawing = self.detail_drawing(ui, slot, detail, model_height, shown);
                ui.painter()
                    .with_clip_rect(on_screen)
                    .add(egui_wgpu_callback(shown, drawing));
            }
            frames.push(on_screen);
        }
        self.paint_detail_titles(ui, pane, rect, size, layout.id, &details);
        frames
    }

    /// The drawing titles of a sheet's details, where the paper prints them: the same place, in the sheet's text style.
    fn paint_detail_titles(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        layout: u64,
        details: &[(curva_document::layouts::Detail, [[f64; 2]; 2])],
    ) {
        let sheet_camera = self.panes[pane].camera;
        let painter = ui.painter().with_clip_rect(rect);
        for (detail, _) in details {
            let Some(place) =
                curva_viewport::print::detail_title_place(&self.doc, layout, detail.frame)
            else {
                continue;
            };
            let to_px = |p: [f64; 2]| {
                sheet_camera
                    .project([p[0], p[1], 0.0], size)
                    .map(|[x, y]| rect.min + egui::vec2(x as f32, y as f32))
            };
            let (Some(at), Some(end)) = (
                to_px(place.origin),
                to_px([place.origin[0] + place.height, place.origin[1]]),
            ) else {
                continue;
            };
            let letters = end.x - at.x;
            if letters < 1.0 {
                continue;
            }
            painter.text(
                at,
                egui::Align2::LEFT_BOTTOM,
                place.words,
                egui::FontId::proportional(letters),
                ui.visuals().text_color(),
            );
        }
    }
    /// What a detail hands the graphics card, drawn in view `slot` at `shown` on screen: the
    /// model, `model_height` high in the frame, seen through the detail's own camera in its
    /// display mode, on paper.
    fn detail_drawing(
        &mut self,
        ui: &egui::Ui,
        slot: usize,
        detail: &curva_document::layouts::Detail,
        model_height: f64,
        shown: egui::Rect,
    ) -> curva_viewport::Drawing {
        let camera = curva_viewport::Camera::of_detail(detail, model_height);
        let style = crate::styles::named_style(&detail.display);
        let hidden = self.doc.detail_as_drawn(detail).hidden_layers;
        let model = self.model_scene(&hidden);
        let scene = model.lines(style.solid());
        let turns = Arc::clone(&model.turns);
        let big_turns = Arc::clone(&model.big_turns);
        let mesh_wires = Arc::clone(&model.mesh_wires);
        let model_faces = Arc::clone(&model.faces);
        let origin = model.origin;
        // The camera measured as the model's positions are, from its middle (#225).
        let camera = camera.measured_from(origin);
        let (clips, faces, section_lines) = self.clipped_view(
            curva_document::clipping::ClipView::Detail(detail.frame),
            &model_faces,
            origin,
        );
        curva_viewport::Drawing {
            clips,
            slot,
            grid: Arc::default(),
            scene,
            faces,
            section_lines,
            shapes: Arc::default(),
            circles: Arc::default(),
            turns,
            big_turns,
            mesh_wires,
            overlay: Arc::default(),
            preview_faces: Arc::default(),
            objects: Arc::default(),
            selection: Arc::default(),
            matrix: camera.matrix(f64::from(shown.width() / shown.height())),
            light: camera.forward().map(|value| value as f32),
            style,
            area: shown,
            frame: ui.ctx().cumulative_frame_nr(),
            background: SHEET,
            background_low: SHEET,
            camera,
            over: Vec::new(),
        }
    }

    /// Makes the model's lines and faces for details again when the model has changed.
    fn refresh_model_for_details(&mut self) {
        let model = &mut self.sheets.model;
        if !model
            .made_from
            .as_ref()
            .is_some_and(|state| state.same_as(self.doc.state()))
        {
            for scene in model.by_hidden.values_mut() {
                scene.made = false;
            }
            model.made_from = Some(self.doc.state().clone());
        }
    }

    /// The model drawn with `hidden` layers out of sight, made when first wanted after a change.
    fn model_scene(&mut self, hidden: &[u64]) -> &ModelScene {
        let mut key = hidden.to_vec();
        key.sort_unstable();
        let state = self.doc.state();
        let scene = self.sheets.model.by_hidden.entry(key.clone()).or_default();
        if !scene.made {
            // The same model with those layers switched off; objects are shared, not copied.
            let mut seen = state.clone();
            for layer in &mut seen.layers {
                if key.contains(&layer.id) {
                    layer.visible = false;
                }
            }
            scene.meshes.fields = curva_document::fields::FieldContext::now(self.doc.path());
            let outlines = Outlines::of_space(&seen, None, &mut scene.meshes).inked(PAPER_INK);
            let origin = outlines.drawing_origin();
            scene.scene = Arc::new(curva_viewport::object_lines_from(&outlines, &[], origin));
            scene.shaded_scene = Arc::new(curva_viewport::shaded_object_lines_from(
                &outlines,
                &[],
                origin,
            ));
            scene.faces = Arc::new(curva_viewport::face_vertices_from(&outlines, &[], origin));
            let parts = curva_viewport::SceneParts::shared(&outlines);
            scene.turns = Arc::new(parts.turns);
            scene.big_turns = Arc::new(parts.big_turns);
            scene.mesh_wires = Arc::new(parts.mesh_wires);
            scene.origin = origin;
            scene.made = true;
        }
        scene
    }

    /// The detail under a point of the sheet pane, by its frame, with its corners on the sheet
    /// and on screen.
    pub(crate) fn detail_at(
        &self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        at: egui::Pos2,
    ) -> Option<(u64, egui::Rect)> {
        let layout = self.sheets.open.as_ref()?.layout;
        let camera = &self.panes[pane].camera;
        self.doc
            .details_on(layout)
            .into_iter()
            .rev()
            .find_map(|(detail, [low, high])| {
                let corner = |x: f64, y: f64| {
                    camera
                        .project([x, y, 0.0], size)
                        .map(|[sx, sy]| rect.min + egui::vec2(sx as f32, sy as f32))
                };
                let shown =
                    egui::Rect::from_two_pos(corner(low[0], low[1])?, corner(high[0], high[1])?);
                shown.contains(at).then_some((detail.frame, shown))
            })
    }

    /// Where the detail framed by `frame` lies on screen in the sheet pane.
    pub(crate) fn detail_on_screen(
        &self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        frame: u64,
    ) -> Option<egui::Rect> {
        let (_, [low, high]) = self
            .doc
            .details_on(self.open_layout().unwrap_or_default())
            .into_iter()
            .find(|(d, _)| d.frame == frame)?;
        let camera = &self.panes[pane].camera;
        let corner = |x: f64, y: f64| {
            camera
                .project([x, y, 0.0], size)
                .map(|[sx, sy]| rect.min + egui::vec2(sx as f32, sy as f32))
        };
        Some(egui::Rect::from_two_pos(
            corner(low[0], low[1])?,
            corner(high[0], high[1])?,
        ))
    }

    /// Whether the pane shows a sheet rather than the model.
    pub(crate) fn shows_sheet(&self, pane: usize) -> bool {
        self.sheets.open.is_some() && pane == PERSPECTIVE
    }

    /// The background a pane is drawn on: paper for a sheet, else its display mode's. A detail
    /// being worked in takes its display mode's too, with the grid, as Rhino 8 draws an active
    /// detail as a viewport of the model (measured 6 December 2026, #1003).
    pub(crate) fn pane_background(&self, pane: usize) -> (egui::Color32, egui::Color32) {
        if self.shows_sheet(pane) {
            (SHEET, SHEET)
        } else {
            crate::styles::style_background(&self.pane_view_style(pane))
        }
    }

    /// What objects in the standard colour are drawn in: ink on a sheet's paper; a detail being
    /// worked in draws the model as its own viewports do, on their background (#1003).
    pub(crate) fn standard_ink(&self) -> [f32; 3] {
        if self.in_flat_space() {
            PAPER_INK
        } else {
            theme::current().viewport.ink
        }
    }

    /// The open sheet's own places to snap to, when the model is not being worked in a detail: its
    /// four corners, then the middles of its four edges. Empty otherwise.
    pub(crate) fn sheet_snap_places(&self) -> Vec<Point> {
        let Some(open) = self.sheets.open.as_ref() else {
            return Vec::new();
        };
        if self.inside_detail().is_some() {
            return Vec::new();
        }
        self.doc
            .layout(open.layout)
            .map_or_else(Vec::new, |layout| page_places(layout.size))
    }

    /// Where the open sheet's paper lies on screen in `pane`, if it shows there.
    pub(crate) fn page_on_screen(&self, pane: usize, rect: egui::Rect) -> Option<egui::Rect> {
        let open = self
            .sheets
            .open
            .as_ref()
            .filter(|_| self.shows_sheet(pane))?;
        let [w, h] = self.doc.layout(open.layout)?.size;
        let camera = &self.panes[pane].camera;
        let corner = |p: Point| {
            camera
                .project(p, pane_size(rect))
                .map(|[x, y]| rect.min + egui::vec2(x as f32, y as f32))
        };
        Some(egui::Rect::from_two_pos(
            corner([0.0; 3])?,
            corner([w, h, 0.0])?,
        ))
    }
}

/// A sheet's own places to snap to ([`page_places`]) as its corners and its edge middles; neither
/// when there are no places, as when no sheet is open.
pub(crate) fn corners_and_middles(places: &[Point]) -> (&[Point], &[Point]) {
    places.split_at_checked(4).unwrap_or_default()
}

/// The four corners of a sheet of `[width, height]` on its paper, then the middles of its four
/// edges, in the paper's own millimetres (the sheet lies from the origin to its size).
pub(crate) fn page_places([w, h]: [f64; 2]) -> Vec<Point> {
    let z = 0.0;
    vec![
        [0.0, 0.0, z],
        [w, 0.0, z],
        [w, h, z],
        [0.0, h, z],
        [w / 2.0, 0.0, z],
        [w, h / 2.0, z],
        [w / 2.0, h, z],
        [0.0, h / 2.0, z],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewports::Pane;
    use curva_viewport::{Outlines, SnapKind, SnapSet};

    #[test]
    fn with_no_sheet_open_there_is_nothing_of_a_sheet_to_snap_to() {
        let (corners, middles) = corners_and_middles(&[]);
        assert!(corners.is_empty() && middles.is_empty());
        let places = page_places([297.0, 210.0]);
        let (corners, middles) = corners_and_middles(&places);
        assert_eq!((corners.len(), middles.len()), (4, 4));
    }

    #[test]
    fn a_sheet_has_its_corners_then_its_edge_middles() {
        let places = page_places([297.0, 210.0]);
        assert_eq!(places.len(), 8);
        assert_eq!(places[1], [297.0, 0.0, 0.0]);
        assert_eq!(places[2], [297.0, 210.0, 0.0]);
        assert_eq!(places[4], [148.5, 0.0, 0.0]);
        assert_eq!(places[5], [297.0, 105.0, 0.0]);
    }

    #[test]
    fn the_cursor_near_a_sheet_corner_snaps_to_it_exactly() {
        let size = [800.0, 600.0];
        let pane = Pane::new(StandardView::Perspective);
        let places = page_places([297.0, 210.0]);
        let mut outlines = Outlines::default();
        let (corners, middles) = places.split_at(4);
        outlines.add_snap_places(SnapKind::End, corners);
        outlines.add_snap_places(SnapKind::Mid, middles);
        outlines.prepare_snapping();
        for target in [[297.0, 210.0, 0.0], [148.5, 0.0, 0.0]] {
            let screen = pane.camera.project(target, size).unwrap();
            let hit = outlines
                .snap(
                    &pane.camera,
                    [screen[0] + 3.0, screen[1] - 2.0],
                    size,
                    &SnapSet::default(),
                    None,
                )
                .expect("a sheet place is in reach");
            assert_eq!(hit.point, target);
        }
    }
}
