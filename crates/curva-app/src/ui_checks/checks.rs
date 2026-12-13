//! The checks, by the name `--check` gives each. A check is a list of steps the harness runs in
//! order (see `Step` in the parent module): pointer and key input through egui, command lines handed
//! to the processor, and assertions that read Curva's own state (the command line, the document, the
//! camera, the snaps, the layout) after the input has done its part.
//!
//! What a check cannot drive, it says. The Bevy-drawn surfaces of Shaded and Ghosted are not readable
//! through egui, so those checks assert the display mode and the snap points, not their pixels. No
//! check writes the Windows clipboard.

use super::{Act, Options, SETTLE, Spot, Step, Target, UiChecks};
use crate::*;
use curva_commands::DisplayMode;
use curva_document::{Shape, annotation::Annotation};
use curva_kernel::{Body, Curve, Point};
use curva_viewport::{Handle, SnapKind};

/// The viewport the checks drive: the perspective view, the one the starting layout shows.
const VIEW: usize = crate::PERSPECTIVE;

/// The steps of the check called `options.check`, or why there is no such check.
pub(crate) fn steps(options: &Options) -> Result<Vec<Step>, String> {
    Ok(match options.check.as_str() {
        "" | "layouts" => layouts(options),
        "typing" => typing(),
        "options" => options_check(),
        "escape" => escape(),
        "previews" => previews(),
        "snapping" => snapping(),
        "fillet-edge" => fillet_edge(),
        "clipboard" => clipboard(),
        "architecture" => architecture(),
        "dimensions" => dimensions(),
        "panels" => panels(),
        "gumball" => gumball_check(),
        "wall-probe" => wall_probe(),
        "wall-click-probe" => wall_click_probe(),
        "wall-frame-first" => wall_frame_first(),
        "box-frame-after" => box_frame_after(),
        "wall-keyboard" => wall_keyboard(),
        "box-keyboard" => box_keyboard(),
        other => {
            return Err(format!(
                "no check called {other:?}; the checks are layouts, typing, options, escape, previews, snapping, clipboard, architecture, dimensions, panels and gumball"
            ));
        }
    })
}

// ---- Check 1 (the step 1 layouts check, unchanged in what it tests) ----

/// The floating Layouts panel: its close cross and hide V, each pressed with the release in the press
/// frame and one frame later. This is the check that did not reproduce the owner's fault.
fn layouts(options: &Options) -> Vec<Step> {
    let mut steps = vec![Step::Start];
    if !options.saved_layout {
        // The saved layout already has Layouts open, so it is opened here only for the standard one.
        steps.push(Step::Do("open Layouts", open_layouts));
    }
    steps.push(Step::Settle);
    if options.first_sheet {
        steps.push(Step::Do("show the first sheet", first_sheet));
    }
    steps.push(Step::Wait(SETTLE));
    steps.extend([
        Step::Picture("R1-before.png"),
        Step::Click(Spot::Layouts(Target::Close), true),
        Step::Check(
            "R1 close cross, press and release in one frame",
            layouts_closed,
        ),
        Step::Do("reopen Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Picture("R2-before.png"),
        Step::Click(Spot::Layouts(Target::Fold), false),
        Step::Check("R2 hide V, release one frame later", layouts_folded),
        Step::Do("reopen Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Picture("R3-before.png"),
        Step::Click(Spot::Layouts(Target::Close), false),
        Step::Check("R3 close cross, release one frame later", layouts_closed),
        Step::Do("reopen Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Picture("R4-before.png"),
        Step::Click(Spot::Layouts(Target::Fold), true),
        Step::Check("R4 hide V, press and release in one frame", layouts_folded),
    ]);
    steps
}

fn open_layouts(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.open_piece(layout::Piece::Layouts);
    Ok("opened the way the Layouts command opens it".to_owned())
}

fn first_sheet(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let Some(sheet) = c.doc.layouts().first().map(|sheet| sheet.id) else {
        return Err(format!(
            "no sheet in the model ({} objects)",
            c.doc.state().objects.len()
        ));
    };
    c.go_to_space(Some(sheet));
    Ok(format!(
        "sheet {sheet} shown; {} objects in the model",
        c.doc.state().objects.len()
    ))
}

fn verdict(pass: bool, measured: String) -> Result<String, String> {
    if pass { Ok(measured) } else { Err(measured) }
}

fn layouts_closed(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let placed = c.layout.panel_of(layout::Piece::Layouts).is_some();
    let closed = c.layout.closed.contains(&layout::Piece::Layouts);
    verdict(
        !placed && closed,
        format!(
            "still placed: {placed}; in closed list: {closed}; pixels_per_point {}",
            ui.ctx().pixels_per_point()
        ),
    )
}

fn layouts_folded(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let place = c
        .layout
        .panel_of(layout::Piece::Layouts)
        .and_then(|panel| c.layout.place(panel));
    let placed = place.is_some();
    let hidden = place.is_some_and(|place| place.hidden);
    verdict(
        hidden,
        format!(
            "placed: {placed}; hidden: {hidden}; pixels_per_point {}",
            ui.ctx().pixels_per_point()
        ),
    )
}

// ---- Check 3: typing after a viewport click ----

/// Click in empty space of a viewport, then type a command name without clicking the command line.
/// The keys must reach the command line; Enter must then run the command.
fn typing() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Click(Spot::Pane(VIEW, 0.50, 0.50), false),
        Step::Wait(4),
        Step::Type("Box"),
        Step::Check(
            "3a typed after a viewport click: the command line reads Box",
            command_line_reads_box,
        ),
        Step::Enter,
        Step::Check("3b Enter runs Box", box_is_running),
        Step::Picture("typing-box-running.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn command_line_reads_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    verdict(
        c.typed == "Box",
        format!("command line reads {:?}", c.typed),
    )
}

fn box_is_running(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let running = c.processor.is_running();
    let prompt = c.processor.prompt();
    verdict(
        running && c.typed.is_empty(),
        format!(
            "running {running}; prompt {prompt:?}; command line {:?}",
            c.typed
        ),
    )
}

// ---- Check 2: options, by clicking the label and by typing it, as separate checks ----

/// Circle's 2Point option, clicked and typed; then Rectangle's Center option, clicked and typed.
fn options_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("Circle"),
        Step::Wait(3),
        Step::Check("2a the Circle prompt lists 2Point", prompt_lists_2point),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Circle"),
        Step::Wait(3),
        Step::Picture("options-circle-chips.png"),
        Step::Click(Spot::Option("2Point"), false),
        Step::Check(
            "2b clicking 2Point moves on to the diameter",
            moved_to_diameter,
        ),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Circle"),
        Step::Wait(3),
        Step::Type("2Point"),
        Step::Enter,
        Step::Wait(3),
        Step::Check(
            "2c typing 2Point moves on to the diameter",
            moved_to_diameter,
        ),
        Step::Do("note the object count", note_count),
        Step::Type("0,0"),
        Step::Enter,
        Step::Type("2000,0"),
        Step::Enter,
        Step::Wait(4),
        Step::Check(
            "2d the typed diameter makes the circle: bounds 0 to 2000, -1000 to 1000",
            circle_on_typed_diameter,
        ),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Rectangle"),
        Step::Wait(3),
        Step::Do("note the Rectangle prompt", note_prompt),
        Step::Click(Spot::Option("Center"), false),
        Step::Check("2e clicking Center moves the Rectangle on", prompt_changed),
        Step::Escape,
        Step::Wait(3),
        Step::Command("Rectangle"),
        Step::Wait(3),
        Step::Do("note the Rectangle prompt", note_prompt),
        Step::Type("Center"),
        Step::Enter,
        Step::Wait(3),
        Step::Check("2f typing Center moves the Rectangle on", prompt_changed),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn prompt_lists_2point(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let prompt = c.processor.prompt().unwrap_or_default();
    verdict(prompt.contains("2Point"), format!("prompt {prompt:?}"))
}

fn moved_to_diameter(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let question = c.processor.question().unwrap_or_default();
    verdict(
        question.to_lowercase().contains("diameter"),
        format!("question {question:?}"),
    )
}

fn note_prompt(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    run.text = c.processor.prompt().unwrap_or_default();
    Ok(format!("prompt {:?}", run.text))
}

fn prompt_changed(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let prompt = c.processor.prompt().unwrap_or_default();
    verdict(
        prompt != run.text,
        format!("prompt {prompt:?}, was {:?}", run.text),
    )
}

fn note_count(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    run.count = c.doc.state().objects.len();
    Ok(format!("{} objects", run.count))
}

fn circle_on_typed_diameter(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let bounds = c
        .doc
        .state()
        .objects
        .last()
        .and_then(|object| object.shape.bounds());
    let fits = bounds.is_some_and(|(low, high)| {
        near(low, [0.0, -1000.0, 0.0]) && near(high, [2000.0, 1000.0, 0.0])
    });
    verdict(
        objects == run.count + 1 && fits,
        format!(
            "objects {objects} (was {}); bounds {bounds:?}, expected 0 to 2000 by -1000 to 1000",
            run.count
        ),
    )
}

// ---- Check 5: Escape ----

/// Copy one copy, then Escape keeps the copy; then with nothing running Escape clears the selection.
fn escape() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a line and select it", add_line),
        Step::Do("note the object count", note_count),
        Step::Wait(3),
        Step::Command("Copy"),
        Step::Wait(3),
        Step::Click(Spot::Pane(VIEW, 0.35, 0.50), false),
        Step::Click(Spot::Pane(VIEW, 0.65, 0.50), false),
        Step::Wait(6),
        Step::Check("5a Copy with one copy: one more object", one_more_object),
        Step::Escape,
        Step::Wait(3),
        Step::Check(
            "5b Escape: the copy stays and nothing is running",
            copy_kept,
        ),
        Step::Do("select the line only", select_line),
        Step::Wait(3),
        Step::Escape,
        Step::Wait(3),
        Step::Check(
            "5c Escape with nothing running: the selection is empty",
            selection_empty,
        ),
    ]
}

fn add_line(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let line = Curve::line([0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]).map_err(debug_text)?;
    let id = c.doc.add(line);
    c.doc.select(&[id]);
    run.ids = vec![id];
    Ok(format!("line {id} added and selected"))
}

fn one_more_object(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    verdict(
        objects == run.count + 1,
        format!("objects {objects}, was {}", run.count),
    )
}

fn copy_kept(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let running = c.processor.is_running();
    verdict(
        objects == run.count + 1 && !running,
        format!("objects {objects}, was {}; running {running}", run.count),
    )
}

fn select_line(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    c.doc.select(&run.ids);
    Ok(format!("selection {:?}", c.doc.selection()))
}

fn selection_empty(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let selection = c.doc.selection();
    verdict(selection.is_empty(), format!("selection {selection:?}"))
}

// ---- Check 4: previews, and orbit while one is shown ----

/// Box: base corners clicked, the pointer raised for the height; the preview must be drawn, then hold
/// while the view is orbited (a right-button drag, which the viewport treats as orbit).
fn previews() -> Vec<Step> {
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

fn preview_drawn(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let curves = c.processor.preview(&c.doc, c.last_aim, &c.typed).len();
    let bodies = c.processor.preview_bodies(&c.doc, c.last_aim, &c.typed);
    // The box's height: the z extent of the body's bounds, from its base (z 0) to its top.
    let height = bodies
        .iter()
        .find_map(|body| body.bounds().ok())
        .map_or(0.0, |(low, high)| high[2] - low[2]);
    verdict(
        bodies.len() == 1 && height > 1.0,
        format!(
            "{curves} curves and {} bodies; the body is {height:.1} high; aimed at {:?}",
            bodies.len(),
            c.last_aim
        ),
    )
}

fn note_preview(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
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

fn view_turned(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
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

fn preview_held(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let curves = c.processor.preview(&c.doc, c.last_aim, &c.typed).len();
    verdict(
        curves > 0 && curves == run.count,
        format!(
            "{curves} curves in the preview, {} before the orbit",
            run.count
        ),
    )
}

// ---- Check 1: snapping, in each display mode ----

/// A line, a polyline and an arc, and a 2000 mm box, in Wireframe, Shaded and Ghosted. In each mode the
/// nine targets on the curves are aimed at with the curves framed, then the box's eight corners with
/// the box framed. Each aim must give the matching kind at the matching point.
fn snapping() -> Vec<Step> {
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

fn mode_steps(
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

fn add_snap_geometry(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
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

fn frame_curves(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-500.0, -500.0, 0.0], [5500.0, 8500.0, 0.0]);
    Ok("view framed on the three curves".to_owned())
}

/// Frames the view on the box alone, so its corners are far enough apart on screen to aim at.
fn frame_box(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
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

fn set_mode(c: &mut Curva, run: &mut UiChecks, mode: DisplayMode) -> Result<String, String> {
    c.panes[VIEW].set_display(mode);
    run.mode = Some(mode);
    Ok(format!("view {VIEW} set to {mode:?}"))
}

fn wireframe(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    set_mode(c, run, DisplayMode::Wireframe)
}

fn shaded(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    set_mode(c, run, DisplayMode::Shaded)
}

fn ghosted(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    set_mode(c, run, DisplayMode::Ghosted)
}

const BOX_LOW: f64 = -4000.0;
const BOX_SIZE: f64 = 2000.0;

/// The nine snap targets of the three curves: an end, a middle or a centre of each.
fn curve_targets() -> Vec<(Point, SnapKind)> {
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
fn box_targets() -> Vec<(Point, SnapKind)> {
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

fn check_curve_snaps(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    check_targets(c, ui, run, curve_targets())
}

fn check_box_snaps(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    check_targets(c, ui, run, box_targets())
}

/// Decision 0016 (the owner's): a snap reaches only what is visible, so in Shaded a corner behind a
/// face does not snap, while Wireframe and Ghosted show every corner (docs/specs/fixes-0.3.0.md:8,
/// "Only Shaded hides snap points behind faces"; mouse.rs). A corner is hidden from the camera when
/// the line from its eye to the corner meets the box before reaching it, so a face is hit first. The
/// visible corners must snap as ends; the hidden ones must not, so aiming at one gives no snap.
fn check_box_snaps_shaded(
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
    let mut snapped = Vec::new();
    for (point, _) in &hidden {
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

/// The fraction of the way from `eye` to `corner` at which the line of sight first enters the box
/// (`low` to `high`), if it does so before reaching the corner; `None` if it does not. A corner the
/// box hides from `eye` is entered first, so a face is hit before it.
fn ray_meets_box_first(eye: Point, corner: Point, low: Point, high: Point) -> Option<f64> {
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
fn check_targets(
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

// ---- Check 8: clipboard (Curva's own copy and paste; the Windows clipboard is not written) ----

/// Copy into Curva's clipboard, then the paste a Ctrl+V gives when the clipboard holds Curva's mark.
/// The copy's Windows-clipboard write (`ctx.copy_text`) is left out so the owner's clipboard is not
/// replaced; the paste itself reads nothing from the system.
fn clipboard() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a line and select it", add_line),
        Step::Do("note the object count", note_count),
        Step::Do(
            "copy into Curva's clipboard, without the Windows write",
            copy_internal,
        ),
        Step::Wait(3),
        Step::Do(
            "send the paste a Ctrl+V gives when the clipboard holds Curva's mark",
            paste_mark,
        ),
        Step::Wait(6),
        Step::Check(
            "8a Ctrl+V pastes one object of the same kind and bounds",
            pasted_copy,
        ),
        Step::Picture("clipboard-pasted.png"),
        Step::Wait(2),
    ]
}

fn copy_internal(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    // The same step the Copy shortcut takes before it writes the mark to the system clipboard.
    let shapes: Vec<_> = c
        .selected_shapes()
        .into_iter()
        .map(|(id, shape)| (shape, c.doc.layer_of(id)))
        .collect();
    let copied = shapes.len();
    c.clipboard = shapes;
    Ok(format!("{copied} object copied into Curva's clipboard"))
}

fn paste_mark(_c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    run.timed
        .push((0, egui::Event::Paste(crate::CLIPBOARD_MARK.to_owned())));
    Ok("paste event sent".to_owned())
}

fn pasted_copy(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let Some((kind, bounds)) = c
        .clipboard
        .first()
        .map(|entry| (std::mem::discriminant(&entry.0), entry.0.bounds()))
    else {
        return Err("Curva's clipboard is empty".to_owned());
    };
    let objects = c.doc.state().objects.len();
    let Some(last) = c.doc.state().objects.last() else {
        return Err("no object in the model".to_owned());
    };
    let same_kind = std::mem::discriminant(&last.shape) == kind;
    let same_bounds = last.shape.bounds() == bounds;
    let typed = c.typed.clone();
    verdict(
        objects == run.count + 1 && same_kind && same_bounds && typed.is_empty(),
        format!(
            "objects {objects} (was {}); same kind {same_kind}; same bounds {same_bounds}; command line {typed:?}",
            run.count
        ),
    )
}

// ---- Wall and Door, probed: is anything still drawn as a preview once they are placed? ----

/// What the viewport would draw now and what is running, as one line: the probe the wall checks read.
fn probe_line(c: &Curva, ui: &egui::Ui) -> String {
    let aim = c.last_aim;
    let bodies = c.processor.preview_bodies(&c.doc, aim, &c.typed).len();
    let curves = c.processor.preview(&c.doc, aim, &c.typed).len();
    let replaces = c.processor.preview_replaces(&c.doc, aim, &c.typed).len();
    format!(
        "running {}, preview bodies {bodies}, preview curves {curves}, replaces {replaces}, ghosted bodies {}, ghosted corners {}, origin {:?}, objects {}, selected {}, real pointer {:?}, over pane {:?}, aim {aim:?}",
        c.processor.is_running(),
        c.ghosted.0.len(),
        c.ghosted.1.len(),
        c.drawing.origin,
        c.doc.state().objects.len(),
        c.doc.selection().len(),
        ui.input(|input| input.pointer.latest_pos()),
        c.mouse.over,
    )
}

fn probe(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    Ok(probe_line(c, ui))
}

/// The wall and the door typed as points, probed at each stage: after the wall, after the door, after
/// the pointer moves, and after Escape.
fn wall_probe() -> Vec<Step> {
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
fn wall_click_probe() -> Vec<Step> {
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
fn wall_frame_first() -> Vec<Step> {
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
fn box_frame_after() -> Vec<Step> {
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

fn add_plain_box(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let body = Body::cuboid([0.0, 0.0, 0.0], [5000.0, 230.0, 2700.0]).map_err(debug_text)?;
    let id = c.doc.add_body(body);
    Ok(format!("box {id} added"))
}

/// The wall and the door typed on the keyboard into the command line, with Enter after each line: the
/// path a person types on, rather than the processor's direct submit the other probes use.
fn wall_keyboard() -> Vec<Step> {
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
fn ghosts_gone(c: &mut Curva, ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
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
fn frame_far_box(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let margin = 500.0;
    c.frame_all(
        [20000.0 - margin, 20000.0 - margin, -margin],
        [22000.0 + margin, 22000.0 + margin, 2000.0 + margin],
    );
    Ok("view framed on the box".to_owned())
}

/// A Box typed from the keyboard far from the origin, probed and checked like the wall, to see
/// whether other solids leave the same ghost.
fn box_keyboard() -> Vec<Step> {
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

// ---- Check 4d: FilletEdge's preview (docs/releasing.md item 4) ----

const FILLET_BOX: f64 = 2000.0;
const FILLET_RADIUS: f64 = 200.0;

/// FilletEdge on a 2000 mm box: an edge of its top face picked, Enter to finish the picks, then a
/// radius of 200 typed. The preview is the rounded solid, with one more face than the box's six and
/// less volume by the rounded corner, (1 - pi/4) r^2 L with L the edge's 2000 mm. Escape then leaves
/// the box as it was.
fn fillet_edge() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a 2000 mm box", add_fillet_box),
        Step::Do("frame the box", frame_fillet_box),
        Step::Do("view set to Shaded", shaded),
        Step::Wait(SETTLE),
        Step::Command("FilletEdge"),
        Step::Wait(4),
        // The midpoint of an edge of the top face, which faces the camera.
        Step::Click(Spot::Model(VIEW, [1000.0, 2000.0, 2000.0]), false),
        Step::Wait(4),
        Step::Enter,
        Step::Wait(4),
        Step::Type("200"),
        Step::Wait(6),
        Step::Check(
            "4d FilletEdge preview: one more face, less volume by the rounded corner",
            fillet_preview,
        ),
        Step::Picture("fillet-preview.png"),
        Step::Escape,
        Step::Wait(3),
        Step::Check("4e Escape leaves the box as it was", fillet_box_kept),
    ]
}

fn add_fillet_box(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let cube = Body::cuboid([0.0; 3], [FILLET_BOX; 3]).map_err(debug_text)?;
    let id = c.doc.add_body(cube);
    run.ids = vec![id];
    run.count = c.doc.state().objects.len();
    Ok(format!("box {id} of {FILLET_BOX} mm added"))
}

fn frame_fillet_box(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let margin = 200.0;
    c.frame_all([-margin; 3], [FILLET_BOX + margin; 3]);
    Ok("view framed on the box".to_owned())
}

/// The preview FilletEdge shows for the picked edge and the typed radius: one body, with more faces
/// than the box and less volume by the rounded corner.
fn fillet_preview(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let bodies = c.processor.preview_bodies(&c.doc, c.last_aim, &c.typed);
    let removed = (1.0 - std::f64::consts::FRAC_PI_4) * FILLET_RADIUS * FILLET_RADIUS * FILLET_BOX;
    let box_volume = FILLET_BOX.powi(3);
    let expected = box_volume - removed;
    let (faces, volume) = match bodies.first() {
        Some(body) => (
            body.face_count().unwrap_or(0),
            body.volume().unwrap_or(f64::NAN),
        ),
        None => (0, f64::NAN),
    };
    let ok = bodies.len() == 1 && faces > 6 && (volume - expected).abs() <= 1e-3 * removed;
    verdict(
        ok,
        format!(
            "{} preview body; {faces} faces (the box has 6); volume {volume:.0} mm3 against {expected:.0} ({box_volume:.0} less {removed:.0} for the rounded corner); typed {:?}",
            bodies.len(),
            c.typed
        ),
    )
}

/// After Escape the box is the only object, with its own volume.
fn fillet_box_kept(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let volume = c
        .doc
        .state()
        .objects
        .iter()
        .find(|o| run.ids.contains(&o.id))
        .and_then(|o| o.shape.body())
        .and_then(|body| body.volume().ok());
    let box_volume = FILLET_BOX.powi(3);
    verdict(
        objects == run.count && volume.is_some_and(|v| (v - box_volume).abs() < 1.0),
        format!(
            "objects {objects} (was {}); box volume {volume:?}, {box_volume:.0} before",
            run.count
        ),
    )
}

// ---- Check 7: the gumball. An arrow moves the selection along its axis; the circle on an axis
// extrudes a closed curve into a solid; an arrow dropped on a line's end lines the selection up with it ----

/// The area of the rectangle the gumball checks draw: 2000 by 1000 mm.
const RECTANGLE_AREA: f64 = 2000.0 * 1000.0;

/// How far beyond a handle each drag goes, in points: clear of the handle, so it is a drag.
const PULL: f32 = 120.0;

fn gumball_check() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do(
            "draw a closed rectangle 2000 by 1000 and select it",
            add_rectangle,
        ),
        Step::Do("frame the view on it", frame_rectangle),
        Step::Wait(SETTLE),
        Step::Do("note the gumball's centre", note_centre),
        Step::Drag(
            Spot::Handle(Handle::Move(0)),
            Spot::Outward(Handle::Move(0), PULL),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "G1 X arrow pulled outward: the selection moves along X only",
            moved_along_x,
        ),
        Step::Picture("gumball-moved.png"),
        Step::Do("note the solids", note_solids),
        Step::Drag(
            Spot::Handle(Handle::Extrude(2)),
            Spot::Outward(Handle::Extrude(2), PULL),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "G2 circle on Z pulled up: the closed rectangle becomes a solid, volume = area x height",
            extruded_solid,
        ),
        Step::Picture("gumball-extruded.png"),
        Step::Do(
            "draw a line at x 5000 and a second rectangle, selected",
            add_snap_target,
        ),
        Step::Do("frame the view on both", frame_snap_target),
        Step::Wait(SETTLE),
        Step::Do("note the gumball's centre", note_centre),
        Step::Drag(
            Spot::Handle(Handle::Move(0)),
            Spot::Model(VIEW, [5000.0, 800.0, 0.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "G3 X arrow dropped on a line's end at x 5000: the centre lines up with it",
            snapped_to_x,
        ),
        Step::Picture("gumball-snapped.png"),
    ]
}

/// A closed rectangle 2000 by 1000 mm on the ground.
fn rectangle() -> Result<Curve, String> {
    Curve::polyline(
        vec![
            [0.0, 0.0, 0.0],
            [2000.0, 0.0, 0.0],
            [2000.0, 1000.0, 0.0],
            [0.0, 1000.0, 0.0],
        ],
        true,
    )
    .map_err(debug_text)
}

fn add_rectangle(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let id = c.doc.add(rectangle()?);
    c.doc.select(&[id]);
    run.ids = vec![id];
    Ok(format!("rectangle {id} added and selected"))
}

fn frame_rectangle(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-500.0, -500.0, 0.0], [2500.0, 1500.0, 0.0]);
    Ok("view framed on the rectangle".to_owned())
}

/// Keeps the gumball's centre, as the presses use it, for the check that follows.
fn note_centre(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let centre = c.gumball().ok_or("no gumball: nothing is selected")?.centre;
    run.numbers = centre.to_vec();
    Ok(format!("gumball centre {centre:?}"))
}

/// The centre `note_centre` kept.
fn centre_noted(run: &UiChecks) -> Result<Point, String> {
    match run.numbers.as_slice() {
        [x, y, z] => Ok([*x, *y, *z]),
        _ => Err("no gumball centre was noted".to_owned()),
    }
}

/// The X arrow moves the selection along X: its centre changes in X and in no other direction.
fn moved_along_x(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let before = centre_noted(run)?;
    let now = c.gumball().ok_or("no gumball")?.centre;
    let moved = [now[0] - before[0], now[1] - before[1], now[2] - before[2]];
    verdict(
        moved[0] > 1.0 && moved[1].abs() < 1e-6 && moved[2].abs() < 1e-6,
        format!("centre {before:?} -> {now:?}, moved {moved:?}"),
    )
}

fn note_solids(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    run.count = solids_of(c).len();
    Ok(format!("{} solids before the extrude", run.count))
}

/// The solids in the document, in the order they were made: the volume, height and lowest z of each.
fn solids_of(c: &Curva) -> Vec<(f64, f64, f64)> {
    c.doc
        .state()
        .objects
        .iter()
        .filter_map(|object| object.shape.body())
        .filter(|body| body.is_solid())
        .filter_map(|body| {
            let (low, high) = body.bounds().ok()?;
            Some((body.volume().ok()?, high[2] - low[2], low[2]))
        })
        .collect()
}

/// The newest solid is the closed rectangle pulled up: its volume is the area times its height.
fn extruded_solid(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let solids = solids_of(c);
    let before = run.count;
    let count = solids.len();
    let Some(&(volume, height, low)) = solids.last() else {
        return verdict(false, format!("no solid in the document (was {before})"));
    };
    let expected = RECTANGLE_AREA * height;
    verdict(
        solids.len() == before + 1
            && height > 1.0
            && low.abs() < 1e-3
            && (volume - expected).abs() <= 1e-3 * expected,
        format!(
            "solids {count} (was {before}); newest volume {volume:.1}, height {height:.3} from z {low:.3}; area x height {expected:.1}"
        ),
    )
}

fn add_snap_target(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let line = Curve::line([5000.0, 200.0, 0.0], [5000.0, 800.0, 0.0]).map_err(debug_text)?;
    let _line = c.doc.add(line);
    let id = c.doc.add(rectangle()?);
    c.doc.select(&[id]);
    run.ids = vec![id];
    Ok(format!("line at x 5000 added; rectangle {id} selected"))
}

fn frame_snap_target(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-500.0, -500.0, 0.0], [5500.0, 1500.0, 0.0]);
    Ok("view framed on the rectangle and the line".to_owned())
}

/// Dropped on a line's end at x 5000, the X arrow lines the selection's centre up with that point along X.
fn snapped_to_x(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let before = centre_noted(run)?;
    let now = c.gumball().ok_or("no gumball")?.centre;
    verdict(
        (now[0] - 5000.0).abs() < 1e-3
            && (now[1] - before[1]).abs() < 1e-6
            && (now[2] - before[2]).abs() < 1e-6,
        format!("centre {before:?} -> {now:?}; the snapped end is at x 5000"),
    )
}

// ---- Small helpers ----

/// Where a point of the model lands on a viewport's screen, in points from the viewport's corner.
fn screen_of(c: &Curva, pane: usize, at: Point) -> Option<[f64; 2]> {
    let (rect, _) = c.pane_areas.get(pane).copied().flatten()?;
    c.panes[pane].camera.project(at, viewports::pane_size(rect))
}

/// Whether two points are the same to within a micrometre-sized tolerance (model units are mm).
fn near(a: Point, b: Point) -> bool {
    a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-3)
}

fn debug_text<E: std::fmt::Debug>(error: E) -> String {
    format!("{error:?}")
}

// ---- Wall and Door: typed points through the commands, as the architecture tests run them ----

/// The wall the architecture tests make: 5000 mm long, 230 mm thick, 2700 mm high.
const WALL_VOLUME: f64 = 5000.0 * 230.0 * 2700.0;

/// A wall from 0,0 to 5000,0 (ended by an empty line), then a door clicked 2000 along it.
fn architecture() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("note the object count", note_count),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(6),
        Step::Check(
            "W1 wall 0,0 to 5000,0: one wall, 5000 x 230 x 2700 mm",
            wall_made,
        ),
        Step::Do("note the object count", note_count),
        Step::Command("door"),
        Step::Command("2000,300"),
        Step::Wait(6),
        Step::Check(
            "W2 door clicked 2000 along the wall: hosted at 2000, not flipped, built",
            door_made,
        ),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Picture("architecture-wall-door.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn wall_made(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let wall = c
        .doc
        .state()
        .objects
        .last()
        .is_some_and(|object| c.doc.opo_object(object.id).is_some());
    let volumes = built_volumes(c);
    verdict(
        objects == run.count + 1
            && wall
            && volumes.len() == 1
            && (volumes[0] - WALL_VOLUME).abs() < 5e5,
        format!(
            "objects {objects} (was {}); last object carries wall values {wall}; volumes {volumes:.0?} against {WALL_VOLUME:.0}",
            run.count
        ),
    )
}

fn door_made(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let objects = c.doc.state().objects.len();
    let host = c
        .doc
        .state()
        .objects
        .iter()
        .find_map(|object| c.doc.opo_object(object.id).and_then(|opo| opo.host));
    let built = c.doc.state().objects.last().is_some_and(|object| {
        c.doc
            .opo_object(object.id)
            .is_some_and(|opo| opo.built.is_some())
    });
    let placed = host.is_some_and(|h| h.distance == 2000.0 && !h.swing_flipped && !h.hinge_flipped);
    verdict(
        objects == run.count + 1 && placed && built,
        format!(
            "objects {objects} (was {}); host distance {:?}; built {built}",
            run.count,
            host.map(|h| h.distance)
        ),
    )
}

/// The volumes of the bodies built from the document's architecture objects, as the wall tests take them.
fn built_volumes(c: &Curva) -> Vec<f64> {
    c.doc
        .state()
        .objects
        .iter()
        .filter_map(|object| object.shape.as_instance())
        .flat_map(|instance| c.doc.instance_shapes(&instance))
        .filter_map(|(shape, _)| shape.body().and_then(|body| body.volume().ok()))
        .collect()
}

fn frame_wall(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-500.0, -1000.0, 0.0], [5500.0, 1000.0, 2700.0]);
    Ok("view framed on the wall".to_owned())
}

// ---- Dimensions: radius, diameter and angle, on a sheet of drawing 06 ----

/// A circle of radius 5 on the first sheet, then its radius and diameter, and an angle from points.
/// The picks are the points the viewport's click hands the command processor.
fn dimensions() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("show the first sheet", first_sheet),
        Step::Wait(SETTLE),
        Step::Do("note the object count", note_count),
        Step::Command("Circle"),
        Step::Command("0,0"),
        Step::Command("5"),
        Step::Wait(4),
        Step::Command("DimRadius"),
        Step::Do("pick the circle at 5,0", pick_5_0),
        Step::Do("place the text at 9,3", pick_9_3),
        Step::Wait(6),
        Step::Check(
            "D1 DimRadius of a radius-5 circle: 5, shown R5.00",
            radius_check,
        ),
        Step::Command("DimDiameter"),
        Step::Do("pick the circle at 0,5", pick_0_5),
        Step::Do("place the text at 3,9", pick_3_9),
        Step::Wait(6),
        Step::Check(
            "D2 DimDiameter of the same circle: 10, shown Ø10.00",
            diameter_check,
        ),
        Step::Command("DimAngle"),
        Step::Command("Points"),
        Step::Command("0,0"),
        Step::Command("10,0"),
        Step::Command("10,10"),
        Step::Command("8,3"),
        Step::Wait(6),
        Step::Check(
            "D3 DimAngle from 0,0 / 10,0 / 10,10 / 8,3: 45 degrees",
            angle_check,
        ),
        Step::Do("frame the dimensions", frame_dims),
        Step::Wait(SETTLE),
        Step::Picture("dimensions.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn pick_5_0(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    pick(c, [5.0, 0.0, 0.0])
}

fn pick_9_3(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    pick(c, [9.0, 3.0, 0.0])
}

fn pick_0_5(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    pick(c, [0.0, 5.0, 0.0])
}

fn pick_3_9(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    pick(c, [3.0, 9.0, 0.0])
}

/// A click in a viewport, as far as the command processor sees it.
fn pick(c: &mut Curva, at: Point) -> Result<String, String> {
    c.processor.click(&mut c.doc, at);
    let prompt = c.processor.prompt().unwrap_or_default();
    Ok(format!("clicked {at:?}; prompt now {prompt:?}"))
}

fn radius_check(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    radial(c, 5.0, false)
}

fn diameter_check(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    radial(c, 10.0, true)
}

/// The last object is a radial dimension of `expected`: a radius, or a diameter when `diameter`.
fn radial(c: &mut Curva, expected: f64, diameter: bool) -> Result<String, String> {
    let Some(object) = c.doc.state().objects.last() else {
        return Err("the model has no object".to_owned());
    };
    let Shape::Annotation(Annotation::Radial(radial)) = &object.shape else {
        return Err("the last object is not a radial dimension".to_owned());
    };
    let mark = if radial.diameter { "Ø" } else { "R" };
    verdict(
        radial.diameter == diameter && (radial.value() - expected).abs() < 1e-9,
        format!(
            "value {:.3}, diameter {}, shown {mark}{:.2}",
            radial.value(),
            radial.diameter,
            radial.value()
        ),
    )
}

fn angle_check(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let Some(object) = c.doc.state().objects.last() else {
        return Err("the model has no object".to_owned());
    };
    let Shape::Annotation(Annotation::Angle(angle)) = &object.shape else {
        return Err("the last object is not an angle dimension".to_owned());
    };
    verdict(
        (angle.value() - 45.0).abs() < 1e-9,
        format!("angle {:.3} degrees", angle.value()),
    )
}

fn frame_dims(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-10.0, -10.0, 0.0], [15.0, 15.0, 0.0]);
    Ok("view framed on the dimensions".to_owned())
}

// ---- Check 6: panels, moved, merged and split with the pointer ----

/// Layouts dragged by its title to the right edge (docks there), dropped inside the Layers panel
/// (merges into its place), then the Properties tab pulled out of that place (floats alone). Hide,
/// close and restore of Layouts are the layouts check; edge resize is not run here.
fn panels() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("open Layouts", open_layouts),
        Step::Wait(SETTLE),
        Step::Drag(
            Spot::Grip(layout::Piece::Layouts),
            Spot::Screen(0.99, 0.55),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P1 move: Layouts dragged to the right edge docks there",
            docked_right,
        ),
        Step::Picture("panels-docked.png"),
        Step::Drag(
            Spot::Grip(layout::Piece::Layouts),
            Spot::Inside(layout::Piece::Layers, 0.5, 0.5),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P2 merge: Layouts dropped inside the Layers panel shares its place",
            merged_with_layers,
        ),
        Step::Drag(
            Spot::Tab(layout::Piece::Properties),
            Spot::Screen(0.45, 0.45),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P3 split: Properties pulled out of its tabs floats in a place of its own",
            split_floats,
        ),
        Step::Picture("panels-split.png"),
        Step::Check(
            "P4 clear (known failure, curva3d/curva#1164): the pulled Properties does not overlap the Layers place it came from",
            split_clear,
        ),
        Step::Do("note the width of Properties", note_width),
        Step::Drag(
            Spot::RightEdge(layout::Piece::Properties),
            Spot::Beyond(layout::Piece::Properties, 60.0),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "P5 resize: dragging Properties' right edge 60 points wider widens it",
            wider_by_60,
        ),
        Step::Picture("panels-resized.png"),
        Step::Escape,
        Step::Wait(3),
    ]
}

fn docked_right(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let dock = c
        .layout
        .panel_of(layout::Piece::Layouts)
        .and_then(|panel| c.layout.place(panel))
        .map(|place| place.dock);
    verdict(
        matches!(dock, Some(layout::Dock::Right)),
        format!("Layouts dock {dock:?}"),
    )
}

fn merged_with_layers(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let layouts = c.layout.panel_of(layout::Piece::Layouts);
    let layers = c.layout.panel_of(layout::Piece::Layers);
    let pieces = layouts
        .and_then(|panel| c.layout.place(panel))
        .map_or(0, |place| place.pieces.len());
    verdict(
        layouts.is_some() && layouts == layers,
        format!(
            "Layouts place {layouts:?}, Layers place {layers:?}; {pieces} pieces in that place"
        ),
    )
}

fn split_floats(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let properties = c.layout.panel_of(layout::Piece::Properties);
    let layers = c.layout.panel_of(layout::Piece::Layers);
    let dock = properties
        .and_then(|panel| c.layout.place(panel))
        .map(|place| place.dock);
    let floating = matches!(dock, Some(layout::Dock::Floating { .. }));
    verdict(
        properties.is_some() && properties != layers && floating,
        format!("Properties place {properties:?} (Layers place {layers:?}), dock {dock:?}"),
    )
}

fn split_clear(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let pulled = c
        .drawn_of(layout::Piece::Properties)
        .ok_or("Properties is not drawn")?;
    let source = c
        .drawn_of(layout::Piece::Layers)
        .ok_or("Layers is not drawn")?;
    let overlap = pulled.intersect(source);
    let (width, height) = (overlap.width().max(0.0), overlap.height().max(0.0));
    verdict(
        width == 0.0 || height == 0.0,
        format!(
            "Properties drawn at {pulled:?}, Layers drawn at {source:?}; overlap {width:.0} x {height:.0} points"
        ),
    )
}

fn note_width(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let width = c
        .drawn_of(layout::Piece::Properties)
        .ok_or("Properties is not drawn")?
        .width();
    run.numbers = vec![f64::from(width)];
    Ok(format!("Properties is {width:.1} points wide"))
}

fn wider_by_60(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let before = run.numbers.first().copied().ok_or("no width was noted")?;
    let now = f64::from(
        c.drawn_of(layout::Piece::Properties)
            .ok_or("Properties is not drawn")?
            .width(),
    );
    verdict(
        now - before > 40.0,
        format!(
            "width {before:.1} -> {now:.1} points, grew {:.1}",
            now - before
        ),
    )
}
