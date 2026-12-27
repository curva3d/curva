//! The bottom and top elevation grips of the one selected guide. A guide has two ends, and each end
//! shows a bottom grip and a top grip, four in all, each lifted to the elevation it sets. A drag
//! sets that elevation of the guide, in the model's unit, as one undo step; Escape sets none. The
//! plan grips at the ends are not changed.

use crate::elevation_grip::{ElevationDrag, ElevationGrip, run_elevation};
use crate::*;
use curva_document::Document;
use curva_document::guides::{BOTTOM_KEY, LABEL_KEY, TOP_KEY};
use curva_kernel::Point;

/// Which elevation of a guide a grip sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Level {
    Bottom,
    Top,
}

impl Level {
    /// The user-text key this elevation is kept under.
    fn key(self) -> &'static str {
        match self {
            Self::Bottom => BOTTOM_KEY,
            Self::Top => TOP_KEY,
        }
    }
}

/// A guide's elevation grip being dragged: which end it is at (0 or 1) and which elevation it sets.
pub(crate) type GuideElevationDrag = ElevationDrag<(usize, Level)>;

/// The plan ends of a guide, and its bottom and top elevations in model units, as the guide keeps
/// them (a missing one reads as 0). None for anything but a guide with two ends.
fn guide_spot(doc: &Document, id: u64) -> Option<([[f64; 2]; 2], f64, f64)> {
    let object = doc.state().objects.iter().find(|o| o.id == id)?;
    if !object.user_text.contains_key(LABEL_KEY) {
        return None;
    }
    let points: Vec<Point> = object.curve()?.control_points().ok()?;
    let [a, b] = points.as_slice() else {
        return None;
    };
    let elevation = |key: &str| {
        object
            .user_text
            .get(key)
            .and_then(|text| text.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    Some((
        [[a[0], a[1]], [b[0], b[1]]],
        elevation(BOTTOM_KEY),
        elevation(TOP_KEY),
    ))
}

/// Sets one elevation of a guide, in model units, as one undo step. The other keys are kept.
pub(crate) fn set_elevation(doc: &mut Document, id: u64, level: Level, units: f64) {
    let mark = doc.undo_mark();
    let before = doc.state().clone();
    doc.set_user_text(&[id], level.key(), &units.to_string());
    doc.squash_undo(mark, before);
}

impl Curva {
    /// Draws the four elevation grips of the one selected guide and runs their drags. A drag that
    /// ends with a change sets its elevation as one undo step.
    pub(crate) fn paint_guide_elevations(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            return;
        };
        let id = *id;
        let Some((ends, bottom, top)) = guide_spot(&self.doc, id) else {
            return;
        };
        let unit_mm = self.doc.state().unit.millimetres();
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let taken = crate::window_sill_head::taken_points(&self.doc, id, &screen);
        let painter = crate::ui_kit::clipped_painter(ui, rect);
        let mut committed: Option<(Level, f64)> = None;
        for (end, plan) in ends.iter().enumerate() {
            for (level, height) in [(Level::Bottom, bottom), (Level::Top, top)] {
                let grip = ElevationGrip {
                    name: "guide elevation",
                    pane,
                    object: id,
                    key: (end, level),
                    plan: *plan,
                    height,
                    unit_mm,
                    colour: theme::HANDLE,
                };
                if let Some(units) = run_elevation(
                    ui,
                    &painter,
                    &mut self.frames.guide_elevation_drag,
                    &screen,
                    &taken,
                    &grip,
                ) {
                    committed = Some((level, units));
                }
            }
        }
        // The camera's borrow ends with the last grip above, so the document may change now.
        if let Some((level, units)) = committed {
            set_elevation(&mut self.doc, id, level, units);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Shape;
    use curva_kernel::Curve;
    use std::collections::BTreeMap;

    /// A guide from the origin to 10 m along X, with elevations -1 and 3.
    fn guide(doc: &mut Document) -> u64 {
        let line = Curve::polyline(vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]], false)
            .expect("a guide line");
        let id = doc.add_shape(Shape::Curve(line));
        doc.set_user_text(&[id], LABEL_KEY, "1");
        doc.set_user_text(&[id], BOTTOM_KEY, "-1");
        doc.set_user_text(&[id], TOP_KEY, "3");
        id
    }

    fn text_of(doc: &Document, id: u64) -> BTreeMap<String, String> {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("the guide")
            .user_text
            .clone()
    }

    #[test]
    fn the_top_grip_changes_only_the_top_key() {
        let mut doc = Document::default();
        let id = guide(&mut doc);
        let before = text_of(&doc, id);
        set_elevation(&mut doc, id, Level::Top, 4.5);
        let after = text_of(&doc, id);
        assert_eq!(after[TOP_KEY], "4.5");
        let (mut rest_before, mut rest_after) = (before, after);
        rest_before.remove(TOP_KEY);
        rest_after.remove(TOP_KEY);
        assert_eq!(rest_before, rest_after, "no other key moved");
    }

    #[test]
    fn the_bottom_grip_changes_only_the_bottom_key() {
        let mut doc = Document::default();
        let id = guide(&mut doc);
        let before = text_of(&doc, id);
        set_elevation(&mut doc, id, Level::Bottom, -2.25);
        let after = text_of(&doc, id);
        assert_eq!(after[BOTTOM_KEY], "-2.25");
        let (mut rest_before, mut rest_after) = (before, after);
        rest_before.remove(BOTTOM_KEY);
        rest_after.remove(BOTTOM_KEY);
        assert_eq!(rest_before, rest_after, "no other key moved");
    }

    #[test]
    fn one_undo_gives_back_the_elevation() {
        let mut doc = Document::default();
        let id = guide(&mut doc);
        set_elevation(&mut doc, id, Level::Top, 7.0);
        assert!(doc.undo());
        assert_eq!(text_of(&doc, id)[TOP_KEY], "3");
    }

    #[test]
    fn a_guide_shows_its_elevations_and_nothing_else_does() {
        let mut doc = Document::default();
        let id = guide(&mut doc);
        let spot = guide_spot(&doc, id).expect("a guide has elevations");
        assert_eq!(spot.0, [[0.0, 0.0], [10000.0, 0.0]]);
        assert_eq!((spot.1, spot.2), (-1.0, 3.0));
        let line = doc.add_shape(Shape::Curve(
            Curve::polyline(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], false).expect("a line"),
        ));
        assert!(guide_spot(&doc, line).is_none(), "a plain line is no guide");
    }
}
