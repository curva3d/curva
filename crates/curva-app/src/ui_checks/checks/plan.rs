//! The plan checks: a model of two walls, a door and an arc, with one pane showing its plan from the
//! page. A click selects a wall, a locked line is not picked, boxes select left to right and right to
//! left, and snaps land on the wall's end, the arc's centre and a locked line's end, on the level's floor.
//!
//! What a check cannot see: the selection colour is drawn by the GPU, so this check saves a picture of
//! it for a person to look at, and asserts only that the wall is the object selected.

use super::*;
use curva_viewport::SnapHit;

/// The arc: centre (0, 6000), radius 2000, the quarter from (2000, 6000) to (0, 8000).
const ARC_CENTRE: Point = [0.0, 6000.0, 0.0];

/// The second wall's far end, where a snap is aimed.
const WALL_END: Point = [5000.0, 3000.0, 0.0];

/// The locked line's near end, which a snap must still reach though a click cannot pick the line.
const LOCKED_END: Point = [-3000.0, -3000.0, 0.0];

pub(super) fn plan_check() -> Vec<Step> {
    let mut steps = plan_check_picking();
    steps.extend(plan_check_snapping());
    steps
}

fn plan_check_picking() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add an arc and a locked line", plan_add_arc_and_line),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Command("wall"),
        Step::Command("5000,0"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Command("door"),
        Step::Command("2000,300"),
        Step::Wait(6),
        Step::Escape,
        Step::Wait(3),
        Step::Check(
            "the arc is selectable and the locked line is not",
            plan_check_objects,
        ),
        Step::Do("show the pane's plan from its page", plan_show_page),
        Step::Settle,
        Step::Do("frame the plan", plan_frame),
        Step::Wait(SETTLE),
        Step::Check("the plan page is drawn", plan_page_drawn),
        Step::Click(Spot::Model(VIEW, [2500.0, 0.0, 0.0]), true),
        Step::Wait(4),
        Step::Check(
            "a click on a wall selects that wall",
            plan_click_selects_wall,
        ),
        Step::Picture("plan-wall-selected.png"),
        Step::Click(Spot::Model(VIEW, [-3000.0, -2000.0, 0.0]), true),
        Step::Wait(4),
        Step::Check(
            "a click on the locked line selects nothing",
            plan_locked_not_picked,
        ),
        Step::Do("clear the selection", plan_clear),
        Step::Drag(
            Spot::Model(VIEW, [-500.0, 5500.0, 0.0]),
            Spot::Model(VIEW, [2500.0, 8500.0, 0.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(6),
        Step::Check(
            "a box left to right takes the arc it wholly contains",
            plan_box_left_to_right,
        ),
        Step::Do("clear the selection", plan_clear),
        Step::Drag(
            Spot::Model(VIEW, [2500.0, 6500.0, 0.0]),
            Spot::Model(VIEW, [1500.0, 5000.0, 0.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(6),
        Step::Check(
            "a box right to left takes the arc it touches",
            plan_box_right_to_left,
        ),
        Step::Do("clear the selection", plan_clear),
    ]
}

fn plan_check_snapping() -> Vec<Step> {
    vec![
        Step::Command("Line"),
        Step::Wait(4),
        Step::Check(
            "aiming at wall 2's end snaps to it, on the floor",
            plan_snap_wall_end,
        ),
        Step::Check(
            "aiming at the arc's centre snaps to it, on the floor",
            plan_snap_arc_centre,
        ),
        Step::Check(
            "aiming at the locked line's end snaps to it, on the floor",
            plan_snap_locked_end,
        ),
        Step::Escape,
        Step::Wait(3),
        Step::Picture("plan-snaps.png"),
    ]
}

/// The level's floor: the elevation a plan snap lands on.
fn plan_floor(c: &Curva) -> f64 {
    c.doc
        .state()
        .levels
        .current()
        .map_or(0.0, |level| level.elevation)
}

fn plan_add_arc_and_line(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let arc = Curve::arc(
        ARC_CENTRE,
        [2000.0, 6000.0, 0.0],
        [0.0, 8000.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    )
    .map_err(debug_text)?;
    let line = Curve::line(LOCKED_END, [-3000.0, -1000.0, 0.0]).map_err(debug_text)?;
    let arc_id = c.doc.add(arc);
    let line_id = c.doc.add(line);
    let locked = c.doc.lock(&[line_id]);
    run.ids = vec![arc_id, line_id];
    verdict(
        locked == 1,
        format!("arc {arc_id} and line {line_id} added; {locked} locked"),
    )
}

/// `run.ids` holds the arc at 0 and the locked line at 1. A wall's id is pushed at 2 once a click
/// selects it.
fn plan_check_objects(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let selectable = c.doc.selectable();
    let (arc, line) = (run.ids[0], run.ids[1]);
    verdict(
        selectable.contains(&arc) && !selectable.contains(&line) && selectable.len() >= 3,
        format!("selectable {selectable:?}; arc {arc} in it, locked line {line} out of it"),
    )
}

fn plan_show_page(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.settings.plan_pages = true;
    let plane = c.panes[VIEW].plane;
    c.panes[VIEW].view = curva_viewport::StandardView::Top;
    c.panes[VIEW].camera.plan(&plane);
    Ok(format!(
        "pane {VIEW} set to its top view with the plan page"
    ))
}

fn plan_frame(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-4000.0, -4000.0, 0.0], [6000.0, 9000.0, 0.0]);
    Ok("plan framed on the walls, the arc and the locked line".to_owned())
}

fn plan_page_drawn(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    verdict(
        c.plan_page_drawing(VIEW).is_some(),
        format!("pane {VIEW} has its plan page drawn"),
    )
}

fn plan_click_selects_wall(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let selected = c.doc.selection();
    match selected.as_slice() {
        [wall] if *wall != run.ids[0] && *wall != run.ids[1] => {
            run.ids.push(*wall);
            Ok(format!("wall {wall} selected by the click"))
        }
        other => Err(format!("the click selected {other:?}, not one wall")),
    }
}

fn plan_locked_not_picked(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let selected = c.doc.selection();
    verdict(
        !selected.contains(&run.ids[1]),
        format!(
            "selection {selected:?} leaves out the locked line {}",
            run.ids[1]
        ),
    )
}

fn plan_clear(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.doc.select(&[]);
    Ok("selection cleared".to_owned())
}

fn plan_box_left_to_right(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let selected = c.doc.selection();
    let arc = run.ids[0];
    verdict(
        selected == vec![arc],
        format!("left to right selected {selected:?}, expected the arc {arc}"),
    )
}

fn plan_box_right_to_left(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let selected = c.doc.selection();
    let arc = run.ids[0];
    verdict(
        selected == vec![arc],
        format!("right to left selected {selected:?}, expected the arc {arc}"),
    )
}

/// Aims the Line command at a model point, as a pointer would, and reports the snap it finds.
fn plan_aim(c: &Curva, ui: &egui::Ui, at: Point) -> Result<(Point, Option<SnapHit>), String> {
    let rect = c
        .pane_areas
        .get(VIEW)
        .copied()
        .flatten()
        .ok_or("the plan view has no area")?
        .0;
    let size = viewports::pane_size(rect);
    let screen = screen_of(c, VIEW, at).ok_or("the model point is off screen")?;
    c.aim(ui, VIEW, screen, size)
        .ok_or_else(|| "nothing was aimed at".to_owned())
}

/// Passes when aiming at `at` gives a snap of `kind` at `at`'s x and y, on the level's floor.
fn plan_snap_at(
    c: &Curva,
    ui: &egui::Ui,
    at: Point,
    kind: SnapKind,
    label: &str,
) -> Result<String, String> {
    let floor = plan_floor(c);
    let (_, hit) = plan_aim(c, ui, at)?;
    match hit {
        Some(hit) if hit.kind == kind => {
            let expected = [at[0], at[1], floor];
            verdict(
                near(hit.point, expected),
                format!(
                    "{label}: {kind:?} at {:?}, expected {expected:?}",
                    hit.point
                ),
            )
        }
        Some(hit) => Err(format!("{label}: snapped as {:?}, not {kind:?}", hit.kind)),
        None => Err(format!("{label}: no snap")),
    }
}

fn plan_snap_wall_end(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    plan_snap_at(c, ui, WALL_END, SnapKind::End, "wall 2 end")
}

fn plan_snap_arc_centre(
    c: &mut Curva,
    ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    plan_snap_at(c, ui, ARC_CENTRE, SnapKind::Center, "arc centre")
}

fn plan_snap_locked_end(
    c: &mut Curva,
    ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    plan_snap_at(c, ui, LOCKED_END, SnapKind::End, "locked line end")
}

/// The steps of `plan-edit`: a wall drawn over a plan page. Its preview is held over the plan when the
/// wall is made, and released once a shown page has the wall in it (live-plans spec §3, decision B).
/// Gumball moves and typed dimensions are not scripted here: they need handle positions read from the
/// running window. Their paths are covered by the code that builds the preview, not by this check.
pub(super) fn plan_edit_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("show the pane's plan from its page", plan_show_page),
        Step::Settle,
        Step::Do("frame the plan", plan_frame),
        Step::Wait(SETTLE),
        Step::Check("the plan page is drawn", plan_page_drawn),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Wait(3),
        Step::Picture("plan-edit-wall-drawing.png"),
        Step::Command(""),
        Step::Wait(1),
        Step::Check(
            "the wall's preview is held over the plan when it is made",
            plan_edit_held,
        ),
        Step::Settle,
        Step::Check(
            "the hold is released once the plan shows the wall",
            plan_edit_released,
        ),
        Step::Picture("plan-edit-wall-made.png"),
        Step::Do("select the wall", plan_select_wall),
        Step::Settle,
        Step::Check(
            "the gumball sits at the wall's middle",
            plan_gumball_at_wall,
        ),
        Step::Drag(
            Spot::Model(VIEW, [2500.0, 0.0, 0.0]),
            Spot::Model(VIEW, [2500.0, 1500.0, 0.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(1),
        Step::Check(
            "the dragged wall's preview is held over the plan",
            plan_edit_held,
        ),
        Step::Settle,
        Step::Check(
            "the hold is released once the plan shows the moved wall",
            plan_edit_released,
        ),
        Step::Command(""),
        Step::Command("move"),
        Step::Command(""),
        Step::Command("0,0"),
        Step::Wait(1),
        Step::Check("Move's preview is drawn over the plan", plan_preview_shown),
        Step::Escape,
        Step::Command("copy"),
        Step::Command(""),
        Step::Command("0,0"),
        Step::Wait(1),
        Step::Check("Copy's preview is drawn over the plan", plan_preview_shown),
        Step::Escape,
        Step::Command("rotate"),
        Step::Command(""),
        Step::Command("0,0"),
        Step::Wait(1),
        Step::Check(
            "Rotate's preview is drawn over the plan",
            plan_preview_shown,
        ),
        Step::Escape,
    ]
}

fn plan_select_wall(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let id = c
        .doc
        .state()
        .objects
        .last()
        .map(|object| object.id)
        .ok_or_else(|| "no wall to select".to_owned())?;
    c.doc.select(&[id]);
    Ok(format!("wall {id} selected"))
}

fn plan_gumball_at_wall(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let Some(gumball) = c.natural_gumball() else {
        return verdict(false, "no gumball on the selected wall".to_owned());
    };
    let [x, y, _] = gumball.centre;
    verdict(
        (x - 2500.0).abs() < 1.0 && y.abs() < 200.0,
        format!("gumball at ({x:.0}, {y:.0}); the wall's middle is (2500, 0)"),
    )
}

fn plan_preview_shown(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let shown = c
        .processor
        .preview(&c.doc, Some([0.0, 500.0, 0.0]), "")
        .len();
    verdict(
        shown > 0,
        format!("{shown} preview curve(s) drawn over the plan while the command waits"),
    )
}

fn plan_edit_held(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let held = c.held_previews.len();
    verdict(
        held > 0,
        format!("{held} preview(s) held over the plan after the wall was made"),
    )
}

fn plan_edit_released(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let held = c.held_previews.len();
    let page = c.plan_page_drawing(VIEW).is_some();
    verdict(
        held == 0 && page,
        format!("{held} preview(s) still held; plan page drawn: {page}"),
    )
}
