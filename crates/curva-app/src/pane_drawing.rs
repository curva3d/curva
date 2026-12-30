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
        let hidden_here = self.pane_hidden_objects(pane);
        Drawing {
            clips,
            slot: pane,
            // No grid on a layout's paper, as in Rhino 8, whose page shows none even with its grid
            // on (#830); a detail being worked in shows the model's, as Rhino's active one does
            // (#1003).
            grid: if self.shows_grid() && !self.shows_sheet(pane) {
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
            hidden: hidden_here,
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
        self.paint_overhead(ui, pane, rect, size);
        self.paint_points(ui, pane, rect, size, &frame.previewed);
        self.paint_grips(ui, pane, rect, size);
        self.paint_neighbour_dimensions(ui, pane, rect, size);
        self.paint_wall_dimensions(ui, pane, rect, size);
        self.paint_opening_dimensions(ui, pane, rect, size);
        self.paint_size_lines(ui, pane, rect, size);
        self.paint_side_dimensions(ui, pane, rect, size);
        self.paint_wall_edit(ui, pane, rect, size);
        self.paint_sill_head(ui, pane, rect, size);
        self.paint_section_grips(ui, pane, rect, size);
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

/// What the overhead lines were worked out for: the model, the cut, the undo mark and the object
/// count. An edit moves the undo mark or the count, so the lines are worked out again.
type OverheadKey = (u64, u64, usize, usize);

/// The overhead lines of the plan the screen draws over the model, kept until the model, the cut or
/// the switch changes, so they are not worked out each frame.
#[derive(Default)]
pub(crate) struct OverheadOverlay {
    key: Option<OverheadKey>,
    lines: Arc<Vec<Vec<Point>>>,
}

impl Curva {
    /// Paints what lies above a plan's cut (slabs, beams and roofs of the storey above) as dashed lines
    /// over the model, in a top view with the switch on. The vector page draws these itself when the
    /// `plan_pages` setting is on, so they are not drawn twice then. Painted before grips and
    /// dimensions, so those lie over them; egui draws them, so they cannot be picked or snapped.
    pub(crate) fn paint_overhead(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        if self.shows_sheet(pane)
            || self.panes[pane].view != StandardView::Top
            || self.settings.plan_pages
            || !self.pane_shows_above(pane)
        {
            return;
        }
        let style = self.pane_view_style(pane);
        if style.drawings.above == curva_document::style::Above::Hide {
            return;
        }
        let state = self.doc.state();
        let cut = curva_viewport::plan_screen::pane_plan_cut(
            state.levels.current(),
            style.drawings.cut.plan_height,
            state.unit.millimetres(),
        );
        let key: OverheadKey = (
            self.doc.identity(),
            cut.to_bits(),
            self.doc.undo_mark(),
            state.objects.len(),
        );
        let lines = {
            let mut plans = self.plan_pages.borrow_mut();
            let overlay = &mut plans.overhead;
            if overlay.key != Some(key) {
                overlay.key = Some(key);
                // Layers that are off are left out by the same rule as the printed plan.
                overlay.lines = Arc::new(curva_viewport::print::overhead_polylines(
                    state,
                    &[],
                    cut,
                    style.drawings.walls_above != curva_document::style::Above::Hide,
                ));
            }
            Arc::clone(&overlay.lines)
        };
        let camera = &self.panes[pane].camera;
        let project = |at| camera.project(at, size);
        crate::ui_kit::overhead_lines::dashed(
            ui,
            rect,
            &lines,
            &project,
            style.drawings.above_colour.to_f32(),
        );
    }
}
