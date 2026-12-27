//! The solid checks: fillets, the gumball, rectangles, extrusions and the snap targets they add.

use super::*;

// ---- Check 4d: FilletEdge's preview (docs/releasing.md item 4) ----

pub(super) const FILLET_BOX: f64 = 2000.0;
pub(super) const FILLET_RADIUS: f64 = 200.0;

/// FilletEdge on a 2000 mm box: an edge of its top face picked, Enter to finish the picks, then a
/// radius of 200 typed. The preview is the rounded solid, with one more face than the box's six and
/// less volume by the rounded corner, (1 - pi/4) r^2 L with L the edge's 2000 mm. Escape then leaves
/// the box as it was.
pub(super) fn fillet_edge() -> Vec<Step> {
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

pub(super) fn add_fillet_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let cube = Body::cuboid([0.0; 3], [FILLET_BOX; 3]).map_err(debug_text)?;
    let id = c.doc.add_body(cube);
    run.ids = vec![id];
    run.count = c.doc.state().objects.len();
    Ok(format!("box {id} of {FILLET_BOX} mm added"))
}

pub(super) fn frame_fillet_box(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let margin = 200.0;
    c.frame_all([-margin; 3], [FILLET_BOX + margin; 3]);
    Ok("view framed on the box".to_owned())
}

/// The preview FilletEdge shows for the picked edge and the typed radius: one body, with more faces
/// than the box and less volume by the rounded corner.
pub(super) fn fillet_preview(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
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
pub(super) fn fillet_box_kept(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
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
pub(super) const RECTANGLE_AREA: f64 = 2000.0 * 1000.0;

/// How far beyond a handle each drag goes, in points: clear of the handle, so it is a drag.
pub(super) const PULL: f32 = 120.0;

pub(super) fn gumball_check() -> Vec<Step> {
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
pub(super) fn rectangle() -> Result<Curve, String> {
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

pub(super) fn add_rectangle(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let id = c.doc.add(rectangle()?);
    c.doc.select(&[id]);
    run.ids = vec![id];
    Ok(format!("rectangle {id} added and selected"))
}

pub(super) fn frame_rectangle(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    c.frame_all([-500.0, -500.0, 0.0], [2500.0, 1500.0, 0.0]);
    Ok("view framed on the rectangle".to_owned())
}

/// Keeps the gumball's centre, as the presses use it, for the check that follows.
pub(super) fn note_centre(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let centre = c.gumball().ok_or("no gumball: nothing is selected")?.centre;
    run.numbers = centre.to_vec();
    Ok(format!("gumball centre {centre:?}"))
}

/// The centre `note_centre` kept.
pub(super) fn centre_noted(run: &UiChecks) -> Result<Point, String> {
    match run.numbers.as_slice() {
        [x, y, z] => Ok([*x, *y, *z]),
        _ => Err("no gumball centre was noted".to_owned()),
    }
}

/// The X arrow moves the selection along X: its centre changes in X and in no other direction.
pub(super) fn moved_along_x(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let before = centre_noted(run)?;
    let now = c.gumball().ok_or("no gumball")?.centre;
    let moved = [now[0] - before[0], now[1] - before[1], now[2] - before[2]];
    verdict(
        moved[0] > 1.0 && moved[1].abs() < 1e-6 && moved[2].abs() < 1e-6,
        format!("centre {before:?} -> {now:?}, moved {moved:?}"),
    )
}

pub(super) fn note_solids(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    run.count = solids_of(c).len();
    Ok(format!("{} solids before the extrude", run.count))
}

/// The solids in the document, in the order they were made: the volume, height and lowest z of each.
pub(super) fn solids_of(c: &Curva) -> Vec<(f64, f64, f64)> {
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
pub(super) fn extruded_solid(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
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

pub(super) fn add_snap_target(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let line = Curve::line([5000.0, 200.0, 0.0], [5000.0, 800.0, 0.0]).map_err(debug_text)?;
    let _line = c.doc.add(line);
    let id = c.doc.add(rectangle()?);
    c.doc.select(&[id]);
    run.ids = vec![id];
    Ok(format!("line at x 5000 added; rectangle {id} selected"))
}

pub(super) fn frame_snap_target(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    c.frame_all([-500.0, -500.0, 0.0], [5500.0, 1500.0, 0.0]);
    Ok("view framed on the rectangle and the line".to_owned())
}

/// Dropped on a line's end at x 5000, the X arrow lines the selection's centre up with that point along X.
pub(super) fn snapped_to_x(
    c: &mut Curva,
    _ui: &egui::Ui,
    run: &mut UiChecks,
) -> Result<String, String> {
    let before = centre_noted(run)?;
    let now = c.gumball().ok_or("no gumball")?.centre;
    verdict(
        (now[0] - 5000.0).abs() < 1e-3
            && (now[1] - before[1]).abs() < 1e-6
            && (now[2] - before[2]).abs() < 1e-6,
        format!("centre {before:?} -> {now:?}; the snapped end is at x 5000"),
    )
}

/// A 5 m box added to the model and left as the start view shows it, not framed: the picture
/// shows whether a model of that size sits inside the view Curva opens with.
pub(super) fn start_box() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Do("add a 5000 mm box", add_start_box),
        Step::Wait(SETTLE),
        Step::Picture("start-box-5m.png"),
    ]
}

fn add_start_box(c: &mut Curva, _ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    let cube = Body::cuboid([-2500.0; 3], [5000.0; 3]).map_err(debug_text)?;
    let id = c.doc.add_body(cube);
    run.ids = vec![id];
    run.count = c.doc.state().objects.len();
    Ok(format!("box {id} of 5000 mm added, not framed"))
}

/// Two boxes made from the keyboard, unioned as a live boolean, the union moved, then saved and
/// opened again: the start-up, union, move and save path of the window, in one run.
pub(super) fn live_boolean() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Type("box"),
        Step::Enter,
        Step::Type("0,0,0"),
        Step::Enter,
        Step::Type("2000,2000,0"),
        Step::Enter,
        Step::Type("2000"),
        Step::Enter,
        Step::Type("box"),
        Step::Enter,
        Step::Type("1000,1000,0"),
        Step::Enter,
        Step::Type("3000,3000,0"),
        Step::Enter,
        Step::Type("2000"),
        Step::Enter,
        Step::Wait(6),
        Step::Do("select both boxes", select_both_boxes),
        Step::Type("booleanunion"),
        Step::Enter,
        Step::Wait(10),
        Step::Do("one live union, its two inputs hidden", one_live_union),
        Step::Do("select the union", select_the_union),
        Step::Type("move"),
        Step::Enter,
        Step::Type("0,0,0"),
        Step::Enter,
        Step::Type("500,0,0"),
        Step::Enter,
        Step::Wait(10),
        Step::Do("the union is still live after the move", one_live_union),
        Step::Escape,
        Step::Wait(4),
        Step::Do("after Escape, the union is still live", one_live_union),
        Step::Do("save and open again", save_and_reopen),
        Step::Wait(SETTLE),
        Step::Picture("live-boolean.png"),
    ]
}

fn live_objects(c: &Curva) -> Vec<u64> {
    c.doc
        .state()
        .objects
        .iter()
        .filter(|o| o.live.is_some())
        .map(|o| o.id)
        .collect()
}

pub(super) fn select_both_boxes(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let ids: Vec<u64> = c
        .doc
        .state()
        .objects
        .iter()
        .rev()
        .take(2)
        .map(|o| o.id)
        .collect();
    if ids.len() != 2 {
        return Err(format!("expected two boxes, found {}", ids.len()));
    }
    c.doc.select(&ids);
    Ok("two boxes selected".to_owned())
}

pub(super) fn one_live_union(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let live = live_objects(c);
    let hidden = c.doc.state().objects.iter().filter(|o| o.hidden).count();
    if live.len() != 1 || hidden != 2 {
        return Err(format!(
            "expected one live union and two hidden inputs, found {} and {}",
            live.len(),
            hidden
        ));
    }
    Ok("one live union, two inputs hidden".to_owned())
}

/// Selects the oldest object (the first input box) by id, without a click in the overlap.
pub(super) fn select_first_input(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let first = c.doc.state().objects.iter().map(|o| o.id).min();
    let Some(id) = first else {
        return Err("no object to select".to_owned());
    };
    c.doc.select(&[id]);
    Ok(format!("selected input {id}"))
}

/// After a drag of an input, the union is still one live object (its inputs may show).
pub(super) fn live_union_still_one(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let live = live_objects(c);
    if live.len() != 1 {
        return Err(format!("expected one live union, found {}", live.len()));
    }
    Ok("one live union after the drag".to_owned())
}

pub(super) fn select_the_union(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let live = live_objects(c);
    let Some(&result) = live.first() else {
        return Err("no live union to select".to_owned());
    };
    c.doc.select(&[result]);
    Ok("union selected".to_owned())
}

pub(super) fn save_and_reopen(
    c: &mut Curva,
    _ui: &egui::Ui,
    _run: &mut UiChecks,
) -> Result<String, String> {
    let path = std::env::temp_dir().join("curva-live-boolean-check.curva");
    c.doc.save(&path).map_err(|e| format!("save failed: {e}"))?;
    let reopened =
        curva_document::Document::open(&path).map_err(|e| format!("open failed: {e}"))?;
    let _ = std::fs::remove_file(&path);
    let live = reopened
        .state()
        .objects
        .iter()
        .filter(|o| o.live.is_some())
        .count();
    if live != 1 {
        return Err(format!(
            "expected one live union after reopening, found {live}"
        ));
    }
    Ok("saved and opened: the union is still live".to_owned())
}

/// A live union with its inputs shown (EditBoolean), then one input dragged with the button held:
/// the picture is taken while it is held, then the button is released.
pub(super) fn live_drag() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Type("box"),
        Step::Enter,
        Step::Type("0,0,0"),
        Step::Enter,
        Step::Type("2000,2000,0"),
        Step::Enter,
        Step::Type("2000"),
        Step::Enter,
        Step::Type("box"),
        Step::Enter,
        Step::Type("1000,1000,0"),
        Step::Enter,
        Step::Type("3000,3000,0"),
        Step::Enter,
        Step::Type("2000"),
        Step::Enter,
        Step::Wait(6),
        Step::Do("select both boxes", select_both_boxes),
        Step::Type("booleanunion"),
        Step::Enter,
        Step::Wait(10),
        Step::Do("one live union", one_live_union),
        Step::Do("select the union", select_the_union),
        Step::Type("editboolean"),
        Step::Enter,
        Step::Wait(10),
        Step::Do("select the first input by id", select_first_input),
        Step::Wait(6),
        Step::Do("note the first input", note_solids),
        Step::Press(
            Spot::Handle(Handle::Move(0)),
            egui::PointerButton::Primary,
            egui::Modifiers::NONE,
        ),
        Step::Move(Spot::Outward(Handle::Move(0), PULL)),
        Step::Wait(6),
        Step::Picture("live-drag-held.png"),
        Step::Release(egui::PointerButton::Primary, egui::Modifiers::NONE),
        Step::Wait(SETTLE),
        Step::Do(
            "after the release, still one live union",
            live_union_still_one,
        ),
        Step::Picture("live-drag-released.png"),
    ]
}
