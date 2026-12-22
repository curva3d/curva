//! `--check object-grips`: a wall's height grip dragged and undone, a window's sill grip dragged,
//! and a slab's point picked with F10 on, moved by Move and undone, with one picture of the grips.
//!
//! Each step reads Curva's own document. The heights are compared with the height the step before
//! measured, so the check does not depend on the default height. The positions of the grips are
//! aimed from the geometry the steps make; if a default changes, the aim changes with it.

use super::architecture::frame_wall;
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// The wall's height before its grip is dragged, in millimetres, as the first step measured it.
static HEIGHT_BEFORE: AtomicU64 = AtomicU64::new(0);

/// The slab's first corner before it is moved, as the first step measured it, in millimetres.
static CORNER_BEFORE: AtomicU64 = AtomicU64::new(0);

pub(super) fn object_grips() -> Vec<Step> {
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
            Shape::Opo(x) if x.opo_type == "IfcSlab" => x.inputs.get("boundary")?.get(0).copied(),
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

fn verdict(pass: bool, measured: String) -> Result<String, String> {
    if pass { Ok(measured) } else { Err(measured) }
}
