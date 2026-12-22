//! Dragging a selected object by its own line moves it on a sheet, detail frames included.

use super::*;

pub(super) fn sheet_move() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a rectangle and save Plan A", add_and_save),
        Step::Do("make a sheet with Plan A as a detail", make_sheet),
        Step::Do("open the sheet", open_sheet),
        Step::Wait(SETTLE * 2),
        Step::Do("add a plain rectangle on the sheet", plain_on_sheet),
        Step::Wait(SETTLE),
        Step::Click(Spot::Screen(0.2115, 0.386), false),
        Step::Wait(SETTLE),
        Step::Drag(
            Spot::Screen(0.2111, 0.4388),
            Spot::Screen(0.255, 0.4388),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "S1 dragging a selected detail frame's edge moves it",
            frame_moved,
        ),
        Step::Command("Undo"),
        Step::Wait(SETTLE),
        Step::Check("S2 one undo puts the frame back", frame_back),
        Step::Click(Spot::Model(VIEW, [110.0, 100.0, 0.0]), false),
        Step::Wait(SETTLE),
        Step::Drag(
            Spot::Model(VIEW, [110.0, 100.0, 0.0]),
            Spot::Model(VIEW, [140.0, 100.0, 0.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "S3 dragging a selected plain rectangle's edge moves it",
            plain_moved,
        ),
        Step::Picture("sheet-move.png"),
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

fn plain_on_sheet(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let curve = curva_kernel::Curve::polyline(
        vec![
            [100.0, 100.0, 0.0],
            [150.0, 100.0, 0.0],
            [150.0, 140.0, 0.0],
            [100.0, 140.0, 0.0],
        ],
        true,
    )
    .map_err(|e| e.to_string())?;
    let id = c.doc.add(curve);
    run.ids.push(id);
    Ok(format!("plain rectangle {id}"))
}

fn frame_x(c: &Curva, sheet: u64) -> Option<f64> {
    c.doc.details_on(sheet).first().map(|(_, k)| k[0][0])
}

fn frame_moved(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = run.ids.first().copied().unwrap_or(0);
    let x = frame_x(c, sheet);
    verdict(x.is_some_and(|x| x > 20.0), format!("frame x now {x:?}"))
}

fn frame_back(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let sheet = run.ids.first().copied().unwrap_or(0);
    let x = frame_x(c, sheet);
    verdict(
        x.is_some_and(|x| x < 20.0),
        format!("frame x after undo {x:?}"),
    )
}

fn plain_moved(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let id = run.ids.get(1).copied().unwrap_or(0);
    let low = c
        .doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .and_then(|o| o.curve())
        .and_then(|k| k.sample().ok())
        .map(|p| p.iter().map(|q| q[0]).fold(f64::INFINITY, f64::min));
    verdict(
        low.is_some_and(|x| x > 110.0),
        format!("plain lowest x now {low:?}"),
    )
}
