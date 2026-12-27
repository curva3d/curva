//! What each viewport draws in a frame: the drawing handed to the graphics card, and what egui
//! paints over it.

use crate::*;

impl Curva {
    /// What viewport `pane` hands the graphics card this frame: its grid, the scene clipped for
    /// it, its camera and its display mode.
    pub(crate) fn pane_drawing(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        frame: &PaneFrame,
    ) -> Drawing {
        let size = pane_size(rect);
        let origin = self.drawing.origin;
        // Clipping planes cut the model's viewports, never a sheet.
        let (clips, pane_faces, section_lines) = if self.shows_sheet(pane) {
            (Vec::new(), Arc::clone(&frame.faces), Arc::default())
        } else {
            let view = self.inside_detail().map_or(
                curva_document::clipping::ClipView::Viewport(pane),
                curva_document::clipping::ClipView::Detail,
            );
            self.clipped_view(view, &frame.faces, origin)
        };
        let look = self.grid_look(pane, self.panes[pane].camera.distance);
        self.panes[pane].restyle_grid(look);
        if self.panes[pane].grid_origin != origin {
            let pane = &mut self.panes[pane];
            pane.grid_origin = origin;
            pane.set_plane(pane.plane);
        }
        // The camera as the scene is measured, from its origin (#225).
        let camera = self.panes[pane].camera.measured_from(origin);
        let style = self.pane_style(pane);
        // A plan drawn from its page, when the setting is on (live-plans spec §2); the model otherwise.
        let (scene, faces) = match self.plan_page_drawing(pane) {
            Some(page) => page,
            None => (self.scene_for(&style), pane_faces),
        };
        Drawing {
            clips,
            slot: pane,
            // No grid on a layout's paper, as in Rhino 8, whose page shows none even with its grid
            // on (#830); a detail being worked in shows the model's, as Rhino's active one does
            // (#1003).
            grid: if self.settings.grid && !self.shows_sheet(pane) {
                Arc::clone(&self.panes[pane].grid)
            } else {
                Arc::default()
            },
            scene,
            faces,
            section_lines,
            shapes: Arc::clone(&frame.shapes),
            circles: Arc::clone(&self.drawing.circles),
            turns: Arc::clone(&self.drawing.turns),
            big_turns: Arc::clone(&self.drawing.big_turns),
            mesh_wires: Arc::clone(&self.drawing.mesh_wires),
            objects: Arc::clone(&self.drawing.objects),
            selection: Arc::clone(&self.drawing.selection),
            overlay: Arc::clone(&frame.overlay),
            preview_faces: Arc::clone(&frame.preview_faces),
            matrix: camera.matrix(size[0] / size[1]),
            light: camera.forward().map(|value| value as f32),
            style,
            area: rect,
            frame: ui.ctx().cumulative_frame_nr(),
            background: self.pane_background(pane).0,
            background_low: self.pane_background(pane).1,
            camera,
            over: Vec::new(),
        }
    }

    /// What egui paints over viewport `pane`: details and the sheet's desk, points, grips, picked
    /// parts, the gumball, guides, the snap marker and a selection box being dragged.
    pub(crate) fn paint_pane_marks(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        frame: &PaneFrame,
    ) {
        let size = pane_size(rect);
        self.paint_sheet_over_details(ui, pane, rect, frame);
        self.paint_page(ui, pane, rect);
        self.paint_points(ui, pane, rect, size, &frame.previewed);
        self.paint_grips(ui, pane, rect, size);
        self.paint_neighbour_dimensions(ui, pane, rect, size);
        self.paint_wall_dimensions(ui, pane, rect, size);
        self.paint_opening_dimensions(ui, pane, rect, size);
        self.paint_size_lines(ui, pane, rect, size);
        self.paint_side_dimensions(ui, pane, rect, size);
        self.paint_wall_edit(ui, pane, rect, size);
        self.paint_sill_head(ui, pane, rect, size);
        self.paint_opening_slide(ui, pane, rect, size);
        self.paint_wall_arrows(ui, pane, rect, size);
        self.paint_wall_handles(ui, pane, rect, size);
        self.paint_outline_handles(ui, pane, rect, size);
        self.paint_picked_edges(ui, pane, rect, size);
        self.paint_picked_faces(ui, pane, rect, size);
        self.paint_picked_parts(ui, pane, rect, size);
        self.paint_door_head(ui, pane, rect, size);
        self.paint_rotate_grip(ui, pane, rect, size);
        self.paint_wall_rotate(ui, pane, rect, size);
        self.paint_curtain_height(ui, pane, rect, size);
        self.paint_curtain_ends(ui, pane, rect, size);
        self.paint_section_depth(ui, pane, rect, size);
        self.paint_gumball(ui, pane, rect, size);
        self.paint_guides(ui, pane, rect, size);
        self.paint_dots(ui, pane, rect, size);
        if let Some((hover_pane, ..)) = frame.hovered
            && hover_pane == pane
            && let Some(hit) = frame.aimed.and_then(|(_, hit)| hit)
        {
            self.paint_snap_marker(ui, pane, rect, size, hit);
        }
        // A box is drawn where a selection is dragged, and where SelWindow and its kin ask.
        let in_box = self
            .processor
            .current_request()
            .and_then(|request| request.in_box);
        let dragging = self.panes[pane]
            .gestures
            .pressed_at
            .zip(ui.input(|input| input.pointer.latest_pos()))
            .filter(|(from, to)| {
                (in_box.is_some() || !self.takes_position()) && is_box_drag(*from, *to)
            });
        if let Some((from, to)) = dragging {
            paint_selection_box(ui, rect, from, to, in_box);
        }
    }
}

/// The viewport under the pointer, its rectangle, and where the pointer is.
pub(crate) type Hovered = Option<(usize, egui::Rect, egui::Pos2)>;
/// Where the pointer aims in the model, and the snap it holds, if any.
pub(crate) type Aimed = Option<(Point, Option<SnapHit>)>;

/// What every viewport draws alike this frame.
pub(crate) struct PaneFrame {
    /// The previewed curves, as lines.
    pub(crate) overlay: Arc<Vec<curva_viewport::Vertex>>,
    /// The ghosted faces of a preview.
    pub(crate) preview_faces: Arc<Vec<MeshVertex>>,
    /// The previewed curves, for their points.
    pub(crate) previewed: Vec<Curve>,
    /// The faces drawn, less any a preview replaces.
    pub(crate) faces: Arc<Vec<MeshVertex>>,
    /// The shared shapes drawn, less any a preview replaces.
    pub(crate) shapes: Arc<Vec<curva_viewport::PlacedShape>>,
    pub(crate) hovered: Hovered,
    pub(crate) aimed: Aimed,
}
