//! Double-clicks on a sheet: entering and leaving a detail.

use super::*;

pub(super) fn detail_double() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a rectangle and save Plan A", add_and_save),
        Step::Do("make a sheet with Plan A as a detail", make_sheet),
        Step::Do("open the sheet", open_sheet),
        Step::Wait(SETTLE * 2),
        Step::Click(Spot::Screen(0.255, 0.452), false),
        Step::Wait(2),
        Step::Click(Spot::Screen(0.255, 0.452), false),
        Step::Wait(SETTLE),
        Step::Picture("dbl-in.png"),
        Step::Check("B1 a double click inside a detail enters it", inside),
    ]
}

fn add_and_save(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.doc.add(rectangle()?);
    c.save_view_as("Plan A".to_owned());
    Ok("rectangle and Plan A".to_owned())
}

fn make_sheet(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = c.doc.add_layout_sized(
        "D-101".to_owned(),
        [297.0, 210.0],
        curva_document::layouts::PaperUnit::Millimetres,
    );
    c.place_view_on_row(sheet, "Plan A");
    run.ids = vec![sheet];
    Ok(format!("sheet {sheet}"))
}

fn open_sheet(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = run.ids.first().copied().unwrap_or(0);
    c.go_to_space(Some(sheet));
    Ok(format!("sheet {sheet} shown"))
}

fn inside(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let on = c.inside_detail().is_some();
    verdict(on, format!("inside a detail: {on}"))
}
