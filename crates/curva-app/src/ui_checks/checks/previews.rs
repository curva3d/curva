//! The preview checks: what a command draws as the pointer moves, and what stays drawn as the view turns.

use super::*;

// ---- Check 4: previews, and orbit while one is shown ----

/// Box: base corners clicked, the pointer raised for the height; the preview must be drawn, then hold
/// while the view is orbited (a right-button drag, which the viewport treats as orbit).
pub(super) fn previews() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Box"),
        Step::Wait(4),
        Step::Click(Spot::Pane(VIEW, 0.40, 0.55), false),
        Step::Click(Spot::Pane(VIEW, 0.60, 0.70), false),
        Step::Hover(Spot::Pane(VIEW, 0.60, 0.25)),
        Step::Wait(4),
        Step::Check("4a the height preview is drawn", preview_drawn),
        Step::Do(
            "note the preview and where the origin is on screen",
            note_preview,
        ),
        Step::Picture("previews-height.png"),
        Step::Drag(
            Spot::Pane(VIEW, 0.50, 0.50),
            Spot::Pane(VIEW, 0.66, 0.50),
            egui::PointerButton::Secondary,
        ),
        Step::Wait(4),
        Step::Check("4b orbit (right drag): the view turned", view_turned),
        Step::Check("4c orbit: the preview held", preview_held),
        Step::Picture("previews-orbited.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

pub(super) fn preview_drawn(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let curves = c.processor.preview(&c.doc, c.last_aim, &c.typed).len();
    let bodies = c.processor.preview_bodies(&c.doc, c.last_aim, &c.typed);
    // The box's height: the z extent of the body's bounds, from its base (z 0) to its top.
    let height = bodies
        .iter()
        .find_map(|body| body.bounds().ok())
        .map_or(0.0, |(low, high)| high[2] - low[2]);
    // In a model full of lines the pointer can snap to the end of one at the base's own level
    // (object snaps stay on: they are part of what a preview costs, #1002). The height is then
    // flat, and the preview is its curves with no body.
    let flat =
        c.last_aim.is_some_and(|aim| aim[2].abs() < 1e-6) && !c.doc.state().objects.is_empty();
    let drawn = if flat {
        curves > 0
    } else {
        bodies.len() == 1 && height > 1.0
    };
    verdict(
        drawn,
        format!(
            "{curves} curves and {} bodies; the body is {height:.1} high{}; aimed at {:?}",
            bodies.len(),
            if flat {
                " (the pointer snapped to a point at the base's level)"
            } else {
                ""
            },
            c.last_aim
        ),
    )
}

pub(super) fn note_preview(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let curves = c.processor.preview(&c.doc, c.last_aim, &c.typed).len();
    let bodies = c
        .processor
        .preview_bodies(&c.doc, c.last_aim, &c.typed)
        .len();
    run.count = curves;
    // The point the pointer aimed at: it is on screen (the pointer is over it) and it is off the
    // orbit's pivot, so an orbit moves it.
    let aim = c.last_aim.ok_or("nothing is aimed at")?;
    let point = screen_of(c, VIEW, aim).ok_or("the aimed point is not on screen")?;
    run.numbers = aim.iter().copied().chain(point).collect();
    Ok(format!(
        "{curves} curves and {bodies} bodies; aimed at {aim:?}, on screen at {point:?}"
    ))
}

pub(super) fn view_turned(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let &[x, y, z, sx, sy] = run.numbers.as_slice() else {
        return Err("the aimed point was not noted before the orbit".to_owned());
    };
    let now =
        screen_of(c, VIEW, [x, y, z]).ok_or("the aimed point is off screen after the orbit")?;
    let moved = ((now[0] - sx).powi(2) + (now[1] - sy).powi(2)).sqrt();
    verdict(
        moved > 1.0,
        format!("the aimed point moved {moved:.1} points on screen"),
    )
}

pub(super) fn preview_held(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let curves = c.processor.preview(&c.doc, c.last_aim, &c.typed).len();
    verdict(
        curves > 0 && curves == run.count,
        format!(
            "{curves} curves in the preview, {} before the orbit",
            run.count
        ),
    )
}
