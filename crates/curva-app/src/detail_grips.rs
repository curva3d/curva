//! The eight grips of a selected detail frame on the sheet: four corners and four side middles.
//! Dragging one moves the frame's edges it touches and keeps the opposite corner or side where it
//! is. The drawing inside keeps its scale and its place on the paper, so the frame shows more or
//! less of it. Escape cancels, a drag is one undo step, and a frame is never smaller than 5 mm.
//! A locked detail shows no grips.

use crate::grip_drag::GRIP;
use crate::*;

/// One grip of the frame: which of its edges it moves, by `[x, y]`, each `0` for low, `1` for the
/// middle (no move) and `2` for high.
type Slot = [usize; 2];

/// The frame's edges at the start of a drag and how far the pointer has moved since.
#[derive(Clone, Copy)]
struct Drag {
    frame: u64,
    slot: Slot,
    /// `[low x, low y, high x, high y]` on the sheet, in millimetres, at the start.
    start: [f64; 4],
    /// Pointer movement since the start, on screen.
    offset: egui::Vec2,
    /// Screen points per sheet millimetre, `[x, y]`, from the frame as it was at the start.
    px_per_mm: [f64; 2],
}

fn drag_id(ui: &egui::Ui) -> egui::Id {
    ui.make_persistent_id("detail grip drag")
}

/// The grip slots, corners and side middles, in a fixed order.
fn slots() -> impl Iterator<Item = Slot> {
    (0..3).flat_map(|x| (0..3).filter_map(move |y| (x != 1 || y != 1).then_some([x, y])))
}

/// The rectangle `[low x, low y, high x, high y]` after dragging `slot` by `mm`, with the
/// opposite edges fixed and no side under 5 mm.
fn dragged_rect(start: [f64; 4], slot: Slot, mm: [f64; 2]) -> [f64; 4] {
    const SMALLEST: f64 = 5.0;
    let mut rect = start;
    for axis in 0..2 {
        let (low, high) = (axis, axis + 2);
        match slot[axis] {
            0 => {
                rect[low] = (start[low] + mm[axis]).min(start[high] - SMALLEST);
            }
            2 => {
                rect[high] = (start[high] + mm[axis]).max(start[low] + SMALLEST);
            }
            _ => {}
        }
    }
    rect
}

impl Curva {
    /// The frame's grips on the sheet, with their drag. Only one detail frame is selected, shown
    /// on the sheet, unlocked, and no command is running.
    pub(crate) fn paint_detail_grips(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        if !self.shows_sheet(pane) || self.inside_detail().is_some() || self.processor.is_running()
        {
            return;
        }
        let selected = self.doc.selection();
        let [frame] = selected.as_slice() else {
            return;
        };
        let frame = *frame;
        let Some(layout) = self.open_layout() else {
            return;
        };
        let Some((detail, [low, high])) = self
            .doc
            .details_on(layout)
            .into_iter()
            .find(|(d, _)| d.frame == frame)
        else {
            return;
        };
        if detail.locked {
            return;
        }
        let camera = &self.panes[pane].camera;
        let screen = |x: f64, y: f64| {
            camera
                .project([x, y, 0.0], size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let (Some(corner_low), Some(corner_high)) =
            (screen(low[0], low[1]), screen(high[0], high[1]))
        else {
            return;
        };
        let shown = egui::Rect::from_two_pos(corner_low, corner_high);
        // A frame too small on screen shows no grips, as the outline handles.
        if shown.width() < 24.0 || shown.height() < 24.0 {
            return;
        }
        let xs = [low[0], (low[0] + high[0]) / 2.0, high[0]];
        let ys = [low[1], (low[1] + high[1]) / 2.0, high[1]];
        let painter = grips::handle_painter(ui, rect);
        let mut drag: Option<Drag> = ui.ctx().data(|d| d.get_temp(drag_id(ui)));
        drag = drag.filter(|d| d.frame == frame);

        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if escape {
            ui.ctx().data_mut(|d| d.remove::<Drag>(drag_id(ui)));
            drag = None;
        }
        // Each grip's own drag; the rectangle follows the pointer, and the move is committed on release.
        let start = [low[0], low[1], high[0], high[1]];
        let px_per_mm = [
            f64::from(shown.width()) / (high[0] - low[0]),
            f64::from(shown.height()) / (high[1] - low[1]),
        ];
        let mut committed: Option<[f64; 4]> = None;
        let mut finished = false;
        for slot in slots() {
            let Some(centre) = screen(xs[slot[0]], ys[slot[1]]) else {
                continue;
            };
            let square = egui::Rect::from_center_size(centre, egui::Vec2::splat(GRIP));
            let key = ui.scope_id().with(("detail grip", frame, slot));
            let response = ui.interact(square.expand(4.0), key, egui::Sense::drag());
            let lit = response.hovered() || response.dragged();
            let colour = if lit {
                crate::theme::ACCENT
            } else {
                crate::grips::GRIP_COLOUR
            };
            crate::grips::handle_square_in(&painter, centre, GRIP, colour);
            if response.drag_started() {
                drag = Some(Drag {
                    frame,
                    slot,
                    start,
                    offset: egui::Vec2::ZERO,
                    px_per_mm,
                });
            }
            if let Some(current) = drag.as_mut()
                && current.slot == slot
                && response.dragged()
            {
                current.offset += response.drag_delta();
            }
            if response.drag_stopped()
                && let Some(current) = drag
                && current.slot == slot
            {
                let moved = current.offset != egui::Vec2::ZERO;
                finished = true;
                if moved {
                    committed = Some(dragged_rect(current.start, slot, mm_of(&current)));
                }
            }
        }
        // While a drag runs, the frame's new outline is drawn, not the model's.
        if let Some(current) = drag
            && !escape
        {
            ui.ctx().data_mut(|d| d.insert_temp(drag_id(ui), current));
            if !finished {
                let preview = dragged_rect(current.start, current.slot, mm_of(&current));
                let (Some(a), Some(b)) = (
                    screen(preview[0], preview[1]),
                    screen(preview[2], preview[3]),
                ) else {
                    return;
                };
                painter.rect_stroke(
                    egui::Rect::from_two_pos(a, b),
                    0.0,
                    egui::Stroke::new(1.5, crate::theme::ACCENT),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if finished {
            ui.ctx().data_mut(|d| d.remove::<Drag>(drag_id(ui)));
        }
        if let Some([lx, ly, hx, hy]) = committed {
            self.undoable(|doc| {
                doc.set_detail_frame(frame, [lx, ly], [hx, hy]);
            });
        }
    }

    /// Whether a point on the sheet lies on one of the selected detail frame's grips, so that a
    /// press there starts the grip and not a move of the whole frame.
    pub(crate) fn detail_grip_at(
        &self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        at: egui::Pos2,
    ) -> bool {
        if !self.shows_sheet(pane) || self.inside_detail().is_some() {
            return false;
        }
        let selected = self.doc.selection();
        let [frame] = selected.as_slice() else {
            return false;
        };
        let Some(layout) = self.open_layout() else {
            return false;
        };
        let Some((detail, [low, high])) = self
            .doc
            .details_on(layout)
            .into_iter()
            .find(|(d, _)| d.frame == *frame)
        else {
            return false;
        };
        if detail.locked {
            return false;
        }
        let camera = &self.panes[pane].camera;
        let xs = [low[0], (low[0] + high[0]) / 2.0, high[0]];
        let ys = [low[1], (low[1] + high[1]) / 2.0, high[1]];
        slots().any(|slot| {
            camera
                .project([xs[slot[0]], ys[slot[1]], 0.0], size)
                .is_some_and(|p| {
                    let centre = rect.min + egui::vec2(p[0] as f32, p[1] as f32);
                    egui::Rect::from_center_size(centre, egui::Vec2::splat(GRIP + 8.0)).contains(at)
                })
        })
    }
}

/// The pointer's movement since a drag began, in sheet millimetres (x right, y up).
fn mm_of(drag: &Drag) -> [f64; 2] {
    [
        f64::from(drag.offset.x) / drag.px_per_mm[0],
        -f64::from(drag.offset.y) / drag.px_per_mm[1],
    ]
}
