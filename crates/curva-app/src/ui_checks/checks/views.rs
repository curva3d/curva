//! The Views panel checks: the panel opens from its command, and a view shown from its list becomes
//! the active view. The row is shown by the same call the panel's click makes (`show_view_row`);
//! a pointer click on a row is not driven here, as the rows have no fixed place on the panel.

use super::*;

pub(super) fn views() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("save two views", save_two_views),
        Step::Command("views"),
        Step::Wait(SETTLE),
        Step::Check("V1 the Views command opens the panel", views_open),
        Step::Do("show the second view from its row", show_second_view),
        Step::Wait(SETTLE),
        Step::Check(
            "V2 showing a view from the list makes it the active view",
            second_view_active,
        ),
    ]
}

fn save_two_views(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.save_view_as("Plan A".to_owned());
    c.save_view_as("Plan B".to_owned());
    Ok("saved Plan A and Plan B".to_owned())
}

fn views_open(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let placed = c.layout.panel_of(layout::Piece::Views).is_some();
    verdict(placed, format!("Views panel placed: {placed}"))
}

fn show_second_view(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.show_view_row("Plan B");
    Ok("showed Plan B".to_owned())
}

fn second_view_active(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let named = c.panes[c.active].named.clone();
    let id = c.doc.saved_view("Plan B").map(|saved| saved.id);
    let active = c.doc.active_view();
    verdict(
        named.as_deref() == Some("Plan B") && id.is_some() && active == id,
        format!("pane shows {named:?}; active view {active:?}; Plan B is {id:?}"),
    )
}
