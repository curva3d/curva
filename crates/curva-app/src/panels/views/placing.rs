//! Putting a view on a sheet (specs `layouts-and-views-panels.md` §4 and `ui-frame.md` §7e):
//! dropped on the open sheet it goes where it is let go, on a layout's row in the first free space,
//! at its own scale or the next smaller one that fits.

use crate::*;
use curva_document::layouts::scale_text;
use curva_document::{PlaceError, Placed, SavedView};

/// A view dragged from its row in the panel, by its name, to a sheet.
#[derive(Clone)]
pub(crate) struct ViewDrag(String);

impl ViewDrag {
    pub(super) fn new(name: &str) -> Self {
        Self(name.to_owned())
    }

    pub(crate) fn name(&self) -> &str {
        &self.0
    }
}

/// The sheet point under a screen position, given where the sheet's origin and its unit steps along
/// x and y fall on screen, in pixels. `None` when the steps are parallel (the sheet seen edge on).
pub(crate) fn sheet_point(
    origin: [f64; 2],
    step_x: [f64; 2],
    step_y: [f64; 2],
    at: [f64; 2],
) -> Option<[f64; 2]> {
    let (dx, dy) = (at[0] - origin[0], at[1] - origin[1]);
    let det = step_x[0] * step_y[1] - step_y[0] * step_x[1];
    if det.abs() < 1e-12 {
        return None;
    }
    let x = (dx * step_y[1] - step_y[0] * dy) / det;
    let y = (step_x[0] * dy - dx * step_x[1]) / det;
    Some([x, y])
}

/// How much of the model between `low` and `high` a flat view shows about its middle, across and
/// up the paper, along `right` and `up` and measured from `target`.
fn shown_by(bounds: (Point, Point), target: Point, right: Point, up: Point) -> [f64; 2] {
    let (low, high) = bounds;
    let mut half = [0.0f64; 2];
    for corner in 0..8 {
        let from: Point = std::array::from_fn(|k| {
            let side = if corner >> k & 1 == 0 { low } else { high };
            side[k] - target[k]
        });
        for (reach, along) in half.iter_mut().zip([right, up]) {
            let across: f64 = (0..3).map(|k| from[k] * along[k]).sum();
            *reach = reach.max(across.abs());
        }
    }
    half.map(|reach| 2.0 * reach)
}

/// The width and height of the model `view` shows on a sheet, in millimetres, when the model lies
/// between `bounds`: all of it, evenly about the view's middle.
pub(crate) fn model_shown_by(bounds: (Point, Point), view: &SavedView) -> [f64; 2] {
    let camera = Camera::from_saved(view);
    let [right, up] = camera.across();
    shown_by(bounds, camera.target, right, up)
}

impl Curva {
    /// A view dropped on the open sheet is placed as a detail with its middle at the pointer, or in
    /// the first free space when something is there (spec §4: a view dragged from the panel onto a
    /// layout). Nothing happens unless a sheet is open and the drop is on `pane`'s area.
    pub(crate) fn drop_view_on_sheet(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        response: &egui::Response,
    ) {
        // The outline shows while a view is dragged over the sheet, where it would go.
        ui_kit::drop_outline::<ViewDrag>(ui, response, rect);
        let Some(drag) = ui_kit::dropped::<ViewDrag>(response) else {
            return;
        };
        let (Some(layout), Some(at)) = (self.open_layout(), response.hover_pos()) else {
            return;
        };
        let camera = self.panes[pane].camera;
        let (Some(origin), Some(x), Some(y)) = (
            camera.project([0.0, 0.0, 0.0], size),
            camera.project([1.0, 0.0, 0.0], size),
            camera.project([0.0, 1.0, 0.0], size),
        ) else {
            return;
        };
        let step = |to: [f64; 2]| [to[0] - origin[0], to[1] - origin[1]];
        let local = [f64::from(at.x - rect.min.x), f64::from(at.y - rect.min.y)];
        if let Some(middle) = sheet_point(origin, step(x), step(y), local) {
            self.place_view_at(layout, drag.name(), Some(middle));
        }
    }

    /// A view dropped on a layout's row, or placed there from its menu, goes in the sheet's first
    /// free space.
    pub(crate) fn place_view_on_row(&mut self, layout: u64, name: &str) {
        self.place_view_at(layout, name, None);
    }

    /// Places the view called `name` on `layout`, with its middle at `middle` when that spot is
    /// free. One undo step, taken only when it is placed; the command line says at what scale.
    fn place_view_at(&mut self, layout: u64, name: &str, middle: Option<[f64; 2]>) {
        let Some(view) = self.doc.saved_view(name).cloned() else {
            return;
        };
        let before = self.doc.state().clone();
        let bounds = self.model_bounds();
        let shows = bounds.map(|bounds| model_shown_by(bounds, &view));
        match self
            .doc
            .place_view_in_free_space(view.id, layout, middle, shows)
        {
            Ok(placed) => {
                self.look_through(placed.frame, &view);
                self.doc.record_change(before);
                let line = self.placed_line(&view, layout, placed);
                self.processor.note(line);
            }
            Err(PlaceError::NoSpace) => {
                let words = vec![view.name, self.sheet_words(layout)];
                let line = self.text.render(&Message::with("ui.views.no_space", words));
                self.notices.push(crate::notices::Notice::new(
                    line,
                    crate::notices::NoticeAction::None,
                ));
            }
            Err(_) => {}
        }
    }

    /// Has the detail in `frame` look the way the view does, and show as much of the model.
    fn look_through(&mut self, frame: u64, view: &SavedView) {
        let Some(standard) = StandardView::from_key(&view.kind) else {
            return;
        };
        let camera = Camera::from_saved(view);
        self.doc.change_detail(frame, |detail| {
            detail.look = detail.look.or_else(|| camera.detail_look(standard));
            detail.distance = 2.0 * crate::inside_detail::half_height(&camera);
        });
    }

    /// Where a view went, in words, with the scale when it has one.
    fn placed_line(&self, view: &SavedView, layout: u64, placed: Placed) -> String {
        let mut words = vec![view.name.clone(), self.sheet_words(layout)];
        words.extend(placed.scale.map(scale_text));
        let key = match placed.scale {
            None => "ui.views.placed_on",
            Some(_) if placed.smaller => "ui.views.placed_smaller",
            Some(_) => "ui.views.placed_at",
        };
        self.text.render(&Message::with(key, words))
    }

    /// A layout's number, or its name when it has none.
    fn sheet_words(&self, id: u64) -> String {
        let layouts = self.doc.layouts();
        let Some(index) = layouts.iter().position(|layout| layout.id == id) else {
            return String::new();
        };
        let layout = &layouts[index];
        let title = || crate::sheets::layout_title(&self.text, layout, index);
        layout.number().map_or_else(title, str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::{sheet_point, shown_by};

    #[test]
    fn a_screen_point_is_its_place_on_the_sheet() {
        // The sheet's origin at (10, 20) on screen, one unit two pixels along x and down 2 pixels per
        // unit along y: a point three units along and four down is at (16, 12).
        let got = sheet_point([10.0, 20.0], [2.0, 0.0], [0.0, -2.0], [16.0, 12.0]).unwrap();
        assert!((got[0] - 3.0).abs() < 1e-9 && (got[1] - 4.0).abs() < 1e-9);
        // Parallel steps have no inverse: the sheet seen edge on.
        assert!(sheet_point([0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [1.0, 1.0]).is_none());
    }

    #[test]
    fn a_plan_shows_the_model_evenly_about_its_middle() {
        let bounds = ([0.0, 0.0, 0.0], [10.0, 6.0, 3.0]);
        let plan = |target| shown_by(bounds, target, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(plan([5.0, 3.0, 0.0]), [10.0, 6.0]);
        // Off its middle, enough is shown on both sides to hold it all.
        assert_eq!(plan([4.0, 3.0, 0.0]), [12.0, 6.0]);
    }
}
