//! Level marks: in the flat views (front, back, left, right and sections), one thin line per visible
//! level across the model's width, with the level's name and elevation at its right end. The
//! geometry is plain functions, so it can be tested; the drawing and the click are thin on top of it.
//! Marks are not objects: window selection, printing and Zoom Extents do not see them, and hidden
//! levels have none. A click on a mark makes that level the current one, as the Levels panel does.

use crate::*;

/// The gap, in model units, between the marks' ends and the model: a twentieth of its width.
const MARGIN: f64 = 0.05;
/// How near, in screen pixels, a click must be to a mark to pick it.
const TOLERANCE: f32 = 6.0;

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

/// The level whose mark is nearest the click, if it is within the tolerance.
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

impl Curva {
    /// The marks of the visible levels in pane `pane`, or none when that view is not a flat one or
    /// the model has no levels.
    fn level_marks_of(&self, pane: usize) -> Vec<Mark> {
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
                elevation: level.elevation,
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

    /// Paints the level marks of pane `pane`: the current level stronger than the others.
    pub(crate) fn paint_level_marks(
        &self,
        ui: &egui::Ui,
        pane: usize,
        viewport: egui::Rect,
        size: [f64; 2],
    ) {
        let marks = self.level_marks_of(pane);
        if marks.is_empty() {
            return;
        }
        let camera = &self.panes[pane].camera;
        let painter = ui.painter_at(viewport);
        let screen = |p: Point| screen_point(camera, viewport, p, size);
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
    }

    /// A click on a level mark makes its level the current one. True when it did.
    pub(crate) fn level_mark_click(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if !response.clicked() || self.processor.is_running() {
            return false;
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        let marks = self.level_marks_of(pane);
        let viewport = response.rect;
        let camera = &self.panes[pane].camera;
        let Some(id) = nearest(&marks, |p| screen_point(camera, viewport, p, size), at) else {
            return false;
        };
        self.doc.set_current_level(id);
        true
    }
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
}
