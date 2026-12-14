//! The wall and box checks: probes under the pointer, ghosts left after a typed wall, and keyboard steps.

use super::*;

/// The wall and the door typed as points, probed at each stage: after the wall, after the door, after
/// the pointer moves, and after Escape.
pub(super) fn wall_probe() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("probe: wall made, 6 frames on", probe),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Wait(60),
        Step::Do("probe: wall alone, 66 frames on", probe),
        Step::Picture("wall-alone-66.png"),
        Step::Command("door"),
        Step::Command("2000,300"),
        Step::Wait(6),
        Step::Do("probe: door placed, 6 frames on", probe),
        Step::Wait(60),
        Step::Do("probe: door placed, 66 frames on", probe),
        Step::Picture("door-typed-66.png"),
        Step::Hover(Spot::Pane(VIEW, 0.30, 0.85)),
        Step::Wait(5),
        Step::Do("probe: pointer moved, 5 frames on", probe),
        Step::Picture("door-typed-pointer-moved.png"),
        Step::Escape,
        Step::Wait(3),
        Step::Do("probe: after Escape", probe),
        Step::Picture("door-typed-escape.png"),
    ]
}

/// The wall and the door drawn by clicks on the perspective view, probed the same way.
pub(super) fn wall_click_probe() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Click(Spot::Model(VIEW, [0.0, 0.0, 0.0]), false),
        Step::Click(Spot::Model(VIEW, [5000.0, 0.0, 0.0]), false),
        Step::Enter,
        Step::Wait(6),
        Step::Do("probe: clicked wall ended, 6 frames on", probe),
        Step::Wait(60),
        Step::Do("probe: clicked wall, 66 frames on", probe),
        Step::Picture("click-wall-66.png"),
        Step::Command("door"),
        Step::Hover(Spot::Model(VIEW, [2000.0, -115.0, 1000.0])),
        Step::Wait(3),
        Step::Click(Spot::Model(VIEW, [2000.0, -115.0, 1000.0]), false),
        Step::Wait(6),
        Step::Do("probe: door clicked, 6 frames on", probe),
        Step::Wait(60),
        Step::Do("probe: door clicked, 66 frames on", probe),
        Step::Picture("click-door-66.png"),
        Step::Hover(Spot::Pane(VIEW, 0.30, 0.85)),
        Step::Wait(5),
        Step::Do("probe: pointer moved, 5 frames on", probe),
        Step::Picture("click-door-pointer-moved.png"),
        Step::Escape,
        Step::Wait(3),
        Step::Do("probe: after Escape", probe),
        Step::Picture("click-door-escape.png"),
    ]
}

/// The wall typed after the view is framed, so the camera does not change once the wall exists.
pub(super) fn wall_frame_first() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("frame the wall before it is made", frame_wall),
        Step::Wait(SETTLE),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("probe: wall made after framing", probe),
        Step::Wait(60),
        Step::Do("probe: 66 frames on", probe),
        Step::Picture("frame-first.png"),
    ]
}

/// A plain box the size of the wall, with no architecture: added, then the view framed on it.
pub(super) fn box_frame_after() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a plain 5000 x 230 x 2700 box", add_plain_box),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Wait(60),
        Step::Do("probe: box framed after it was added", probe),
        Step::Picture("box-frame-after.png"),
    ]
}

pub(super) fn add_plain_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let body = Body::cuboid([0.0, 0.0, 0.0], [5000.0, 230.0, 2700.0]).map_err(debug_text)?;
    let id = c.doc.add_body(body);
    Ok(format!("box {id} added"))
}

/// The wall and the door typed on the keyboard into the command line, with Enter after each line: the
/// path a person types on, rather than the processor's direct submit the other probes use.
pub(super) fn wall_keyboard() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("probe: before the wall", probe),
        Step::Type("wall"),
        Step::Enter,
        Step::Type("0,0"),
        Step::Enter,
        Step::Type("5000,0"),
        Step::Wait(3),
        Step::Do("probe: wall running, before its end", probe),
        Step::Enter,
        Step::Enter,
        Step::Wait(6),
        Step::Do("probe: typed wall ended", probe),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Wait(60),
        Step::Do("probe: typed wall, 66 frames on", probe),
        Step::Check("ghosts: nothing drawn after the wall ends", ghosts_gone),
        Step::Picture("keyboard-wall.png"),
        Step::Type("door"),
        Step::Enter,
        Step::Type("2000,300"),
        Step::Enter,
        Step::Wait(6),
        Step::Do("probe: typed door placed", probe),
        Step::Wait(60),
        Step::Do("probe: typed door, 66 frames on", probe),
        Step::Picture("keyboard-door.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

/// PASS when the one solid placed has left nothing drawn as a preview. The ghosted corners are
/// kept from the origin they were measured from; a command that moved the origin used to leave the
/// last preview's corners drawn from the new origin (the orange slab).
pub(super) fn ghosts_gone(
    c: &mut Curva,
    ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let line = probe_line(c, ui);
    if c.processor.is_running() {
        return Err(format!("a command is still running ({line})"));
    }
    let objects = c.doc.state().objects.len();
    if objects != 1 {
        return Err(format!(
            "expected the one solid, found {objects} objects ({line})"
        ));
    }
    let left = c.ghosted.1.len();
    if left == 0 {
        Ok(format!("no ghosted corners left drawn ({line})"))
    } else {
        Err(format!("{left} ghosted corners still drawn ({line})"))
    }
}

/// Frames the view on the box typed by `box_keyboard`, far from the origin, so the picture shows it.
pub(super) fn frame_far_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let margin = 500.0;
    c.frame_all(
        [20000.0 - margin, 20000.0 - margin, -margin],
        [22000.0 + margin, 22000.0 + margin, 2000.0 + margin],
    );
    Ok("view framed on the box".to_owned())
}

/// A Box typed from the keyboard far from the origin, probed and checked like the wall, to see
/// whether other solids leave the same ghost.
pub(super) fn box_keyboard() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Type("box"),
        Step::Enter,
        Step::Type("20000,20000,0"),
        Step::Enter,
        Step::Type("22000,22000,0"),
        Step::Enter,
        Step::Type("2000"),
        Step::Enter,
        Step::Wait(6),
        Step::Do("probe: typed box placed", probe),
        Step::Wait(60),
        Step::Do("probe: typed box, 66 frames on", probe),
        Step::Check("ghosts: nothing drawn after the box ends", ghosts_gone),
        Step::Do("frame the box", frame_far_box),
        Step::Wait(SETTLE),
        Step::Picture("keyboard-box.png"),
    ]
}
