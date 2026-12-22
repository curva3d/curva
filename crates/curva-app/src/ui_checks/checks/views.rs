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
        Step::Do("drop Plan A onto a new sheet", drop_plan_a_on_sheet),
        Step::Wait(SETTLE),
        Step::Check(
            "V3 a drop places Plan A as a detail and leaves Plan B active",
            drop_placed_and_kept_view,
        ),
        Step::Do("click Plan A's row", show_first_view),
        Step::Wait(SETTLE),
        Step::Check(
            "V4 a click still shows Plan A, and its detail stays on the sheet",
            click_after_drop_shows,
        ),
    ]
}

/// The sheet made for the drop check, the newest layout.
fn newest_sheet(c: &Curva) -> Option<u64> {
    c.doc.layouts().last().map(|sheet| sheet.id)
}

fn drop_plan_a_on_sheet(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let sheet = c.doc.add_layout_sized(
        "A-101".to_owned(),
        [297.0, 210.0],
        curva_document::layouts::PaperUnit::Millimetres,
    );
    c.place_view_on_row(sheet, "Plan A");
    Ok(format!("dropped Plan A on sheet {sheet}"))
}

fn drop_placed_and_kept_view(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let sheet = newest_sheet(c);
    let plan_a = c.doc.saved_view("Plan A").map(|saved| saved.id);
    let plan_b = c.doc.saved_view("Plan B").map(|saved| saved.id);
    let details = sheet.map_or(0, |id| c.doc.details_on(id).len());
    let shows_a = sheet
        .and_then(|id| c.doc.details_on(id).first().map(|(d, _)| d.frame))
        .and_then(|frame| c.doc.detail_view(frame).map(|saved| saved.name.clone()));
    let active = c.doc.active_view();
    verdict(
        details == 1 && shows_a.as_deref() == Some("Plan A") && active == plan_b,
        format!("details {details}; first shows {shows_a:?}; active {active:?}; Plan B {plan_b:?}"),
    )
}

fn show_first_view(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.show_view_row("Plan A");
    Ok("showed Plan A".to_owned())
}

fn click_after_drop_shows(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let named = c.panes[c.active].named.clone();
    let sheet = newest_sheet(c);
    let details = sheet.map_or(0, |id| c.doc.details_on(id).len());
    verdict(
        named.as_deref() == Some("Plan A") && details == 1,
        format!("pane shows {named:?}; details on the sheet {details}"),
    )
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
