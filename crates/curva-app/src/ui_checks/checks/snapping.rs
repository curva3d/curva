//! The snapping checks: the snap points of curves and boxes, in the wireframe, shaded and ghosted views.

use super::*;

// ---- Check 1: snapping, in each display mode ----

/// A line, a polyline and an arc, and a 2000 mm box, in Wireframe, Shaded and Ghosted. In each mode the
/// nine targets on the curves are aimed at with the curves framed, then the box's eight corners with
/// the box framed. Each aim must give the matching kind at the matching point.
pub(super) fn snapping() -> Vec<Step> {
    let mut steps = vec![
        Step::Start,
        Step::Settle,
        Step::Do(
            "add a line, a polyline, an arc and a 2000 mm box",
            add_snap_geometry,
        ),
        Step::Wait(SETTLE),
    ];
    steps.extend(mode_steps(
        wireframe,
        "view set to Wireframe",
        "1a Wireframe: 9 curve snaps",
        "1a Wireframe: 8 box-corner snaps",
        check_box_snaps,
        "snap-wireframe.png",
    ));
    steps.extend(mode_steps(
        shaded,
        "view set to Shaded",
        "1b Shaded: 9 curve snaps",
        "1b Shaded: visible corners snap, hidden ones do not (decision 0016)",
        check_box_snaps_shaded,
        "snap-shaded.png",
    ));
    steps.extend(mode_steps(
        ghosted,
        "view set to Ghosted",
        "1c Ghosted: 9 curve snaps",
        "1c Ghosted: 8 box-corner snaps",
        check_box_snaps,
        "snap-ghosted.png",
    ));
    steps
}

pub(super) fn mode_steps(
    set: Act,
    label: &'static str,
    curves: &'static str,
    corners: &'static str,
    check: Act,
    picture: &'static str,
) -> Vec<Step> {
    vec![
        Step::Do(label, set),
        Step::Command("Line"),
        Step::Wait(4),
        Step::Do("frame the three curves", frame_curves),
        Step::Wait(SETTLE),
        Step::Check(curves, check_curve_snaps),
        Step::Do("frame the box", frame_box),
        Step::Wait(SETTLE),
        Step::Check(corners, check),
        // The box's top corner, so the snap marker is drawn for the picture.
        Step::Hover(Spot::Model(VIEW, [BOX_LOW, BOX_LOW, BOX_SIZE])),
        Step::Wait(4),
        Step::Picture(picture),
        Step::Escape,
        Step::Wait(3),
    ]
}

pub(super) fn add_snap_geometry(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let line = Curve::line([0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]).map_err(debug_text)?;
    let polyline = Curve::polyline(
        vec![
            [0.0, 2000.0, 0.0],
            [3000.0, 2000.0, 0.0],
            [3000.0, 4000.0, 0.0],
        ],
        false,
    )
    .map_err(debug_text)?;
    let arc = Curve::arc(
        [0.0, 6000.0, 0.0],
        [2000.0, 6000.0, 0.0],
        [0.0, 8000.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    )
    .map_err(debug_text)?;
    run.ids = vec![c.doc.add(line), c.doc.add(polyline), c.doc.add(arc)];
    let cube = Body::cuboid([BOX_LOW, BOX_LOW, 0.0], [BOX_SIZE, BOX_SIZE, BOX_SIZE])
        .map_err(debug_text)?;
    let boxed = c.doc.add_body(cube);
    Ok(format!(
        "line, polyline, arc and box added: curve ids {:?}, box id {boxed}",
        run.ids
    ))
}

pub(super) fn frame_curves(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    c.frame_all([-500.0, -500.0, 0.0], [5500.0, 8500.0, 0.0]);
    Ok("view framed on the three curves".to_owned())
}

/// Frames the view on the box alone, so its corners are far enough apart on screen to aim at.
pub(super) fn frame_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let margin = 200.0;
    let low = [BOX_LOW - margin, BOX_LOW - margin, -margin];
    let high = [
        BOX_LOW + BOX_SIZE + margin,
        BOX_LOW + BOX_SIZE + margin,
        BOX_SIZE + margin,
    ];
    c.frame_all(low, high);
    Ok("view framed on the box".to_owned())
}

pub(super) fn set_mode(
    c: &mut Curva,
    run: &mut UiChecks,
    mode: DisplayMode,
) -> Result<String, String> {
    c.panes[VIEW].set_display(mode);
    run.mode = Some(mode);
    Ok(format!("view {VIEW} set to {mode:?}"))
}

pub(super) fn wireframe(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    set_mode(c, run, DisplayMode::Wireframe)
}

pub(super) fn shaded(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    set_mode(c, run, DisplayMode::Shaded)
}

pub(super) fn ghosted(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    set_mode(c, run, DisplayMode::Ghosted)
}

pub(super) const BOX_LOW: f64 = -4000.0;
pub(super) const BOX_SIZE: f64 = 2000.0;

/// The nine snap targets of the three curves: an end, a middle or a centre of each.
pub(super) fn curve_targets() -> Vec<(Point, SnapKind)> {
    vec![
        ([0.0, 0.0, 0.0], SnapKind::End),
        ([5000.0, 0.0, 0.0], SnapKind::End),
        ([2500.0, 0.0, 0.0], SnapKind::Mid),
        ([0.0, 2000.0, 0.0], SnapKind::End),
        ([3000.0, 4000.0, 0.0], SnapKind::End),
        ([1500.0, 2000.0, 0.0], SnapKind::Mid),
        ([2000.0, 6000.0, 0.0], SnapKind::End),
        ([0.0, 8000.0, 0.0], SnapKind::End),
        ([0.0, 6000.0, 0.0], SnapKind::Center),
    ]
}

/// The eight corners of the box: each is an end of the edges that meet there.
pub(super) fn box_targets() -> Vec<(Point, SnapKind)> {
    let (low, high) = (BOX_LOW, BOX_LOW + BOX_SIZE);
    let mut corners = Vec::new();
    for x in [low, high] {
        for y in [low, high] {
            for z in [0.0, BOX_SIZE] {
                corners.push(([x, y, z], SnapKind::End));
            }
        }
    }
    corners
}

pub(super) fn check_curve_snaps(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    check_targets(c, ui, run, curve_targets())
}

pub(super) fn check_box_snaps(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    check_targets(c, ui, run, box_targets())
}

/// Decision 0016 (the owner's): a snap reaches only what is visible, so in Shaded a corner behind a
/// face does not snap, while Wireframe and Ghosted show every corner (docs/specs/fixes-0.3.0.md:8,
/// "Only Shaded hides snap points behind faces"; mouse.rs). A corner is hidden from the camera when
/// the line from its eye to the corner meets the box before reaching it, so a face is hit first. The
/// visible corners must snap as ends; the hidden ones must not, so aiming at one gives no snap.
pub(super) fn check_box_snaps_shaded(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let shown = c.panes[VIEW].display;
    if run.mode != Some(shown) {
        return Err(format!("the view shows {shown:?}, not {:?}", run.mode));
    }
    let eye = c.panes[VIEW].camera.look().eye;
    let low = [BOX_LOW, BOX_LOW, 0.0];
    let high = [BOX_LOW + BOX_SIZE, BOX_LOW + BOX_SIZE, BOX_SIZE];
    let mut seen = Vec::new();
    let mut hidden = Vec::new();
    for (corner, _) in box_targets() {
        match ray_meets_box_first(eye, corner, low, high) {
            Some(entry) => hidden.push((corner, entry)),
            None => seen.push(corner),
        }
    }
    if hidden.is_empty() {
        return Err("no corner is hidden from this view, so the test proves nothing".to_owned());
    }
    let (rect, _) = c
        .pane_areas
        .get(VIEW)
        .copied()
        .flatten()
        .ok_or("the view is not drawn")?;
    let size = viewports::pane_size(rect);
    let mut wrong = Vec::new();
    let mut good = 0;
    for point in &seen {
        let Some(screen) = c.panes[VIEW].camera.project(*point, size) else {
            wrong.push(format!("{point:?} is off screen"));
            continue;
        };
        match c.aim(ui, VIEW, screen, size) {
            Some((_, Some(hit))) if hit.kind == SnapKind::End && near(hit.point, *point) => {
                good += 1;
            }
            Some((at, Some(hit))) => wrong.push(format!("{point:?}: {:?} at {at:?}", hit.kind)),
            Some((at, None)) => wrong.push(format!("{point:?}: no snap, aimed at {at:?}")),
            None => wrong.push(format!("{point:?}: nothing aimed")),
        }
    }
    hidden_corners_snap(c, ui, &hidden, size, &mut wrong);
    let entries: Vec<String> = hidden
        .iter()
        .map(|(corner, entry)| format!("{corner:?} at {entry:.3}"))
        .collect();
    let detail = if wrong.is_empty() {
        String::new()
    } else {
        format!("; {}", wrong.join("; "))
    };
    verdict(
        wrong.is_empty(),
        format!(
            "{good} of {} visible corners snap as ends; hidden behind a face and not snapped to: {}{detail}",
            seen.len(),
            entries.join(", ")
        ),
    )
}

/// Reports, in `wrong`, each hidden corner that snaps as an end from the view: one behind a face must not.
fn hidden_corners_snap(
    c: &mut Curva,
    ui: &egui::Ui,
    hidden: &[(Point, f64)],
    size: [f64; 2],
    wrong: &mut Vec<String>,
) {
    let mut snapped = Vec::new();
    for (point, _) in hidden {
        let Some(screen) = c.panes[VIEW].camera.project(*point, size) else {
            wrong.push(format!("hidden {point:?} is off screen"));
            continue;
        };
        if let Some((_, Some(hit))) = c.aim(ui, VIEW, screen, size)
            && hit.kind == SnapKind::End
            && near(hit.point, *point)
        {
            snapped.push(format!("{point:?}"));
        }
    }
    if !snapped.is_empty() {
        wrong.push(format!(
            "hidden corner(s) snapped as ends: {}",
            snapped.join(", ")
        ));
    }
}

/// The fraction of the way from `eye` to `corner` at which the line of sight first enters the box
/// (`low` to `high`), if it does so before reaching the corner; `None` if it does not. A corner the
/// box hides from `eye` is entered first, so a face is hit before it.
pub(super) fn ray_meets_box_first(
    eye: Point,
    corner: Point,
    low: Point,
    high: Point,
) -> Option<f64> {
    // Stop a hair short of the corner: a corner the eye sees is reached before anything else.
    let (mut enter, mut leave) = (0.0_f64, 1.0_f64 - 1e-6);
    for axis in 0..3 {
        let step = corner[axis] - eye[axis];
        if step.abs() < 1e-12 {
            if eye[axis] < low[axis] || eye[axis] > high[axis] {
                return None;
            }
            continue;
        }
        let (a, b) = (
            (low[axis] - eye[axis]) / step,
            (high[axis] - eye[axis]) / step,
        );
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
        if enter > leave {
            return None;
        }
    }
    Some(enter)
}

/// Aims at each target in the view, as the pointer over it would, and checks the snap it gives.
pub(super) fn check_targets(
    c: &mut Curva,
    ui: &egui::Ui,
    run: &mut UiChecks,
    targets: Vec<(Point, SnapKind)>,
) -> Result<String, String> {
    let shown = c.panes[VIEW].display;
    if run.mode != Some(shown) {
        return Err(format!("the view shows {shown:?}, not {:?}", run.mode));
    }
    let (rect, _) = c
        .pane_areas
        .get(VIEW)
        .copied()
        .flatten()
        .ok_or("the view is not drawn")?;
    let size = viewports::pane_size(rect);
    let total = targets.len();
    let mut wrong = Vec::new();
    for (point, kind) in targets {
        let Some(screen) = c.panes[VIEW].camera.project(point, size) else {
            wrong.push(format!("{point:?} is off screen"));
            continue;
        };
        match c.aim(ui, VIEW, screen, size) {
            Some((at, Some(hit)))
                if hit.kind == kind && near(at, point) && near(hit.point, point) => {}
            Some((at, Some(hit))) => {
                wrong.push(format!("{point:?}: {:?} at {at:?}", hit.kind));
            }
            Some((at, None)) => wrong.push(format!("{point:?}: no snap, aimed at {at:?}")),
            None => wrong.push(format!("{point:?}: nothing aimed")),
        }
    }
    let found = total - wrong.len();
    let detail = if wrong.is_empty() {
        String::new()
    } else {
        format!("; {}", wrong.join("; "))
    };
    verdict(
        wrong.is_empty(),
        format!("{found} of {total} snaps as expected in {shown:?}{detail}"),
    )
}
