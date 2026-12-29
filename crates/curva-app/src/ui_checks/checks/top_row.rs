//! The checks of the row along the top (its tabs, Search, the menus and the assistant's icon) and of
//! the command bar under it.

use super::*;

/// From the middle of a button to the middle of the first row of the menu it opens, and from
/// one row to the next.
const FIRST: f32 =
    (ui_kit::ROW + ui_kit::MENU_ROW) / 2.0 + ui_kit::MENU_GAP + ui_kit::MENU_PAD as f32;
const NEXT: f32 = ui_kit::MENU_ROW;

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
        Step::Click(
            Spot::Noted(
                "top",
                "search",
                0.0,
                FIRST + ui_kit::SEARCH_BOX + ui_kit::SEARCH_BOX_GAP,
            ),
            false,
        ),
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
        Step::Check("T6 the assistant's icon opens its panel", assistant_open),
        Step::Click(Spot::Noted("top", "assistant", 0.0, 0.0), false),
        Step::Check("T7 and closes it again", assistant_closed),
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
        Step::Click(Spot::Noted("workspace", "reset", 0.0, 0.0), false),
        Step::Check("T9 Workspaces puts every panel back", panels_back),
    ]
}

/// Architecture, chosen at the top right, brings its own tabs and opens with Wall, Door, Window and
/// Slab on the bar; what it shares with Freeform stays the same.
pub(super) fn specialization() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Click(Spot::Noted("top", "specialization", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Click(
            Spot::Noted("top", "specialization", 0.0, FIRST + NEXT),
            false,
        ),
        Step::Wait(SETTLE),
        Step::Check("A1 Architecture opens with its own tab", architecture_tab),
        Step::Picture("architecture.png"),
        Step::Click(Spot::Noted("bar", "Wall", 0.0, 0.0), false),
        Step::Check("A2 the Wall button runs Wall", wall_running),
        Step::Escape,
        Step::Wait(4),
        Step::Click(Spot::Noted("dots", "ui.tab.walls", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Picture("architecture-all.png"),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Do("go to the Views tab", |c, ui, _| {
            c.command_bar.choose_group(4, ui.input(|input| input.time));
            Ok("Views".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("architecture-views.png"),
    ]
}

fn architecture_tab(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let name = c.tab_group().map(|group| group.name);
    verdict(
        name == Some("ui.tab_group.architecture"),
        format!("{name:?}"),
    )
}

fn wall_running(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let running = c.processor.running();
    verdict(running == Some("Wall"), format!("{running:?}"))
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
/// it. A command dragged from the sheet onto the bar, along it and off it goes where it is let go.
pub(super) fn command_bar_check() -> Vec<Step> {
    let menu_item = (
        ui_kit::MENU_WIDTH / 2.0,
        ui_kit::MENU_ROW / 2.0 + f32::from(ui_kit::MENU_PAD),
    );
    let mut steps = vec![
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
    ];
    steps.extend(command_bar_dragging());
    steps
}

/// A command dragged from the sheet onto the bar, along it and off it; and Escape while dragging.
fn command_bar_dragging() -> Vec<Step> {
    vec![
        Step::Do("start from the standard bar", standard_bar),
        Step::Click(Spot::Noted("dots", "ui.tab.curves", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Drag(
            Spot::Noted("sheet", "Helix", 0.0, 0.0),
            Spot::Noted("bar", "Rotate", -4.0, 0.0),
            egui::PointerButton::Primary,
        ),
        Step::Check("B6 Helix dragged onto Transform stands there", helix_third),
        Step::Picture("bar-dragged-on.png"),
        Step::Escape,
        Step::Wait(4),
        Step::Drag(
            Spot::Noted("bar", "Helix", 0.0, 0.0),
            Spot::Noted("bar", "Move", -4.0, 0.0),
            egui::PointerButton::Primary,
        ),
        Step::Check("B7 dragged along the bar it moves", helix_first),
        Step::Drag(
            Spot::Noted("bar", "Helix", 0.0, 0.0),
            Spot::Screen(0.4, 0.5),
            egui::PointerButton::Primary,
        ),
        Step::Check("B8 dragged off the bar it is gone", bar_is_standard),
        Step::Do("carry Rotate over Scale", carry_rotate),
        Step::Wait(SETTLE),
        Step::Picture("bar-carrying.png"),
        Step::Do("carry it off the bar", carry_away),
        Step::Wait(SETTLE),
        Step::Picture("bar-carrying-off.png"),
        Step::Escape,
        Step::Do("let go", let_go),
        Step::Wait(4),
        Step::Check("B9 Escape leaves the bar as it was", bar_is_standard),
    ]
}

/// Resting the pointer says what a button does, under it or beside a row; a key puts that away,
/// and Settings' switch turns all of it off.
pub(super) fn descriptions_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("make the window 1000 wide", narrow),
        Step::Wait(SETTLE),
        Step::Hover(Spot::Noted("bar", "Loft", 0.0, 0.0)),
        Step::Do("wait for it", rest),
        Step::Wait(SETTLE),
        Step::Check("H1 resting on Loft says what it does", described),
        Step::Picture("describe-bar.png"),
        Step::Hover(Spot::Noted("top", "last tab", 0.0, 0.0)),
        Step::Wait(SETTLE),
        Step::Check("H2 the next one comes almost at once", described),
        Step::Picture("describe-tab.png"),
        Step::Do("press a key", press_f1),
        Step::Wait(SETTLE),
        Step::Check("H3 a key puts it away", not_described),
        Step::Escape,
        Step::Hover(Spot::Noted("top", "workspaces", 0.0, 0.0)),
        Step::Do("wait for it", rest),
        Step::Wait(SETTLE),
        Step::Picture("describe-edge.png"),
        Step::Click(Spot::Noted("dots", "ui.tab.curves", 0.0, 0.0), false),
        Step::Wait(SETTLE),
        Step::Hover(Spot::Noted("sheet", "Helix", 0.0, 0.0)),
        Step::Do("wait for it", rest),
        Step::Wait(SETTLE),
        Step::Check("H4 the sheet says it too", described),
        Step::Picture("describe-sheet.png"),
        Step::Do("turn descriptions off", descriptions_off),
        Step::Hover(Spot::Noted("sheet", "Circle", 0.0, 0.0)),
        Step::Do("wait for it", rest),
        Step::Wait(SETTLE),
        Step::Check("H5 turned off, nothing shows", not_described),
    ]
}

/// Lets the time pass that the pointer must rest.
fn rest(_c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    std::thread::sleep(std::time::Duration::from_millis(700));
    Ok("rested".to_owned())
}

fn press_f1(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    run.key(egui::Key::F1);
    Ok("F1".to_owned())
}

/// How long ago a description that still shows can have been drawn: in the frame before this one,
/// however long that took. A machine without a graphics card needs more than 0.15 s for a frame.
fn still_shown(ui: &egui::Ui) -> f32 {
    let frame = ui.input(|input| input.unstable_dt);
    0.15_f32.max(frame * 1.5)
}

fn described(_c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let since = egui::Tooltip::seconds_since_last_tooltip(ui.ctx());
    verdict(
        since < still_shown(ui),
        format!("one showed {since:.2} s ago"),
    )
}

fn not_described(_c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let since = egui::Tooltip::seconds_since_last_tooltip(ui.ctx());
    verdict(
        since > still_shown(ui),
        format!("one showed {since:.2} s ago"),
    )
}

fn descriptions_off(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.descriptions = false;
    Ok("off".to_owned())
}

fn sheet_open(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let open = c.command_bar.sheet.open;
    verdict(open, format!("open {open}"))
}

fn sheet_closed(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let open = c.command_bar.sheet.open;
    verdict(!open, format!("open {open}"))
}

fn standard_bar(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.bar.reset();
    Ok("the bar Curva starts with".to_owned())
}

/// Presses on Rotate and holds it over Scale.
fn carry_rotate(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let find = |name| c.resolve(ui.ctx(), Spot::Noted("bar", name, 0.0, 0.0));
    let (Some(from), Some(to)) = (find("Rotate"), find("Scale")) else {
        return Err("Rotate or Scale is not on the bar".to_owned());
    };
    let to = to + egui::vec2(6.0, 0.0);
    run.drag_at(from, to, egui::PointerButton::Primary);
    // Held: the release that ends a drag is left for `let_go`.
    run.timed.pop();
    Ok(format!("{from:?} to {to:?}"))
}

fn carry_away(_c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let at = ui.ctx().content_rect().center();
    run.timed.push((0, egui::Event::PointerMoved(at)));
    Ok(format!("{at:?}"))
}

fn let_go(_c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let at = ui.ctx().content_rect().center();
    let release = super::super::pointer_button(at, egui::PointerButton::Primary, false);
    run.timed.push((0, release));
    Ok(format!("{at:?}"))
}

/// Whether Transform shows Helix at `place`.
fn helix_at(c: &Curva, place: usize) -> Result<String, String> {
    let shown = c.settings.bar.shown(command_bar::BarGroup::Transform);
    verdict(shown.get(place) == Some(&"Helix"), format!("{shown:?}"))
}

fn helix_third(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    helix_at(c, 2)
}

fn helix_first(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    helix_at(c, 0)
}

fn bar_is_standard(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let changed = c.settings.bar.changed();
    let selected = c.doc.selection().len();
    verdict(
        !changed && selected == 0,
        format!("changed {changed}, selected {selected}"),
    )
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
    let chosen = top_bar::SPECIALIZATIONS[c.settings.specialization];
    verdict(chosen == "ui.specialization.urban", chosen.to_owned())
}

fn close_layers(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.layout = c.layout.without(layout::Piece::Layers);
    Ok("Layers closed".to_owned())
}

fn panels_back(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    // In a window this narrow the right side is a strip of icons, and Layers is one of them.
    let place = (c.layout.panel_of(layout::Piece::Layers)).and_then(|side| c.layout.place(side));
    let layers = place.is_some_and(|place| !place.hidden);
    let folded = c.layout.is_folded(layout::Dock::Right);
    verdict(
        layers && folded,
        format!("Layers back {layers}, folded {folded}"),
    )
}
