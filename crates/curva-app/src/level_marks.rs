//! Level marks: in the flat views (front, back, left, right and sections), one thin line per visible
//! level across the model's width, with the level's name and elevation at its right end. The
//! geometry is plain functions, so it can be tested; the drawing and the pointer are thin on top.
//! Marks are not objects: window selection, printing and Zoom Extents do not see them, and hidden
//! levels have none. A click makes a level the current one, as the Levels panel does; a double-click
//! opens a typed field for its elevation; a drag moves it, snapped unless Alt is held, and Escape
//! puts it back. Every change goes through `set_level_elevation`, as the panel's field does.

use crate::dimension_edit::{Typing, typing_field};
use crate::grip_drag::{self, Drag, GripSpot};
use crate::*;

/// The gap, in model units, between the marks' ends and the model: a twentieth of its width.
const MARGIN: f64 = 0.05;
/// How near, in screen pixels, a pointer must be to a mark to pick it.
const TOLERANCE: f32 = 6.0;
/// The step a dragged level snaps to, in millimetres, unless Alt is held.
const STEP_MM: f64 = 100.0;

/// A visible level, as the marks need it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LevelSpec {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) elevation: f64,
    pub(crate) current: bool,
}

/// One mark: the line it draws, its label and whether its level is the current one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    pub(crate) id: u64,
    pub(crate) current: bool,
    pub(crate) from: Point,
    pub(crate) to: Point,
    pub(crate) text: String,
}

/// A level being typed in, kept between frames in the egui context.
#[derive(Clone, Debug, PartialEq)]
struct LevelEdit {
    pane: usize,
    id: u64,
    height: f64,
    typing: Option<String>,
}

/// The drag of a level mark in progress, as the shared grip runner keeps it: the level's id is the
/// drag's object, and its value is in millimetres.
type LevelDrag = Option<Drag<()>>;

fn slot_key() -> egui::Id {
    egui::Id::new("curva-level-mark-drag")
}

fn slot_of(ctx: &egui::Context) -> LevelDrag {
    ctx.data(|data| data.get_temp::<LevelDrag>(slot_key()))
        .flatten()
}

fn set_slot(ctx: &egui::Context, slot: LevelDrag) {
    ctx.data_mut(|data| data.insert_temp(slot_key(), slot));
}

fn edit_key() -> egui::Id {
    egui::Id::new("curva-level-mark-edit")
}

fn edit_of(ctx: &egui::Context) -> Option<LevelEdit> {
    ctx.data(|data| data.get_temp::<LevelEdit>(edit_key()))
}

fn set_edit(ctx: &egui::Context, edit: Option<LevelEdit>) {
    ctx.data_mut(|data| match edit {
        Some(edit) => data.insert_temp(edit_key(), edit),
        None => data.remove::<LevelEdit>(edit_key()),
    });
}

/// Whether a view shows level marks: a flat view with no perspective, looking along the ground.
pub(crate) fn shows_marks(parallel: bool, forward: Point) -> bool {
    parallel && forward[2].abs() < 1e-9
}

/// The horizontal direction across a view, at right angles to its forward direction and to up.
/// None when the view looks straight up or down.
pub(crate) fn across(forward: Point) -> Option<Point> {
    let (x, y) = (forward[1], -forward[0]);
    let length = x.hypot(y);
    (length > 1e-9).then(|| [x / length, y / length, 0.0])
}

/// The marks of `levels`, each across the model's span along `across`, from `low` to `high`, with a
/// margin at each end. `height` formats an elevation for the label, in the document's unit.
pub(crate) fn marks(
    levels: &[LevelSpec],
    across: Point,
    span: (f64, f64),
    height: &dyn Fn(f64) -> String,
) -> Vec<Mark> {
    let (low, high) = (span.0.min(span.1), span.0.max(span.1));
    let margin = MARGIN * (high - low).max(1.0);
    let (low, high) = (low - margin, high + margin);
    levels
        .iter()
        .map(|level| {
            let at = |s: f64| [across[0] * s, across[1] * s, level.elevation];
            Mark {
                id: level.id,
                current: level.current,
                from: at(low),
                to: at(high),
                text: format!("{}  {}", level.name, height(level.elevation)),
            }
        })
        .collect()
}

/// The distance from a point to a segment on screen.
fn distance_to(point: egui::Pos2, a: egui::Pos2, b: egui::Pos2) -> f32 {
    let ab = b - a;
    let length_sq = ab.length_sq();
    let t = if length_sq > 0.0 {
        ((point - a).dot(ab) / length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + ab * t - point).length()
}

/// The point of the segment `a` to `b` nearest `point`.
fn closest_point(a: egui::Pos2, b: egui::Pos2, point: egui::Pos2) -> egui::Pos2 {
    let ab = b - a;
    let length_sq = ab.length_sq();
    let t = if length_sq > 0.0 {
        ((point - a).dot(ab) / length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    a + ab * t
}

/// The level whose mark is nearest the pointer, if it is within the tolerance.
pub(crate) fn nearest(
    marks: &[Mark],
    screen: impl Fn(Point) -> Option<egui::Pos2>,
    at: egui::Pos2,
) -> Option<u64> {
    marks
        .iter()
        .filter_map(|mark| {
            let (a, b) = (screen(mark.from)?, screen(mark.to)?);
            Some((mark.id, distance_to(at, a, b)))
        })
        .filter(|(_, distance)| *distance <= TOLERANCE)
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(id, _)| id)
}

/// The model height under a screen height, given the screen heights of the model's ground (`y0`)
/// and of one model unit up (`y1`), in a flat view where height is linear on screen.
pub(crate) fn height_at(pointer_y: f32, y0: f32, y1: f32) -> Option<f64> {
    let span = y1 - y0;
    (span.abs() > 1e-6).then(|| f64::from((pointer_y - y0) / span))
}

/// A height snapped to `step`, unless `on` is false.
pub(crate) fn snapped(height: f64, step: f64, on: bool) -> f64 {
    if on && step > 0.0 {
        (height / step).round() * step
    } else {
        height
    }
}

/// The elevation typed in: any finite number, negative for a level below the ground.
pub(crate) fn typed_height(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

/// Where a model point lands on screen, in the viewport.
fn screen_point(
    camera: &curva_viewport::Camera,
    viewport: egui::Rect,
    p: Point,
    size: [f64; 2],
) -> Option<egui::Pos2> {
    camera
        .project(p, size)
        .map(|at| egui::pos2(viewport.min.x + at[0] as f32, viewport.min.y + at[1] as f32))
}

impl Curva {
    /// The marks of the visible levels in pane `pane`, or none when that view is not a flat one or
    /// the model has no levels. `preview` is a level being dragged, drawn at its dragged height.
    fn level_marks_of(&self, pane: usize, preview: Option<(u64, f64)>) -> Vec<Mark> {
        let camera = &self.panes[pane].camera;
        if !shows_marks(camera.is_parallel(), camera.forward()) {
            return Vec::new();
        }
        let Some(across) = across(camera.forward()) else {
            return Vec::new();
        };
        let levels = &self.doc.state().levels;
        let current = levels.current().map(|level| level.id);
        let specs: Vec<LevelSpec> = levels
            .highest_first()
            .into_iter()
            .filter(|level| !levels.is_hidden(level.id))
            .map(|level| LevelSpec {
                id: level.id,
                name: level.name.clone(),
                elevation: match preview {
                    Some((id, height)) if id == level.id => height,
                    _ => level.elevation,
                },
                current: current == Some(level.id),
            })
            .collect();
        if specs.is_empty() {
            return Vec::new();
        }
        let span = self.outlines.bounds().map_or((0.0, 0.0), |(low, high)| {
            let dot = |p: Point| p[0] * across[0] + p[1] * across[1];
            (dot(low), dot(high))
        });
        marks(&specs, across, span, &|height| self.doc.length_text(height))
    }

    /// Paints the level marks of pane `pane`, the current level stronger, and the field of a level
    /// being typed in, at the end of its mark.
    pub(crate) fn paint_level_marks(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        viewport: egui::Rect,
        size: [f64; 2],
    ) {
        let ctx = ui.ctx().clone();
        let edit = edit_of(&ctx).filter(|edit| edit.pane == pane);
        let unit = self.doc.state().unit.millimetres();
        let preview = slot_of(&ctx)
            .filter(|drag| drag.pane == pane)
            .map(|drag| (drag.object, drag.now / unit));
        let marks = self.level_marks_of(pane, preview);
        if marks.is_empty() {
            return;
        }
        let camera = &self.panes[pane].camera;
        let screen = |p: Point| screen_point(camera, viewport, p, size);
        let painter = ui.painter_at(viewport);
        for mark in &marks {
            let (Some(a), Some(b)) = (screen(mark.from), screen(mark.to)) else {
                continue;
            };
            let colour = if mark.current {
                theme::ACCENT
            } else {
                theme::ACCENT.gamma_multiply(0.5)
            };
            let width = if mark.current { 2.0 } else { 1.0 };
            painter.line_segment([a, b], egui::Stroke::new(width, colour));
            painter.text(
                b + egui::vec2(6.0, -6.0),
                egui::Align2::LEFT_BOTTOM,
                &mark.text,
                egui::FontId::proportional(12.0),
                colour,
            );
        }
        let anchor = edit
            .as_ref()
            .filter(|edit| edit.typing.is_some())
            .and_then(|edit| marks.iter().find(|mark| mark.id == edit.id))
            .and_then(|mark| screen(mark.to));
        let (Some(mut edit), Some(anchor)) = (edit, anchor) else {
            return;
        };
        let Some(mut text) = edit.typing.take() else {
            return;
        };
        let field =
            egui::Rect::from_min_size(anchor + egui::vec2(6.0, -22.0), egui::vec2(96.0, 20.0));
        let key = egui::Id::new(("curva-level-mark-field", edit.id));
        match typing_field(ui, key, &mut text, field) {
            Typing::Pending => {
                edit.typing = Some(text);
                set_edit(&ctx, Some(edit));
            }
            Typing::Cancel => set_edit(&ctx, None),
            Typing::Apply => {
                set_edit(&ctx, None);
                if let Some(height) = typed_height(&text) {
                    self.doc.set_level_elevation(edit.id, height);
                }
            }
        }
    }

    /// The pointer on a level mark: a click makes its level current, a double-click opens its
    /// typed elevation, and a drag moves it. True when the mark took the pointer, so the view does
    /// not move with it.
    pub(crate) fn level_mark_click(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        let ctx = ui.ctx().clone();
        if self.processor.is_running() {
            return false;
        }
        if edit_of(&ctx).is_some_and(|edit| edit.typing.is_some()) {
            return true;
        }
        if slot_of(&ctx).is_some_and(|drag| drag.pane == pane) || response.drag_started() {
            return self.drag_level(ui, pane, response, size);
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        let marks = self.level_marks_of(pane, None);
        let viewport = response.rect;
        let camera = &self.panes[pane].camera;
        let Some(id) = nearest(&marks, |p| screen_point(camera, viewport, p, size), at) else {
            return false;
        };
        let height = self
            .doc
            .state()
            .levels
            .get(id)
            .map_or(0.0, |level| level.elevation);
        if response.double_clicked() {
            let edit = LevelEdit {
                pane,
                id,
                height,
                typing: Some(format!("{height}")),
            };
            set_edit(&ctx, Some(edit));
            return true;
        }
        if response.clicked() {
            self.doc.set_current_level(id);
            return true;
        }
        false
    }

    /// The grip of a level's mark, where the pointer meets it: its screen square, the screen point of
    /// the ground and the screen point of 1000 mm up, which the snap reads the pointer's height from.
    fn level_grip(
        &self,
        pane: usize,
        viewport: egui::Rect,
        size: [f64; 2],
        mark: &Mark,
        pointer: egui::Pos2,
        unit: f64,
    ) -> Option<(GripSpot<()>, egui::Pos2, egui::Pos2)> {
        let camera = &self.panes[pane].camera;
        let (Some(a), Some(b), Some(origin), Some(up)) = (
            screen_point(camera, viewport, mark.from, size),
            screen_point(camera, viewport, mark.to, size),
            screen_point(camera, viewport, [0.0; 3], size),
            screen_point(camera, viewport, [0.0, 0.0, 1000.0 / unit], size),
        ) else {
            return None;
        };
        let spot = GripSpot {
            name: "level-mark",
            pane,
            object: mark.id,
            key: (),
            drawn: closest_point(a, b, pointer),
            per_metre: up - origin,
            colour: theme::ACCENT,
            signed: true,
            handle: false,
            label: true,
        };
        Some((spot, origin, up))
    }

    /// Follows a drag of a level mark through the shared grip runner: the height is the pointer's,
    /// in millimetres, snapped to 100 mm unless Alt is held. Digits typed while it is held set the
    /// height, Enter commits and Escape puts it back. The elevation is set once, when the drag ends,
    /// so the drag is one undo step.
    fn drag_level(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        let ctx = ui.ctx().clone();
        let viewport = response.rect;
        let Some(pointer) = response.interact_pointer_pos() else {
            return true;
        };
        let mut slot = slot_of(&ctx);
        let id = match slot.as_ref() {
            Some(drag) => drag.object,
            None => {
                let marks = self.level_marks_of(pane, None);
                let camera = &self.panes[pane].camera;
                let Some(id) =
                    nearest(&marks, |p| screen_point(camera, viewport, p, size), pointer)
                else {
                    return false;
                };
                id
            }
        };
        let unit = self.doc.state().unit.millimetres();
        let Some(mark) = self
            .level_marks_of(pane, None)
            .into_iter()
            .find(|mark| mark.id == id)
        else {
            return true;
        };
        let Some((spot, origin, up)) = self.level_grip(pane, viewport, size, &mark, pointer, unit)
        else {
            return true;
        };
        let value = self
            .doc
            .state()
            .levels
            .get(id)
            .map_or(0.0, |level| level.elevation * unit);
        let clamp = |mm: f64| mm;
        let snap = |cursor: egui::Pos2| {
            let fraction = height_at(cursor.y, origin.y, up.y).unwrap_or(0.0);
            Some(snapped(fraction * 1000.0, STEP_MM, true))
        };
        let clamp: &dyn Fn(f64) -> f64 = &clamp;
        let snap: &dyn Fn(egui::Pos2) -> Option<f64> = &snap;
        let painter = ui.painter_at(viewport);
        let committed =
            grip_drag::run_grip(ui, &painter, &mut slot, &spot, value, clamp, Some(snap));
        set_slot(&ctx, slot);
        if let Some(mm) = committed {
            let height = mm / unit;
            let changed = self
                .doc
                .state()
                .levels
                .get(id)
                .is_some_and(|level| level.elevation != height);
            if changed {
                self.doc.set_level_elevation(id, height);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(id: u64, elevation: f64, current: bool) -> LevelSpec {
        LevelSpec {
            id,
            name: format!("L{id}"),
            elevation,
            current,
        }
    }

    fn text(height: f64) -> String {
        format!("{height:.2}")
    }

    #[test]
    fn no_levels_means_no_marks() {
        assert!(marks(&[], [1.0, 0.0, 0.0], (0.0, 10_000.0), &text).is_empty());
    }

    #[test]
    fn a_mark_spans_the_model_width_with_a_margin_at_its_level() {
        // A front view across the X axis over a model from 0 to 10000 mm: the margin is 5%.
        let marks = marks(
            &[level(1, 3000.0, false)],
            [1.0, 0.0, 0.0],
            (0.0, 10_000.0),
            &text,
        );
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].from, [-500.0, 0.0, 3000.0]);
        assert_eq!(marks[0].to, [10_500.0, 0.0, 3000.0]);
    }

    #[test]
    fn the_current_level_is_flagged_and_the_others_are_not() {
        let marks = marks(
            &[level(1, 0.0, true), level(2, 3000.0, false)],
            [1.0, 0.0, 0.0],
            (0.0, 1.0),
            &text,
        );
        assert!(marks[0].current);
        assert!(!marks[1].current);
    }

    #[test]
    fn a_metre_model_puts_the_mark_at_the_stored_metres() {
        // In a metre model an elevation of 3 is 3 m; the margin is 5% of a 10 m model.
        let marks = marks(&[level(1, 3.0, false)], [0.0, 1.0, 0.0], (0.0, 10.0), &text);
        assert_eq!(marks[0].from, [0.0, -0.5, 3.0]);
        assert_eq!(marks[0].to, [0.0, 10.5, 3.0]);
        assert_eq!(marks[0].text, "L1  3.00");
    }

    #[test]
    fn only_flat_views_show_marks() {
        assert!(shows_marks(true, [0.0, 1.0, 0.0]));
        assert!(!shows_marks(false, [0.0, 1.0, 0.0]));
        assert!(!shows_marks(true, [0.0, 1.0, -0.3]));
    }

    #[test]
    fn the_across_direction_is_horizontal_and_at_right_angles_to_the_view() {
        assert_eq!(across([0.0, 1.0, 0.0]), Some([1.0, 0.0, 0.0]));
        assert_eq!(across([1.0, 0.0, 0.0]), Some([0.0, -1.0, 0.0]));
        assert_eq!(across([0.0, 0.0, -1.0]), None);
    }

    #[test]
    fn the_nearest_mark_is_picked_within_the_tolerance() {
        // Screen y is the height flipped: a mark at 0 is at y = 0, one at 50 is at y = -50.
        let screen = |p: Point| Some(egui::pos2(p[0] as f32, -(p[2] as f32)));
        let marks = marks(
            &[level(1, 0.0, false), level(2, 50.0, false)],
            [1.0, 0.0, 0.0],
            (0.0, 100.0),
            &text,
        );
        assert_eq!(nearest(&marks, screen, egui::pos2(50.0, -3.0)), Some(1));
        assert_eq!(nearest(&marks, screen, egui::pos2(50.0, -48.0)), Some(2));
        assert_eq!(nearest(&marks, screen, egui::pos2(50.0, -100.0)), None);
    }

    #[test]
    fn a_pointer_half_way_up_the_screen_is_half_a_unit_high() {
        assert_eq!(height_at(50.0, 0.0, 100.0), Some(0.5));
        assert_eq!(height_at(50.0, 0.0, 0.0), None);
    }

    #[test]
    fn a_dragged_height_snaps_unless_it_is_off() {
        assert!((snapped(0.46, 0.1, true) - 0.5).abs() < 1e-9);
        assert!((snapped(0.46, 0.1, false) - 0.46).abs() < 1e-9);
    }

    #[test]
    fn a_typed_height_is_any_finite_number() {
        assert_eq!(typed_height(" 3.5 "), Some(3.5));
        assert_eq!(typed_height("-3"), Some(-3.0));
        assert_eq!(typed_height("abc"), None);
        assert_eq!(typed_height("inf"), None);
    }
}
