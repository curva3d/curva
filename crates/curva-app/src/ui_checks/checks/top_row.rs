//! The checks of the row along the top (its tabs, Search, the menus and the assistant's icon) and of
//! the command bar under it.

use super::*;

/// From the middle of a button to the middle of the first row of the menu it opens, and from
/// one row to the next.
const FIRST: f32 = ui_kit::ROW + ui_kit::MENU_GAP + ui_kit::MENU_PAD as f32;
const NEXT: f32 = ui_kit::ROW + ui_kit::ROW_GAP;

/// Clicks each part of the row and types in Search: the keys must go to Search and not to the
/// command line, and go back to it afterwards.
pub(super) fn top_row() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("make the window 1000 wide", narrow),
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("top", "last tab", 0.0, 0.0), false),
        Step::Check("T1 the last tab opens the last group", last_group),
        Step::Picture("top-tab.png"),
        Step::Click(Spot::Noted("top", "search", 0.0, 0.0), false),
        Step::Wait(6),
        Step::Type("Circ"),
        Step::Wait(4),
        Step::Picture("top-search.png"),
        Step::Check("T2 what is typed goes to Search alone", command_line_empty),
        Step::Enter,
        Step::Wait(4),
        Step::Check(
            "T3 Enter in Search runs the command found",
            prompt_lists_2point,
        ),
        Step::Escape,
        Step::Wait(4),
        Step::Type("Box"),
        Step::Check(
            "T4 the command line has the keys back",
            command_line_reads_box,
        ),
        Step::Escape,
        Step::Click(Spot::Noted("top", "search", 0.0, 0.0), false),
        Step::Wait(6),
        Step::Type("Sph"),
        Step::Wait(4),
        Step::Click(Spot::Noted("top", "search", 0.0, FIRST + NEXT), false),
        Step::Wait(4),
        Step::Check(
            "T5 a click on a name in the list runs it",
            something_running,
        ),
        Step::Escape,
        Step::Wait(4),
        Step::Click(Spot::Noted("top", "file", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("top-file.png"),
        Step::Escape,
        Step::Wait(4),
        Step::Click(Spot::Noted("top", "assistant", 0.0, 0.0), false),
        Step::Check("T6 the assistant's icon closes its panel", assistant_closed),
        Step::Click(Spot::Noted("top", "assistant", 0.0, 0.0), false),
        Step::Check("T7 and opens it again", assistant_open),
        Step::Click(Spot::Noted("top", "specialization", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("top-specialization.png"),
        Step::Click(
            Spot::Noted("top", "specialization", 0.0, FIRST + 2.0 * NEXT),
            false,
        ),
        Step::Wait(SETTLE),
        Step::Check("T8 the third specialization is Urban", urban),
        Step::Picture("top-urban.png"),
        Step::Do("close a panel", close_layers),
        Step::Click(Spot::Noted("top", "workspaces", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("top-workspaces.png"),
        Step::Click(Spot::Noted("top", "workspaces", 0.0, FIRST), false),
        Step::Check("T9 Workspaces puts every panel back", panels_back),
    ]
}

/// All the tabs fit at this width, and Search is an icon that opens its box.
fn narrow(_c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let size = egui::vec2(1000.0, 800.0);
    ui.ctx()
        .send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
    Ok(format!("{size:?}"))
}

/// The bar: Circle runs from its button, which is then filled; the dots open every command; a
/// command found there runs and closes the sheet; one put on the bar with a right-click stays on
/// it, and Reset bar takes it off again.
pub(super) fn command_bar_check() -> Vec<Step> {
    let menu_item = (
        ui_kit::MENU_WIDTH / 2.0,
        ui_kit::ROW / 2.0 + f32::from(ui_kit::MENU_PAD),
    );
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("make the window 1000 wide", narrow),
        Step::Wait(SETTLE),
        Step::Click(Spot::Noted("bar", "Circle", 0.0, 0.0), false),
        Step::Check(
            "B1 a button on the bar runs its command",
            prompt_lists_2point,
        ),
        Step::Picture("bar-circle.png"),
        Step::Escape,
        Step::Wait(4),
        Step::Click(Spot::Noted("dots", "ui.tab.curves", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Check("B2 the dots open the sheet", sheet_open),
        Step::Picture("bar-sheet.png"),
        Step::RightClick(Spot::Noted("sheet", "Helix", 0.0, 0.0)),
        Step::Wait(SETTLE),
        Step::Picture("bar-menu.png"),
        Step::Click(
            Spot::Noted("sheet", "Helix", menu_item.0, menu_item.1),
            false,
        ),
        Step::Wait(4),
        Step::Check("B3 a right-click puts Helix on the bar", helix_on),
        Step::Click(Spot::Noted("sheet", "Ellipse", 0.0, 0.0), false),
        Step::Wait(4),
        Step::Check(
            "B4 a command in the sheet runs and closes it",
            ran_and_closed,
        ),
        Step::Escape,
        Step::Wait(4),
        Step::Click(Spot::Noted("dots", "ui.tab.solids", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("bar-sheet-solids.png"),
        Step::Escape,
        Step::Wait(4),
        Step::Check("B5 Escape closes the sheet", sheet_closed),
    ]
}

fn sheet_open(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let open = c.command_bar.sheet.open;
    verdict(open, format!("open {open}"))
}

fn sheet_closed(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let open = c.command_bar.sheet.open;
    verdict(!open, format!("open {open}"))
}

fn helix_on(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let curves = command_bar::BarGroup::Tab(&command_bar::TAB_GROUPS[0].tabs[0]);
    let shown = c.settings.bar.shown(curves);
    verdict(shown.contains(&"Helix"), format!("{shown:?}"))
}

fn ran_and_closed(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let (running, open) = (c.processor.running(), c.command_bar.sheet.open);
    verdict(
        running == Some("Ellipse") && !open,
        format!("running {running:?}, sheet open {open}"),
    )
}

fn last_group(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let group = c.command_bar.group();
    verdict(
        group + 1 == command_bar::TAB_GROUPS.len(),
        format!("group {group}"),
    )
}

fn command_line_empty(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    verdict(
        c.typed.is_empty() && c.bar.search.open,
        format!(
            "command line {:?}, Search open {}",
            c.typed, c.bar.search.open
        ),
    )
}

fn something_running(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let running = c.processor.is_running();
    verdict(
        running && !c.bar.search.open,
        format!("running {running}, Search open {}", c.bar.search.open),
    )
}

fn assistant_closed(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let shown = c.layout.is_in_view(layout::Piece::Agent);
    verdict(!shown, format!("in view {shown}"))
}

fn assistant_open(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let shown = c.layout.is_in_view(layout::Piece::Agent);
    verdict(shown, format!("in view {shown}"))
}

fn urban(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let chosen = top_bar::SPECIALIZATIONS[c.bar.specialization];
    verdict(chosen == "ui.specialization.urban", chosen.to_owned())
}

fn close_layers(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.layout = c.layout.without(layout::Piece::Layers);
    Ok("Layers closed".to_owned())
}

fn panels_back(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let layers = c.layout.is_in_view(layout::Piece::Layers);
    verdict(layers, format!("Layers in view {layers}"))
}
