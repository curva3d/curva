//! A plan drawn from its page fifty kilometres from the model's origin: it lies where the model does,
//! so a click on it chooses the wall and the pointer snaps to its end.

use super::printing::show_plan_page;
use super::*;

/// The wall's start, on both axes, in millimetres.
const FAR: f64 = 50_000_000.0;
const LENGTH: f64 = 5000.0;

pub(super) fn plan_far() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("50000000,50000000"),
        Step::Command("50005000,50000000"),
        Step::Command(""),
        Step::Wait(SETTLE),
        Step::Do("show the pane's plan from its page", show_plan_page),
        Step::Do("frame the wall", frame),
        Step::Wait(SETTLE),
        Step::Check("Pf1 the plan is drawn where the wall is", drawn_at_the_wall),
        Step::Picture("plan-far.png"),
        Step::Click(Spot::Model(VIEW, [FAR + 1200.0, FAR, 0.0]), false),
        Step::Wait(SETTLE),
        Step::Check("Pf2 a click on the drawing chooses the wall", |c, _, _| {
            let chosen = c.doc.selection().len();
            verdict(chosen == 1, format!("{chosen} chosen"))
        }),
        Step::Picture("plan-far-chosen.png"),
        Step::Escape,
        Step::Command("Line"),
        Step::Hover(Spot::Model(VIEW, [FAR + LENGTH, FAR, 0.0])),
        Step::Wait(4),
        Step::Check("Pf3 the pointer snaps to the wall's end", |c, _, _| {
            let (at, hit) = c.held_aim.ok_or("the pointer aims at nothing")?;
            let near = (at[0] - FAR - LENGTH).abs() < 0.01 && (at[1] - FAR).abs() < 200.0;
            verdict(near && hit.is_some(), format!("{at:?}, {hit:?}"))
        }),
        Step::Picture("plan-far-snap.png"),
        Step::Escape,
    ]
}

fn frame(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    c.frame_all(
        [FAR - 500.0, FAR - 1500.0, 0.0],
        [FAR + LENGTH + 500.0, FAR + 1500.0, 0.0],
    );
    Ok("view framed on the wall".to_owned())
}

/// The drawn lines, put back in the model from the point the scene is measured from, run the wall's
/// length and lie on its line.
fn drawn_at_the_wall(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let (lines, _) = c.plan_page_drawing(c.active).ok_or("no plan page")?;
    let origin = c.drawing.origin;
    let range = |k: usize| {
        let along = lines
            .iter()
            .map(|vertex| f64::from(vertex.position[k]) + origin[k] - FAR);
        (
            along.clone().fold(f64::MAX, f64::min),
            along.fold(f64::MIN, f64::max),
        )
    };
    let ((left, right), (low, high)) = (range(0), range(1));
    verdict(
        left.abs() < 0.01
            && (right - LENGTH).abs() < 0.01
            && low <= 0.01
            && high >= -0.01
            && high - low < 1000.0,
        format!("{left:.2} to {right:.2} along, {low:.2} to {high:.2} across, from {origin:?}"),
    )
}
