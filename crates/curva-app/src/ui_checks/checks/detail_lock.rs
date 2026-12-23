//! Pan and zoom inside a detail: a locked detail keeps its view, an unlocked one moves.

use super::*;

pub(super) fn detail_lock() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a rectangle and save Plan A", add_and_save),
        Step::Do("make a sheet with Plan A as a detail", make_sheet),
        Step::Do("open the sheet", open_sheet),
        Step::Wait(SETTLE * 2),
        Step::Command("Detail"),
        Step::Wait(SETTLE),
        Step::Click(Spot::Option("Lock"), false),
        Step::Wait(SETTLE),
        Step::Click(Spot::Screen(0.2115, 0.386), false),
        Step::Wait(SETTLE),
        Step::Enter,
        Step::Wait(SETTLE),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Do("record the detail's scale and lock", record),
        Step::Check("P0 the Lock option locks the detail", locked),
        Step::Click(Spot::Screen(0.6, 0.5), false),
        Step::Wait(SETTLE),
        Step::Click(Spot::Screen(0.255, 0.452), false),
        Step::Wait(2),
        Step::Click(Spot::Screen(0.255, 0.452), false),
        Step::Wait(SETTLE * 2),
        Step::Check("P1 the detail is entered", inside),
        Step::Do("record the view", record_view),
        Step::Drag(
            Spot::Model(VIEW, [0.0, 0.0, 0.0]),
            Spot::Model(VIEW, [300.0, 0.0, 0.0]),
            egui::PointerButton::Middle,
        ),
        Step::Wait(SETTLE * 2),
        Step::Check(
            "P2 a pan inside a locked detail leaves its view as it was",
            view_same,
        ),
        Step::Picture("lock-pan.png"),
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

fn record(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = run.ids.first().copied().unwrap_or(0);
    let d = c
        .doc
        .details_on(sheet)
        .first()
        .map(|(d, _)| (d.frame, d.locked, d.scale));
    run.ids.push(d.map_or(0, |d| d.0));
    Ok(format!("{d:?}"))
}

fn locked(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = run.ids.first().copied().unwrap_or(0);
    let l = c.doc.details_on(sheet).first().map(|(d, _)| d.locked);
    verdict(l == Some(true), format!("locked {l:?}"))
}

fn record_view(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let t = c.panes[crate::inside_detail::DETAIL_PANE].camera.target;
    run.ids.extend(t.map(f64::to_bits));
    Ok(format!("target {t:?}"))
}

fn inside(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let on = c.inside_detail().is_some();
    verdict(on, format!("inside a detail: {on}"))
}

fn view_same(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let n = run.ids.len();
    let before: Vec<f64> = run.ids[n - 3..]
        .iter()
        .map(|b| f64::from_bits(*b))
        .collect();
    let now = c.panes[crate::inside_detail::DETAIL_PANE].camera.target;
    let same = (0..3).all(|k| (before[k] - now[k]).abs() < 1e-6);
    verdict(same, format!("target before {before:?} now {now:?}"))
}
