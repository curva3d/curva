//! `--check object-grips`: a wall's height grip dragged and undone, a window's sill grip dragged,
//! and a slab's point picked with F10 on, moved by Move and undone, with one picture of the grips.
//!
//! Each step reads Curva's own document. The heights are compared with the height the step before
//! measured, so the check does not depend on the default height. The positions of the grips are
//! aimed from the geometry the steps make; if a default changes, the aim changes with it.

use super::architecture::frame_wall;
use super::*;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::opo::{Host, OpoObject};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};

/// The wall's height before its grip is dragged, in millimetres, as the first step measured it.
static HEIGHT_BEFORE: AtomicU64 = AtomicU64::new(0);

/// The slab's first corner before it is moved, as the first step measured it, in millimetres.
static CORNER_BEFORE: AtomicU64 = AtomicU64::new(0);

pub(super) fn object_grips() -> Vec<Step> {
    let mut steps = wall_grip_steps();
    steps.extend(slab_grip_steps());
    steps.extend(opening_grip_steps());
    steps
}

/// The wall: its height grip raised and undone.
fn wall_grip_steps() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Do("select the wall", select_wall),
        Step::Do("measure the wall's height", measure_height),
        // The top grip sits at the middle of the top, and is dragged 500 mm up.
        Step::Drag(
            Spot::Model(VIEW, [2500.0, 0.0, 2700.0]),
            Spot::Model(VIEW, [2500.0, 0.0, 3200.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check("O1 the height grip raised the wall", |c, _, _| {
            let before = HEIGHT_BEFORE.load(Ordering::Relaxed) as f64;
            let now = wall_height(c).ok_or("no wall")?;
            let found = format!("height {before:.0} before, {now:.0} now");
            verdict(now > before + 100.0, found)
        }),
        Step::Picture("object-grips-wall.png"),
        Step::Command("undo"),
        Step::Check("O2 one undo puts the wall's height back", |c, _, _| {
            let before = HEIGHT_BEFORE.load(Ordering::Relaxed) as f64;
            let now = wall_height(c).ok_or("no wall")?;
            verdict(
                (now - before).abs() < 1.0,
                format!("height {before:.0} before, {now:.0} after undo"),
            )
        }),
    ]
}

/// The slab: a corner picked with PointsOn, moved and undone.
fn slab_grip_steps() -> Vec<Step> {
    vec![
        Step::Command("slab"),
        Step::Command("8000,0"),
        Step::Command("10000,0"),
        Step::Command("10000,3000"),
        Step::Command("8000,3000"),
        Step::Command(""),
        Step::Do("frame the slab", super::slabs::frame_slab),
        Step::Wait(SETTLE),
        Step::Do("measure the slab's first corner", measure_corner),
        Step::Command("pointson"),
        Step::Click(Spot::Model(VIEW, [8000.0, 0.0, 0.0]), false),
        Step::Picture("object-grips-slab.png"),
        Step::Command("move"),
        Step::Command("8000,0"),
        Step::Command("8000,1000"),
        Step::Wait(SETTLE),
        Step::Check("O3 Move carries the picked corner by 1000 mm", |c, _, _| {
            let before = CORNER_BEFORE.load(Ordering::Relaxed) as f64;
            let now = slab_corner(c).ok_or("no slab")?;
            verdict(
                (now - before - 1000.0).abs() < 1.0,
                format!("corner y {before:.0} before, {now:.0} now"),
            )
        }),
        Step::Command("undo"),
        Step::Check("O4 one undo puts the corner back", |c, _, _| {
            let before = CORNER_BEFORE.load(Ordering::Relaxed) as f64;
            let now = slab_corner(c).ok_or("no slab")?;
            verdict(
                (now - before).abs() < 1.0,
                format!("corner y {before:.0} before, {now:.0} after undo"),
            )
        }),
    ]
}

/// The window and the doors: the sill, the door stop, and Escape during Move.
fn opening_grip_steps() -> Vec<Step> {
    vec![
        Step::Do("place a window and two doors in the wall", place_openings),
        Step::Wait(SETTLE),
        Step::Do("select the window", select_window),
        // The sill grip is on the window's centre line at its sill (900 mm), and is raised 200 mm.
        Step::Drag(
            Spot::Model(VIEW, [1600.0, 0.0, 900.0]),
            Spot::Model(VIEW, [1600.0, 0.0, 1100.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check(
            "W1 the sill grip raised the sill and kept the head",
            |c, _, _| {
                let (sill, head) = window_sill_head(c).ok_or("no window")?;
                verdict(
                    (sill - 1100.0).abs() < 1.0 && (head - 2250.0).abs() < 1.0,
                    format!("sill {sill:.0}, head {head:.0} (wanted 1100 and 2250)"),
                )
            },
        ),
        Step::Command("undo"),
        Step::Check("W2 one undo puts the sill back", |c, _, _| {
            let (sill, head) = window_sill_head(c).ok_or("no window")?;
            verdict(
                (sill - 900.0).abs() < 1.0 && (head - 2250.0).abs() < 1.0,
                format!("sill {sill:.0}, head {head:.0} (wanted 900 and 2250)"),
            )
        }),
        Step::Do("select the first door", select_door),
        // The door's base grip at its middle is at 950 mm; the next door starts at 2500 mm, so the
        // door stops with its right edge at it: its left edge at 1600 mm.
        Step::Drag(
            Spot::Model(VIEW, [950.0, 0.0, 0.0]),
            Spot::Model(VIEW, [2400.0, 0.0, 0.0]),
            egui::PointerButton::Primary,
        ),
        Step::Wait(SETTLE),
        Step::Check("D1 the door stops at the next door", |c, _, _| {
            let at = door_distance(c).ok_or("no door")?;
            verdict(
                (at - 1600.0).abs() < 1.0,
                format!("door starts at {at:.0} (wanted 1600)"),
            )
        }),
        Step::Command("undo"),
        Step::Check("D2 one undo puts the door back", |c, _, _| {
            let at = door_distance(c).ok_or("no door")?;
            verdict(
                (at - 500.0).abs() < 1.0,
                format!("door starts at {at:.0} (wanted 500)"),
            )
        }),
        Step::Do("select the slab", select_slab),
        Step::Command("move"),
        Step::Command("8000,0"),
        Step::Escape,
        Step::Wait(SETTLE),
        Step::Check(
            "E1 Escape during Move leaves the corner where it was",
            |c, _, _| {
                let before = CORNER_BEFORE.load(Ordering::Relaxed) as f64;
                let now = slab_corner(c).ok_or("no slab")?;
                verdict(
                    (now - before).abs() < 1.0,
                    format!("corner y {before:.0} before, {now:.0} after Escape"),
                )
            },
        ),
    ]
}

/// The wall the check drew, and nothing else: the first wall in the document.
fn wall_id(c: &Curva) -> Option<u64> {
    c.doc
        .state()
        .objects
        .iter()
        .find(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == "IfcWall"))
        .map(|o| o.id)
}

/// The wall's height in millimetres, from its own value.
fn wall_height(c: &Curva) -> Option<f64> {
    let id = wall_id(c)?;
    c.doc
        .opo_object(id)?
        .values
        .get("unconnected_height")?
        .as_f64()
        .map(|m| m * 1000.0)
}

/// The slab's first corner's y, in millimetres.
fn slab_corner(c: &Curva) -> Option<f64> {
    c.doc
        .state()
        .objects
        .iter()
        .find_map(|o| match &o.shape {
            Shape::Opo(x) if x.opo_type == "IfcSlab" => x.inputs.get("boundary")?.first().copied(),
            _ => None,
        })
        .map(|p| p[1])
}

fn select_wall(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let id = wall_id(c).ok_or("no wall")?;
    c.doc.select(&[id]);
    Ok(format!("selected wall {id}"))
}

fn measure_height(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let height = wall_height(c).ok_or("no wall")?;
    HEIGHT_BEFORE.store(height.round() as u64, Ordering::Relaxed);
    Ok(format!("height {height:.0} mm"))
}

fn measure_corner(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let y = slab_corner(c).ok_or("no slab")?;
    CORNER_BEFORE.store(y.round() as u64, Ordering::Relaxed);
    Ok(format!("corner y {y:.0} mm"))
}

/// The window the check placed, and the two doors, by id.
static WINDOW_ID: AtomicU64 = AtomicU64::new(0);
static DOOR_ID: AtomicU64 = AtomicU64::new(0);

/// Places a window at 1000 mm and a door at 500 mm and another at 2500 mm, in the check's wall, with
/// values the check sets itself, so the grips can be aimed from them.
fn place_openings(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let wall = wall_id(c).ok_or("no wall")?;
    let window = place(
        c,
        WINDOW_TYPE,
        wall,
        1000.0,
        &[("width", 1.2), ("height", 1.35), ("sill_height", 0.9)],
    );
    let door = place(
        c,
        DOOR_TYPE,
        wall,
        500.0,
        &[("nominal_width", 0.9), ("nominal_height", 2.1)],
    );
    place(
        c,
        DOOR_TYPE,
        wall,
        2500.0,
        &[("nominal_width", 0.9), ("nominal_height", 2.1)],
    );
    c.doc.refresh_history();
    WINDOW_ID.store(window, Ordering::Relaxed);
    DOOR_ID.store(door, Ordering::Relaxed);
    Ok(format!("window {window}, first door {door}"))
}

/// Adds an opening in a wall at `distance` mm, with its values in metres.
fn place(c: &mut Curva, opo_type: &str, wall: u64, distance: f64, values: &[(&str, f64)]) -> u64 {
    let mut object = OpoObject::new(opo_type);
    for (key, metres) in values {
        object.values.insert((*key).to_owned(), json!(metres));
    }
    object.host = Some(Host {
        wall,
        distance,
        hinge_flipped: false,
        swing_flipped: false,
        at: None,
    });
    c.doc.add_opo(object)
}

fn select_window(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let id = WINDOW_ID.load(Ordering::Relaxed);
    c.doc.select(&[id]);
    Ok(format!("selected window {id}"))
}

fn select_door(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let id = DOOR_ID.load(Ordering::Relaxed);
    c.doc.select(&[id]);
    Ok(format!("selected door {id}"))
}

fn select_slab(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let id = c
        .doc
        .state()
        .objects
        .iter()
        .find(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == "IfcSlab"))
        .map(|o| o.id)
        .ok_or("no slab")?;
    c.doc.select(&[id]);
    Ok(format!("selected slab {id}"))
}

/// The window's sill and head, in millimetres.
fn window_sill_head(c: &Curva) -> Option<(f64, f64)> {
    let values = &c.doc.opo_object(WINDOW_ID.load(Ordering::Relaxed))?.values;
    let sill = values.get("sill_height")?.as_f64()? * 1000.0;
    let height = values.get("height")?.as_f64()? * 1000.0;
    Some((sill, sill + height))
}

/// Where the first door starts along the wall, in millimetres.
fn door_distance(c: &Curva) -> Option<f64> {
    c.doc
        .opo_object(DOOR_ID.load(Ordering::Relaxed))?
        .host
        .map(|h| h.distance)
}

fn verdict(pass: bool, measured: String) -> Result<String, String> {
    if pass { Ok(measured) } else { Err(measured) }
}
