//! Selection of awkward objects: two identical objects at one spot give one pick, and an object
//! a kilometre from the origin is picked by its edge.

use super::*;

pub(super) fn selection_overlap() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do(
            "O0 add two identical rectangles on top of each other",
            add_two_identical,
        ),
        Step::Do("frame the view on them", frame_first),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, [1000.0, 0.0, 0.0]), false),
        Step::Wait(SETTLE),
        Step::Check(
            "O1 a click where two objects overlap picks exactly one",
            picks_one,
        ),
        Step::Do("O2 clear, and add a rectangle a kilometre away", add_far),
        Step::Do("frame the view on the far rectangle", frame_far),
        Step::Wait(SETTLE * 4),
        Step::Picture("far-object.png"),
        Step::Do("O2 clear the selection", clear),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, [1_001_000.0, 0.0, 0.0]), false),
        Step::Wait(SETTLE),
        Step::Check("O2 a click on a far object's edge picks it", picks_far),
    ]
}

fn add_two_identical(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let a = c.doc.add(rectangle()?);
    let b = c.doc.add(rectangle()?);
    run.ids = vec![a, b];
    Ok(format!("rectangles {a} and {b}"))
}

fn frame_first(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    frame_rectangle(c, ui, run)
}

fn frame_far(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.frame_all([999_500.0, -500.0, 0.0], [1_002_500.0, 1500.0, 0.0]);
    Ok("framed the far rectangle".to_owned())
}

fn picks_one(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let n = c.doc.selection().len();
    verdict(n == 1, format!("{n} selected"))
}

fn add_far(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    c.doc.select(&[]);
    let far = c.doc.add(rectangle()?.translated([1_000_000.0, 0.0, 0.0]));
    run.ids = vec![far];
    Ok(format!("far rectangle {far}"))
}

fn clear(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.doc.select(&[]);
    Ok("cleared".to_owned())
}

fn picks_far(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let selected = c.doc.selection().to_vec();
    verdict(
        selected == run.ids,
        format!("selected {selected:?}, far {:?}", run.ids),
    )
}
