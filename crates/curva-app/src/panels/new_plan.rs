//! New plan (spec `live-plans.md`; decided 27 December 2026): a plan view for each ticked level, cut at
//! the level's height plus 1200 mm (a level has no cut height of its own yet), named after the level, put
//! in the Plans folder and shown in the active viewport. With no levels in the model, one plan at height 0.

use crate::viewports::Pane;
use crate::*;
use curva_document::Document;
use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
use curva_kernel::{Curve, Point};

/// How far above a level its plan is cut, in millimetres.
const CUT_ABOVE_MM: f64 = 1200.0;

/// The margin round the model's objects in the cut's rectangle, in model units.
const MARGIN: f64 = 1000.0;

impl Curva {
    /// Asks which levels get a plan: each level listed with the current one first and ticked. With no levels,
    /// the one plan is made at once.
    pub(crate) fn ask_new_plan(&mut self) {
        if self.doc.state().levels.is_empty() {
            self.new_plans(vec![("Plan".to_owned(), 0.0)]);
            return;
        }
        let levels = &self.doc.state().levels;
        let current = levels.current().map(|level| level.id);
        let mut rows: Vec<(String, f64, bool)> = Vec::new();
        if let Some(level) = levels.current() {
            rows.push((level.name.clone(), level.elevation, true));
        }
        for level in levels.highest_first() {
            if Some(level.id) != current {
                rows.push((level.name.clone(), level.elevation, false));
            }
        }
        self.frames.views_ui.asked_plan = Some(rows);
    }

    /// The question of which levels get a plan: a list of ticks, then Make or Cancel.
    pub(crate) fn plan_question(&mut self, ui: &mut egui::Ui) {
        let Some(mut rows) = self.frames.views_ui.asked_plan.take() else {
            return;
        };
        let title = self.text.render(&Message::new("ui.views.plan_title"));
        let make = self.text.render(&Message::new("ui.views.plan_make"));
        let cancel = self.text.render(&Message::new("ui.views.cancel"));
        let choices = [ui_kit::main_choice(make), ui_kit::other_choice(cancel)];
        let ctx = ui.ctx().clone();
        let answer = ui_kit::dialog(&ctx, "view plan", &title, &choices, |ui| {
            for (name, _, ticked) in rows.iter_mut() {
                ui.checkbox(ticked, name.as_str());
            }
        });
        match answer {
            Some(0) => {
                let plans = rows
                    .iter()
                    .filter(|(_, _, ticked)| *ticked)
                    .map(|(name, elevation, _)| (name.clone(), *elevation))
                    .collect();
                self.new_plans(plans);
            }
            Some(_) => {}
            None => self.frames.views_ui.asked_plan = Some(rows),
        }
    }

    /// Makes a plan for each (name, level height), cut at its height plus 1200 mm, as one undo step, and
    /// shows the first in the active viewport.
    fn new_plans(&mut self, plans: Vec<(String, f64)>) {
        if plans.is_empty() {
            return;
        }
        let before = self.doc.state().clone();
        // The plans' cut rectangles and views are model things: a sheet open would take them.
        if self.doc.space().is_some() {
            self.doc.set_space(None);
        }
        let offset = CUT_ABOVE_MM / self.doc.state().unit.millimetres();
        let mut first = None;
        for (base, elevation) in plans {
            let name = unique_view_name(&self.doc, &base);
            let pane = Pane::new(StandardView::Top);
            let mut view = pane.camera.saved(name.clone(), StandardView::Top);
            view.kind = "Plan".to_owned();
            view.folder = Some("Plans".to_owned());
            view.style = Some(pane.style_name());
            self.doc.save_view(view);
            let Some(id) = self.doc.saved_view(&name).map(|saved| saved.id) else {
                continue;
            };
            if add_plan_cut(&mut self.doc, id, elevation + offset).is_none() {
                continue;
            }
            first.get_or_insert(name);
        }
        self.doc.record_change(before);
        if let Some(name) = first {
            self.restore_view(&name);
        }
    }
}

/// Adds a plan cut for `view` at `height`: a rectangle round the model at that height, and the clipping plane
/// through it that keeps what lies below and cuts away what lies above. Returns the rectangle, or None if the
/// corners do not make one.
pub(crate) fn add_plan_cut(doc: &mut Document, view: u64, height: f64) -> Option<u64> {
    let corners: Vec<Point> = cut_rectangle(doc, height).into_iter().rev().collect();
    let rectangle = Curve::polyline(corners, true).ok()?;
    let frame = doc.add(rectangle);
    doc.add_clipping_plane(ClippingPlane {
        frame,
        flipped: false,
        views: vec![ClipView::View(view)],
        section: SectionFill::default(),
        hatch: None,
    });
    Some(frame)
}

/// `base`, or `base 2`, `base 3` and so on, the first name no saved view has.
fn unique_view_name(doc: &Document, base: &str) -> String {
    (1..)
        .map(|number| {
            if number == 1 {
                base.to_owned()
            } else {
                format!("{base} {number}")
            }
        })
        .find(|name| doc.saved_view(name).is_none())
        .unwrap_or_else(|| base.to_owned())
}

/// The corners of a rectangle at `height`, round the model's objects with a margin; a fixed square when the
/// model has none.
fn cut_rectangle(doc: &Document, height: f64) -> Vec<Point> {
    let mut bounds: Option<(Point, Point)> = None;
    for (low, high) in doc
        .state()
        .objects
        .iter()
        .filter(|object| object.space.is_none())
        .filter_map(|object| object.shape.bounds())
    {
        bounds = Some(match bounds {
            None => (low, high),
            Some((a, b)) => (
                [a[0].min(low[0]), a[1].min(low[1]), a[2].min(low[2])],
                [b[0].max(high[0]), b[1].max(high[1]), b[2].max(high[2])],
            ),
        });
    }
    let (low, high) = bounds.unwrap_or(([-5000.0, -5000.0, 0.0], [5000.0, 5000.0, 0.0]));
    let (x0, x1) = (low[0] - MARGIN, high[0] + MARGIN);
    let (y0, y1) = (low[1] - MARGIN, high[1] + MARGIN);
    vec![
        [x0, y0, height],
        [x1, y0, height],
        [x1, y1, height],
        [x0, y1, height],
    ]
}

#[cfg(test)]
mod tests {
    use super::add_plan_cut;
    use curva_document::Document;
    use curva_document::clipping::ClipView;
    use curva_kernel::Body;

    /// A plan cut at 1200 keeps a block below it and cuts away a block above it.
    #[test]
    fn a_plan_cut_keeps_what_is_below_its_height_and_cuts_away_what_is_above() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [100.0, 100.0, 100.0]).unwrap());
        doc.add_body(Body::cuboid([0.0, 0.0, 2000.0], [100.0, 100.0, 2100.0]).unwrap());
        assert!(add_plan_cut(&mut doc, 7, 1200.0).is_some());
        let cuts = doc.planes_cutting(ClipView::View(7));
        assert_eq!(cuts.len(), 1);
        let cut = cuts[0];
        assert!(
            !cut.cuts([50.0, 50.0, 50.0]),
            "a point below the cut is kept"
        );
        assert!(
            cut.cuts([50.0, 50.0, 2050.0]),
            "a point above the cut is cut away"
        );
    }
}
