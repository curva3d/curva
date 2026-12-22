//! The open views' checks: opening, going between and closing the tabs over the command line, with
//! each view keeping where it looks, and the row's place and width.

use super::*;
use crate::open_views::Wanted;
use crate::ui_checks::spot_rect;
use curva_viewport::StandardView;

/// How far off a place on screen may be.
const NEAR: f32 = 1.5;

/// A box to look at, then the tabs one by one: from the plus, with the keys, four views, a sheet,
/// closing, and more than fit.
pub(super) fn open_views() -> Vec<Step> {
    let at = |name| Spot::Noted("open views", name, 0.0, 0.0);
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Command("0,0"),
        Step::Command("4,3"),
        Step::Command("2"),
        Step::Command("ZoomExtents"),
        Step::Wait(SETTLE),
        Step::Check("V1 it starts with one view", |c, _, _| {
            tabs_are(c, "Perspective*")
        }),
        Step::Check("V2 the row is over the command line", |c, ui, _| {
            row_is_over_the_line(c, ui)
        }),
        Step::Click(at("0"), false),
        Step::Wait(SETTLE),
        Step::Picture("view-and-lens.png"),
        Step::Escape,
        Step::Click(at("add"), false),
        Step::Wait(SETTLE),
        Step::Picture("plus.png"),
        Step::Escape,
        Step::Do("turn the view and note it", |c, _, run| {
            c.panes[c.active].camera.orbit(120.0, 40.0);
            run.numbers = c.panes[c.active].camera.forward().to_vec();
            c.open_view(Wanted::View(StandardView::Back));
            Ok(format!("{:?}", run.numbers))
        }),
        Step::Wait(SETTLE),
        Step::Check("V3 another view opens beside it", |c, _, _| {
            tabs_are(c, "Perspective, Back*")
        }),
        Step::Check("V4 it shows the whole model", whole_model_in_sight),
        Step::Click(at("0"), false),
        Step::Wait(SETTLE),
        Step::Check("V5 the first is where it was left", |c, _, run| {
            let now = c.panes[c.active].camera.forward().to_vec();
            verdict(
                now == run.numbers && c.tabs_line() == "Perspective*, Back",
                format!("{now:?}, {}", c.tabs_line()),
            )
        }),
        Step::Do("open four views", |c, _, _| {
            c.open_view(Wanted::Four);
            Ok(c.tabs_line())
        }),
        Step::Wait(SETTLE),
        Step::Picture("four-views.png"),
        Step::Check("V6 four views are one tab", |c, _, _| {
            tabs_are(c, "Perspective, Back, Four views*")
        }),
        Step::Command("Layout"),
        Step::Enter,
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Picture("layout.png"),
        Step::Check("V7 a new layout has a tab", |c, _, _| {
            let sheet = c.open_layout().is_some();
            let line = c.tabs_line();
            let right = sheet && line.starts_with("Perspective, Back, Four views, ");
            verdict(right && line.ends_with('*'), line)
        }),
    ];
    steps.extend(closing(at));
    steps.extend(crowded(at));
    steps
}

/// Closing tabs, down to the last one.
fn closing(at: fn(&'static str) -> Spot) -> Vec<Step> {
    vec![
        Step::Click(at("close"), false),
        Step::Wait(SETTLE),
        Step::Check("V8 closing shows the one before", |c, _, _| {
            let model = c.open_layout().is_none() && c.shown == Shown::Four;
            verdict(
                model && c.tabs_line() == "Perspective, Back, Four views*",
                c.tabs_line(),
            )
        }),
        Step::RightClick(at("0")),
        Step::Wait(SETTLE),
        Step::Picture("tab-menu.png"),
        Step::Escape,
        Step::Do("close the others", |c, _, run| {
            let first = c.first_tab();
            c.close_other_tabs(first);
            c.close_tab(first);
            Ok(format!("{:?}", run.numbers))
        }),
        Step::Wait(SETTLE),
        Step::Check("V9 the last stays, as it was", |c, _, run| {
            let now = c.panes[c.active].camera.forward().to_vec();
            verdict(
                now == run.numbers && c.tabs_line() == "Perspective*",
                format!("{now:?}, {}", c.tabs_line()),
            )
        }),
    ]
}

/// More open views than fit: arrows, and never wider than the command line.
fn crowded(at: fn(&'static str) -> Spot) -> Vec<Step> {
    vec![
        Step::Do("open every view", |c, _, _| {
            for view in StandardView::ALL {
                c.open_view(Wanted::View(view));
            }
            Ok(c.tabs_line())
        }),
        Step::Wait(SETTLE),
        Step::Picture("crowded.png"),
        Step::Check("V10 never wider than the command line", |c, ui, _| {
            row_is_over_the_line(c, ui)
        }),
        Step::Click(at("ui.open_views.next"), false),
        Step::Wait(SETTLE),
        Step::Check("V11 the arrow goes round to the first", |c, _, _| {
            verdict(c.tabs_line().starts_with("Perspective*"), c.tabs_line())
        }),
        Step::Do("fold the command line", |c, _, _| {
            c.layout.command_folded = true;
            Ok("folded".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("V12 it moves with the command line", |c, ui, _| {
            row_is_over_the_line(c, ui)
        }),
        Step::Picture("folded.png"),
        Step::Do("start another model", |c, _, _| {
            c.doc.replace_with(curva_document::Document::default());
            Ok("replaced".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Check("V13 another model has its own", |c, _, _| {
            verdict(!c.tabs_line().contains(','), c.tabs_line())
        }),
    ]
}

fn tabs_are(c: &Curva, wanted: &str) -> Result<String, String> {
    let line = c.tabs_line();
    verdict(line == wanted, line)
}

fn row_is_over_the_line(c: &Curva, ui: &egui::Ui) -> Result<String, String> {
    let row = spot_rect(ui.ctx(), ("open views", "row")).ok_or("no row")?;
    let line = c
        .drawn_of(layout::Piece::Command)
        .ok_or("no command line")?;
    let gap = line.min.y - row.max.y;
    let within = row.min.x >= line.min.x - NEAR && row.max.x <= line.max.x + NEAR;
    let middle = (row.center().x - line.center().x).abs() < NEAR;
    let right = (gap - ui_kit::VIEW_TABS_GAP).abs() < NEAR && within && middle;
    verdict(right, format!("{row:?} over {line:?}, {gap} apart"))
}

/// Whether the whole model is inside the active viewport.
fn whole_model_in_sight(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let (rect, visible) = c.pane_areas[c.active].ok_or("no viewport")?;
    let size = crate::viewports::pane_size(rect);
    let (low, high) = c.outlines.bounds().ok_or("no model")?;
    let camera = &c.panes[c.active].camera;
    let shown: Vec<egui::Pos2> = [low, high]
        .iter()
        .filter_map(|at| camera.project(*at, size))
        .map(|[x, y]| rect.min + egui::vec2(x as f32, y as f32))
        .collect();
    let inside = shown.len() == 2 && shown.iter().all(|at| visible.contains(*at));
    verdict(inside, format!("{shown:?} in {visible:?}"))
}
