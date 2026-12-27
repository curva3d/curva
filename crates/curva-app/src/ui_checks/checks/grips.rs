//! `--check grip-pictures`: a slab and a wall drawn, each selected, for the pull request's pictures
//! of their grips.

use super::*;

pub(super) fn grip_pictures() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("slab"),
        Step::Command("0,0"),
        Step::Command("6000,0"),
        Step::Command("6000,4000"),
        Step::Command("0,4000"),
        Step::Command(""),
        Step::Command("wall"),
        Step::Command("0,-3000"),
        Step::Command("6000,-3000"),
        Step::Command(""),
        Step::Do("frame the slab and the wall", frame_both),
        Step::Wait(SETTLE),
        Step::Do("select the slab", select_slab),
        Step::Wait(SETTLE),
        Step::Picture("grips-slab.png"),
        Step::Do("select the wall", select_wall),
        Step::Wait(SETTLE),
        Step::Picture("grips-wall.png"),
    ]
}

fn frame_both(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-1000.0, -4000.0, -500.0], [7000.0, 5000.0, 500.0]);
    Ok("view framed on the slab and the wall".to_owned())
}

/// Selects the slab, the first object drawn, alone.
fn select_slab(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    select_back(c, 1)
}

/// Selects the wall, the last object drawn, alone.
fn select_wall(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    select_back(c, 0)
}

fn select_back(c: &mut Curva, back: usize) -> Result<String, String> {
    let id = c
        .doc
        .state()
        .objects
        .iter()
        .rev()
        .nth(back)
        .map(|o| o.id)
        .ok_or("object not found")?;
    c.doc.select(&[id]);
    Ok(format!("object {id} selected"))
}
