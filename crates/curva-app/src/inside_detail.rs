//! Working inside a detail (#873), as Rhino does: double-click one and it is a window into the model.
//! The document works on the model, and the detail is a viewport of its own on the sheet, so
//! picking, snaps, the gumball, previews and every command need no code of their own. The sheet
//! behind it is kept as it was drawn until the detail is left.

use crate::*;

/// The pane a detail being worked in uses: the model's panes are put away while a sheet is open, and
/// the sheet takes [`PERSPECTIVE`].
pub(crate) const DETAIL_PANE: usize = 0;

/// The open sheet's own drawing, kept while the model is drawn in a detail.
#[derive(Default)]
pub(crate) struct StillSheet {
    drawing: ViewportCache,
    scene: Arc<Vec<curva_viewport::Vertex>>,
    outlines: Outlines,
}

impl StillSheet {
    /// The colour the sheet shows object `id` in when it is not selected; `None` when the sheet
    /// does not draw it.
    pub(crate) fn colour_of(&self, id: u64) -> Option<[f32; 3]> {
        self.outlines.colour_of(id, &[])
    }
}

/// Half of what a flat or perspective view shows up and down at its target.
fn half_height(camera: &curva_viewport::Camera) -> f64 {
    let mut unit = *camera;
    unit.show_exactly(camera.target, 1.0);
    camera.distance / unit.distance
}

impl Curva {
    /// The detail being worked in, if any.
    pub(crate) fn inside_detail(&self) -> Option<u64> {
        self.sheets.entered.filter(|_| self.sheets.open.is_some())
    }

    /// The open sheet, whichever space the document works on.
    pub(crate) fn open_layout(&self) -> Option<u64> {
        self.sheets.open.as_ref().map(|open| open.layout)
    }

    /// The crop of the detail being worked in, if it has one: what is outside it is not snapped to or picked.
    pub(crate) fn crop_keep(&self) -> Option<curva_viewport::print::CropKeep> {
        let frame = self.inside_detail()?;
        let layout = self.open_layout()?;
        let crop = self
            .doc
            .details_on(layout)
            .into_iter()
            .find(|(d, _)| d.frame == frame)?
            .0
            .crop?;
        Some(curva_viewport::print::CropKeep {
            crop,
            model_mm: self.doc.state().unit.millimetres(),
        })
    }

    /// The objects a pick finds when the crop of the detail being worked in is on: a click inside the crop
    /// finds what is drawn there, and a click outside finds nothing.
    pub(crate) fn cropped_pick(
        &self,
        camera: &curva_viewport::Camera,
        screen: [f64; 2],
        size: [f64; 2],
        ids: Vec<u64>,
    ) -> Vec<u64> {
        match self.crop_keep() {
            Some(keep) if !keep.contains(camera, screen, size) => Vec::new(),
            _ => ids,
        }
    }

    /// The window from `a` to `b`, cut to the crop of the detail being worked in: only the parts drawn inside
    /// the crop count. `None` when none of the window is inside.
    pub(crate) fn crop_window(
        &self,
        camera: &curva_viewport::Camera,
        a: [f64; 2],
        b: [f64; 2],
        size: [f64; 2],
    ) -> Option<([f64; 2], [f64; 2])> {
        match self.crop_keep() {
            Some(keep) => keep.clip_window(camera, a, b, size),
            None => Some((a, b)),
        }
    }

    /// How much model a detail shows from its bottom to its top: by its scale if it has one.
    pub(crate) fn detail_model_height(
        &self,
        detail: &curva_document::layouts::Detail,
        paper_height: f64,
    ) -> f64 {
        let paper_mm = self
            .open_layout()
            .and_then(|id| self.doc.layout(id))
            .map_or(1.0, |l| l.unit.millimetres());
        detail.scale.map_or(detail.distance, |scale| {
            paper_height * paper_mm / scale / self.doc.state().unit.millimetres()
        })
    }

    /// The detail framed by `frame`, with its frame's height on the paper.
    fn detail_and_height(&self, frame: u64) -> Option<(curva_document::layouts::Detail, f64)> {
        self.doc
            .details_on(self.open_layout()?)
            .into_iter()
            .find(|(d, _)| d.frame == frame)
            .map(|(d, [low, high])| (self.doc.detail_as_drawn(&d), high[1] - low[1]))
    }

    /// The camera a detail looks through.
    pub(crate) fn detail_camera(
        &self,
        detail: &curva_document::layouts::Detail,
        height: f64,
    ) -> curva_viewport::Camera {
        curva_viewport::Camera::of_detail(detail, self.detail_model_height(detail, height))
    }

    /// Enters the detail framed by `frame`, leaving any other first.
    pub(crate) fn enter_detail(&mut self, frame: u64) {
        self.leave_detail();
        let Some((detail, height)) = self.detail_and_height(frame) else {
            return;
        };
        let view = StandardView::from_key(&detail.projection).unwrap_or(StandardView::Top);
        let mut pane = Pane::new(view);
        pane.camera = self.detail_camera(&detail, height);
        pane.settled = pane.camera;
        pane.set_style(&detail.display);
        self.panes[DETAIL_PANE] = pane;
        self.active = DETAIL_PANE;
        self.sheets.still = Some(Box::new(StillSheet {
            drawing: std::mem::take(&mut self.drawing),
            scene: std::mem::take(&mut self.scene),
            outlines: std::mem::take(&mut self.outlines),
        }));
        self.sheets.entered = Some(frame);
        self.doc.set_space(None);
        self.share_work_plane();
        self.drawn = None;
    }

    /// Leaves the detail being worked in, if any: the document works on the sheet again.
    pub(crate) fn leave_detail(&mut self) {
        if let Some(frame) = self.inside_detail() {
            self.keep_detail_view(frame);
        }
        if self.sheets.entered.take().is_none() {
            return;
        }
        if let Some(still) = self.sheets.still.take() {
            self.drawing = still.drawing;
            self.scene = still.scene;
            self.outlines = still.outlines;
        }
        self.doc.set_space(self.open_layout());
        self.active = PERSPECTIVE;
        self.drawn = None;
    }

    /// Works on the model or on a layout, leaving any detail first, as the Layouts panel asks.
    pub(crate) fn go_to_space(&mut self, space: Option<u64>) {
        self.leave_detail();
        self.doc.set_space(space);
    }

    /// Runs `paint` with the sheet's own drawing in place of the model's.
    pub(crate) fn with_still_sheet(&mut self, paint: impl FnOnce(&mut Self)) {
        let Some(mut still) = self.sheets.still.take() else {
            paint(self);
            return;
        };
        let swap = |app: &mut Self, still: &mut StillSheet| {
            std::mem::swap(&mut app.drawing, &mut still.drawing);
            std::mem::swap(&mut app.scene, &mut still.scene);
            std::mem::swap(&mut app.outlines, &mut still.outlines);
        };
        swap(self, &mut still);
        paint(self);
        swap(self, &mut still);
        self.sheets.still = Some(still);
    }

    /// A click on a detail selects its frame, as Rhino selects a viewport: its grips then show at
    /// the frame's corners, and dragging them moves or resizes the detail (the detail is drawn from
    /// its frame). Only a plain click that does not move, outside a running command. Returns
    /// whether it selected a detail.
    pub(crate) fn sheet_click_selects_detail(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if !self.shows_sheet(pane) || !response.clicked() || self.processor.is_running() {
            return false;
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        match self.detail_at(pane, response.rect, size, at) {
            Some((frame, _)) => {
                self.doc.select(&[frame]);
                true
            }
            None => false,
        }
    }

    /// Double-clicks on the sheet, as Rhino takes them: on a detail, it is entered (the newest where
    /// they overlap); elsewhere on the paper or the desk, the detail being worked in is left. They
    /// are left alone while a command runs. Returns whether it was one.
    pub(crate) fn sheet_double_click(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if !self.shows_sheet(pane) || !response.double_clicked() || self.processor.is_running() {
            return false;
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        match self.detail_at(pane, response.rect, size, at) {
            Some((frame, _)) => self.enter_detail(frame),
            None => self.leave_detail(),
        }
        true
    }

    /// The detail pane where it lies on the sheet's `pane`, handling the mouse in it; `None` when no
    /// detail is being worked in.
    pub(crate) fn lay_out_detail(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
    ) -> Option<(usize, egui::Rect, egui::Response)> {
        let frame = self.inside_detail()?;
        let Some(shown) = self.detail_on_screen(PERSPECTIVE, rect, pane_size(rect), frame) else {
            // Its frame is gone, as by Undo.
            self.leave_detail();
            return None;
        };
        self.pane_areas[DETAIL_PANE] = Some((shown, shown));
        let id = ui.scope_id().with(("detail pane", frame));
        let response = ui.interact(shown, id, egui::Sense::click_and_drag());
        let size = pane_size(shown);
        self.handle_mouse(ui, DETAIL_PANE, &response, size);
        // Only once the view stands still: a changed layout draws the whole model again.
        let moving = ui.input(|input| {
            input.pointer.any_down() || input.smooth_scroll_delta != egui::Vec2::ZERO
        });
        let locked = self.detail_locked(frame);
        if !moving || locked {
            self.keep_detail_view(frame);
        }
        Some((DETAIL_PANE, shown, response))
    }

    /// Whether a detail's view cannot move: the detail is locked, or the saved view it shows is
    /// (spec layouts-and-views-panels.md §4).
    fn detail_locked(&self, frame: u64) -> bool {
        self.doc.detail_of(frame).is_some_and(|(_, d)| d.locked)
            || self.doc.detail_view(frame).is_some_and(|view| view.locked)
    }

    /// What is drawn of the model: in a detail, without the layers hidden in it.
    pub(crate) fn state_to_draw(&self) -> std::borrow::Cow<'_, State> {
        let state = self.doc.state();
        let hidden = self
            .inside_detail()
            .and_then(|frame| self.doc.detail_of(frame))
            .map(|(_, detail)| &detail.hidden_layers)
            .filter(|hidden| !hidden.is_empty());
        let Some(hidden) = hidden else {
            return std::borrow::Cow::Borrowed(state);
        };
        // Objects are shared, not copied.
        let mut seen = state.clone();
        for layer in &mut seen.layers {
            if hidden.contains(&layer.id) {
                layer.visible = false;
            }
        }
        std::borrow::Cow::Owned(seen)
    }

    /// The detail remembers how its pane looks now; a locked one's view goes back to the detail's.
    fn keep_detail_view(&mut self, frame: u64) {
        let Some((detail, height)) = self.detail_and_height(frame) else {
            return;
        };
        let kept = self.detail_camera(&detail, height);
        let camera = self.panes[DETAIL_PANE].camera;
        if self.detail_locked(frame) {
            self.panes[DETAIL_PANE].camera = kept;
            return;
        }
        let view = self.panes[DETAIL_PANE].view;
        let (shows, showed) = (2.0 * half_height(&camera), 2.0 * half_height(&kept));
        // An orbit turns the direction: that is the view's, and it is `kept`'s direction that a
        // linked detail shows (the detail is drawn from its view).
        let turned = !camera.looks_as(&kept) || view.key() != detail.projection;
        // Only a real change: rounding alone would write to the model every frame.
        let still = !turned
            && curva_kernel::gap(camera.target, kept.target) <= 1e-9 * showed
            && (shows / showed - 1.0).abs() <= 1e-9;
        if still {
            return;
        }
        let look = camera.detail_look(view);
        let linked = self.doc.detail_view(frame).is_some();
        if turned && linked {
            let key = view.key().to_owned();
            if let Ok(others) = self.doc.change_linked_view(frame, |v| {
                v.kind = key;
                v.look = look;
                v.axes = None;
            }) {
                let name = self
                    .doc
                    .detail_view(frame)
                    .map(|v| v.name.clone())
                    .unwrap_or_default();
                let line = self.text.render(&crate::Message::with(
                    "done.detail_orbit_view",
                    vec![name, others.to_string()],
                ));
                self.processor.note(line);
            }
        }
        let per_height = self.detail_model_height(
            &curva_document::layouts::Detail {
                crop: None,
                scale: Some(1.0),
                ..detail.clone()
            },
            height,
        );
        let flat = camera.is_parallel();
        self.doc.change_detail(frame, |d| {
            if !linked {
                view.key().clone_into(&mut d.projection);
                d.look = look;
            }
            d.target = camera.target;
            d.distance = shows;
            d.scale = flat.then(|| (per_height / shows).clamp(1e-6, 1e3));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_says_how_much_it_shows() {
        for view in [StandardView::Top, StandardView::Perspective] {
            let mut camera = view.camera();
            camera.show_exactly([3.0, 4.0, 0.0], 12.5);
            assert!((half_height(&camera) - 12.5).abs() < 1e-9, "{view:?}");
        }
    }
}
