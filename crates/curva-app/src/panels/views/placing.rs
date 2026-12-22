//! Putting a view on a sheet (plan `ui-frame.md` §7e): dropped on the open sheet it goes where it
//! is let go, on a layout's row in the first free space, at its own scale or the next smaller one
//! that fits. A view on another sheet already asks whether to place a duplicate or move it.

use super::Kind;
use crate::*;
use curva_document::SavedView;
use curva_document::free_space::{Placing, USUAL_SCALE};
use curva_document::layouts::scale_text;

/// A view dragged from its row in the panel, by its name.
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

/// How long a dragged view is held over a panel's tab before the panel turns to it, in seconds.
const TURNS_AFTER: f64 = 0.3;

/// Which tab a view has been held over, and since when.
#[derive(Clone, Copy)]
pub(crate) struct Carried {
    over: egui::Id,
    since: f64,
}

impl Carried {
    /// Whether a view dragged over the tab `response` has been held there long enough to turn to
    /// it.
    pub(crate) fn turns(response: &egui::Response) -> bool {
        let ctx = &response.ctx;
        let held = egui::Id::NULL.with("view held over a tab");
        let over = response.dnd_hover_payload::<ViewDrag>().is_some();
        let kept = ctx
            .data(|data| data.get_temp::<Self>(held))
            .filter(|kept| kept.over == response.id);
        if !over {
            if kept.is_some() {
                ctx.data_mut(|data| data.remove::<Self>(held));
            }
            return false;
        }
        let now = ctx.input(|input| input.time);
        let since = kept.map_or(now, |kept| kept.since);
        let here = Self {
            over: response.id,
            since,
        };
        ctx.data_mut(|data| data.insert_temp(held, here));
        ctx.request_repaint();
        now - since >= TURNS_AFTER
    }
}

/// A view dropped on a sheet while it is on another.
pub(crate) struct Twice {
    view: String,
    layout: u64,
    at: Option<[f64; 2]>,
    /// The sheets it is on.
    on: Vec<u64>,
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

impl Curva {
    /// The name beside the pointer while a view is dragged, also once its row is out of sight, as
    /// when the panel has turned to the layouts.
    pub(crate) fn carried_view(ctx: &egui::Context) {
        if let Some(view) = egui::DragAndDrop::payload::<ViewDrag>(ctx) {
            ui_kit::carried(ctx, &view.0);
        }
    }

    /// A view dropped on the open sheet goes there, its middle at the pointer (spec §4). Nothing
    /// happens unless a sheet is open and the drop is on `pane`'s area.
    pub(crate) fn drop_view_on_sheet(
        &mut self,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        response: &egui::Response,
    ) {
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
            self.place_on(&drag.0, layout, Some(middle));
        }
    }

    /// Puts a view on a sheet, in the first free space or with its middle `at` a point of the
    /// paper; or asks first, when it is on a sheet already.
    pub(crate) fn place_on(&mut self, name: &str, layout: u64, at: Option<[f64; 2]>) {
        let Some(view) = self.doc.saved_view(name) else {
            return;
        };
        let (view, name) = (view.id, view.name.clone());
        let on = self.doc.sheets_using_view(view);
        if on.is_empty() {
            self.undoable_placing(view, layout, at);
        } else {
            self.frames.views_ui.twice = Some(Twice {
                view: name,
                layout,
                at,
                on,
            });
        }
    }

    /// Places a view that is on no sheet, as one undo step, and says so.
    fn undoable_placing(&mut self, view: u64, layout: u64, at: Option<[f64; 2]>) {
        let before = self.doc.state().clone();
        if let Some(line) = self.place_view(view, layout, at) {
            self.doc.record_change(before);
            self.processor.note(line);
        }
    }

    /// Places a view that is on no sheet, and says where in words.
    fn place_view(&mut self, view: u64, layout: u64, at: Option<[f64; 2]>) -> Option<String> {
        let saved = self.doc.view_by_id(view)?.clone();
        let camera = Camera::from_saved(&saved);
        let flat = Kind::of(&saved.kind) != Kind::Deep || camera.is_parallel();
        let scale = flat.then(|| saved.scale.unwrap_or(USUAL_SCALE));
        let shows = self.model_shown_by(&saved);
        let placing = self.doc.placing_on(layout, shows, scale);
        let mut placing = placing.unwrap_or(Placing {
            corner: [0.0; 2],
            size: [80.0, 60.0],
            scale,
            smaller: false,
        });
        if let Some(at) = at {
            // Where it is let go nothing has to be free, so it keeps its scale and may hang over.
            if let (Some(scale), Some(shows)) = (scale, shows) {
                placing.size = shows.map(|side| (side * scale + 10.0).max(20.0));
                (placing.scale, placing.smaller) = (Some(scale), false);
            }
            let unit = self.doc.layout(layout)?.unit.millimetres();
            placing.corner = std::array::from_fn(|k| at[k] - placing.size[k] / unit / 2.0);
        }
        let frame = self
            .doc
            .place_view_framed(layout, view, placing.corner, placing.size)
            .ok()?;
        self.look_through(frame, &saved, placing.scale);
        Some(self.placed_line(&saved, layout, &placing))
    }

    /// Has the detail in `frame` look as the view does: the same way, and as much of the model.
    fn look_through(&mut self, frame: u64, view: &SavedView, scale: Option<f64>) {
        let camera = Camera::from_saved(view);
        let standard = StandardView::from_key(&view.kind);
        let style = view.style.clone();
        self.doc.change_detail(frame, |detail| {
            if let Some(standard) = standard {
                detail.look = detail.look.or_else(|| camera.detail_look(standard));
                detail.distance = 2.0 * crate::inside_detail::half_height(&camera);
            }
            detail.scale = scale;
            if let Some(style) = style {
                detail.display = style;
            }
        });
    }

    fn placed_line(&self, view: &SavedView, layout: u64, placing: &Placing) -> String {
        let sheet = self.sheet_number(layout);
        let mut words = vec![view.name.clone(), sheet];
        let key = match placing.scale {
            None => "ui.views.placed_on",
            Some(scale) => {
                words.push(scale_text(scale));
                if placing.smaller {
                    "ui.views.placed_smaller"
                } else {
                    "ui.views.placed_at"
                }
            }
        };
        self.text.render(&Message::with(key, words))
    }

    /// A layout's number, or its name when it has none.
    pub(crate) fn sheet_number(&self, id: u64) -> String {
        let layouts = self.doc.layouts();
        let Some(index) = layouts.iter().position(|layout| layout.id == id) else {
            return String::new();
        };
        let layout = &layouts[index];
        let title = || crate::sheets::layout_title(&self.text, layout, index);
        layout.number().map_or_else(title, str::to_owned)
    }

    /// The width and height of the model a flat view shows, in millimetres.
    fn model_shown_by(&mut self, view: &SavedView) -> Option<[f64; 2]> {
        let bounds = self.model_bounds()?;
        let camera = Camera::from_saved(view);
        let [right, up] = camera.across();
        Some(shown_by(bounds, camera.target, right, up))
    }

    /// The question about a view that is on a sheet already.
    pub(crate) fn placed_twice_dialog(&mut self, ctx: &egui::Context) {
        let Some(twice) = self.frames.views_ui.twice.take() else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let on: Vec<String> = twice.on.iter().map(|id| self.sheet_number(*id)).collect();
        let title = Message::with("ui.views.twice", vec![twice.view.clone(), on.join(", ")]);
        let title = self.text.render(&title);
        let to = vec![self.sheet_number(twice.layout)];
        let there = self.text.render(&Message::with("ui.views.twice_move", to));
        let buttons = [
            ui_kit::main_choice(say("ui.views.twice_copy")),
            ui_kit::other_choice(there),
            ui_kit::other_choice(say("ui.close.cancel")),
        ];
        let answer = ui_kit::dialog(ctx, "twice", &title, &buttons, |ui| {
            ui.label(say("ui.views.twice_why"));
        });
        match answer {
            Some(0) => self.place_duplicate(&twice),
            Some(1) => self.move_view_here(&twice),
            Some(_) => {}
            None => self.frames.views_ui.twice = Some(twice),
        }
    }

    fn place_duplicate(&mut self, twice: &Twice) {
        let Some(copy) = self.doc.duplicate_view(&twice.view) else {
            return;
        };
        let Some(view) = self.doc.saved_view(&copy) else {
            return;
        };
        let (view, folder) = (view.id, view.folder.clone());
        if folder.is_some_and(|folder| self.doc.clone_folder(&folder).is_some()) {
            self.doc.move_view(&copy, None);
        }
        self.undoable_placing(view, twice.layout, twice.at);
    }

    /// Takes the view off the sheets it is on and puts it on this one, as one undo step.
    fn move_view_here(&mut self, twice: &Twice) {
        let Some(view) = self.doc.saved_view(&twice.view).map(|view| view.id) else {
            return;
        };
        let before = self.doc.state().clone();
        self.doc.take_view_off_sheets(view);
        match self.place_view(view, twice.layout, twice.at) {
            Some(line) => {
                self.doc.record_change(before);
                self.processor.note(line);
            }
            None => self.doc.record_change(before),
        }
    }

    /// Each view of a clone folder that is on no sheet, on a new one of its own named for its
    /// level: as the first sheet there is, or A3 when there is none.
    pub(super) fn place_each(&mut self, folder: &str) {
        let Some(clones) = self.doc.clone_folder(folder).cloned() else {
            return;
        };
        let before = self.doc.state().clone();
        let paper = self.doc.layouts().first().map(|l| (l.size, l.unit));
        let (size, unit) = paper.unwrap_or((
            [420.0, 297.0],
            curva_document::layouts::PaperUnit::Millimetres,
        ));
        let mut made = 0;
        for (level, view) in &clones.views {
            let Some(level) = self.doc.state().levels.get(*level) else {
                continue;
            };
            if !self.doc.sheets_using_view(*view).is_empty() {
                continue;
            }
            let name = format!("{}, {}", clones.folder, level.name);
            let layout = self.doc.add_layout_sized(name, size, unit);
            if self.place_view(*view, layout, None).is_some() {
                made += 1;
            }
        }
        if made == 0 {
            self.say_done("ui.views.each_there", Vec::new());
            return;
        }
        self.doc.record_change(before);
        self.say_done("ui.views.each_placed", vec![made.to_string()]);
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
