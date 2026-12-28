//! `--check ramps`: a ramp round a corner with a rest landing, looked at in the 3D view, from the
//! top and on a plan sheet, and one of its handles dragged.

use super::*;
use crate::ramp_edit::ramp_of;
use curva_document::drawing::Mark;

pub(super) fn ramps() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("ramp"),
        Step::Command("SetBy"),
        Step::Command("Rise"),
        Step::Command("Rise"),
        Step::Command("1200"),
        Step::Command("LandingEvery"),
        Step::Command("8000"),
        Step::Command("0,0"),
        Step::Command("13000,0"),
        Step::Command("13000,9000"),
        Step::Command(""),
        Step::Do("frame the ramp", frame),
        Step::Wait(SETTLE),
        Step::Check(
            "Ra1 three flights, a rest landing and a corner",
            five_bodies,
        ),
        Step::Picture("ramp-3d.png"),
        Step::Do("choose the ramp", choose),
        Step::Click(Spot::Tab(layout::Piece::Properties), false),
        Step::Wait(SETTLE),
        Step::Picture("ramp-3d-chosen.png"),
        Step::Escape,
        Step::Do("look at it from the top", plan),
        Step::Wait(SETTLE),
        Step::Picture("ramp-top.png"),
        Step::Do("choose the ramp", choose),
        Step::Wait(SETTLE),
        Step::Picture("ramp-top-chosen.png"),
        // The right edge of the second flight, half a metre out.
        Step::Drag(
            Spot::Model(VIEW, [13600.0, 4500.0, 900.0]),
            Spot::Model(VIEW, [14100.0, 4500.0, 900.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check("Ra2 the edge dragged moves and the other stays", right_edge),
        Step::Picture("ramp-top-wider.png"),
        Step::Command("undo"),
        Step::Check("Ra3 one undo puts the width back", |c, _, _| {
            let (left, right) = edges(c)?;
            let found = format!("edges at {left:.0} and {right:.0}");
            let back = (left - 12400.0).abs() < 1.0 && (right - 13600.0).abs() < 1.0;
            verdict(back, found)
        }),
        Step::Check("Ra4 its plan prints with its arrow and slope", sheet),
    ]
}

fn ramp(c: &Curva) -> Result<u64, String> {
    let object = c.doc.state().objects.last();
    object.map(|o| o.id).ok_or("no ramp".to_owned())
}

/// Where the left and the right edge of the second flight are, which goes along y.
fn edges(c: &Curva) -> Result<(f64, f64), String> {
    let (ramp, path) = ramp_of(&c.doc, ramp(c)?).ok_or("not a ramp")?;
    let half = ramp.width / 2.0;
    Ok((path[1][0] - half, path[1][0] + half))
}

fn right_edge(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let (left, right) = edges(c)?;
    let found = format!("edges at {left:.0} and {right:.0}, were 12400 and 13600");
    verdict(
        (left - 12400.0).abs() < 1.0 && (right - 14100.0).abs() < 60.0,
        found,
    )
}

fn five_bodies(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let count = architecture::built_volumes(c).len();
    verdict(count == 5, format!("{count} bodies"))
}

fn frame(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-600.0, -600.0, 0.0], [13600.0, 9000.0, 1200.0]);
    Ok("view framed on the ramp".to_owned())
}

fn choose(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let id = ramp(c)?;
    c.doc.select(&[id]);
    Ok(format!("object {id}"))
}

/// The ramp on a plan sheet at 1:100, as it prints, saved as a picture: seven lines (the
/// outline, four across, the arrow and its head) and a filled slope on each of the three flights.
fn sheet(c: &mut Curva, _: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let middle = [6500.0, 4200.0, 0.0];
    let ramp = Some(add_sheets_at(c, run, "Paper", middle, &[("Plan", 0.01)])?);
    let drawing = plan_drawing(c, run, 0)?;
    let marks = &drawing.page.marks;
    let line = |mark: &&Mark| matches!(mark, Mark::Line { source, .. } if *source == ramp);
    let lines = marks.iter().filter(line).count();
    let fill = |mark: &&Mark| matches!(mark, Mark::Fill { source, .. } if *source == ramp);
    let fills = marks.iter().filter(fill).count();
    let bytes = curva_viewport::print::page_png(&drawing.page, 200.0)?;
    std::fs::write(run.folder.join("ramp-sheet.png"), &bytes).map_err(debug_text)?;
    verdict(
        lines == 7 && fills >= 3,
        format!("{lines} lines and {fills} fills, ramp-sheet.png"),
    )
}

/// The view from the top.
fn plan(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let plane = c.panes[VIEW].plane;
    c.panes[VIEW].view = curva_viewport::StandardView::Top;
    c.panes[VIEW].camera.plan(&plane);
    frame(c, ui, run)
}
