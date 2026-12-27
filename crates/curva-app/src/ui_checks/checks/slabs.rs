//! `--check slabs`: a slab drawn by its corners, its grips and Properties, and one undo.

use super::architecture::built_volumes;
use super::*;

/// A 6 m by 4 m slab of the type's 290 mm.
const SLAB_VOLUME: f64 = 6000.0 * 4000.0 * 290.0;

pub(super) fn slabs() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("slab"),
        Step::Command("0,0"),
        Step::Command("6000,0"),
        Step::Command("6000,4000"),
        Step::Command("0,4000"),
        // The first Enter closes the slab and asks for the next one; the second ends the command.
        Step::Command(""),
        Step::Command(""),
        Step::Do("frame the slab", frame_slab),
        Step::Wait(SETTLE),
        Step::Check("S1 the corners make a slab of three layers", |c, _, _| {
            let volumes = built_volumes(c);
            let total: f64 = volumes.iter().sum();
            let found = format!("volumes {volumes:.0?} against {SLAB_VOLUME:.0}");
            if volumes.len() == 3 && (total - SLAB_VOLUME).abs() < 5e5 {
                Ok(found)
            } else {
                Err(found)
            }
        }),
        Step::Do("select the slab", select_slab),
        Step::Click(Spot::Tab(layout::Piece::Properties), false),
        Step::Wait(SETTLE),
        Step::Picture("slab-selected.png"),
        Step::Command("undo"),
        Step::Check("S2 one undo takes the slab away", |c, _, _| {
            let volumes = built_volumes(c);
            let found = format!("volumes {volumes:.0?}");
            if volumes.is_empty() {
                Ok(found)
            } else {
                Err(found)
            }
        }),
    ]
}

fn frame_slab(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    c.frame_all([-1000.0, -1000.0, -500.0], [7000.0, 5000.0, 500.0]);
    Ok("view framed on the slab".to_owned())
}

fn select_slab(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let id = c
        .doc
        .state()
        .objects
        .last()
        .map(|o| o.id)
        .ok_or("no slab")?;
    c.doc.select(&[id]);
    Ok(format!("selected object {id}"))
}

/// `--check grip-pictures`: the slab check's slab, selected, with its grips shown, for the pull
/// request's picture of a slab's grips.
pub(super) fn grip_pictures() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("slab"),
        Step::Command("0,0"),
        Step::Command("6000,0"),
        Step::Command("6000,4000"),
        Step::Command("0,4000"),
        Step::Command(""),
        Step::Command(""),
        Step::Do("frame the slab", frame_slab),
        Step::Wait(SETTLE),
        Step::Check("G1 the slab is built", |c, _, _| {
            let volumes = built_volumes(c);
            let found = format!("volumes {volumes:.0?}");
            if volumes.len() == 3 {
                Ok(found)
            } else {
                Err(found)
            }
        }),
        Step::Do("select the slab", select_slab),
        Step::Wait(SETTLE),
        Step::Picture("grips-slab.png"),
        Step::Command("wall"),
        Step::Command("0,-3000"),
        Step::Command("6000,-3000"),
        Step::Command(""),
        Step::Wait(SETTLE),
        Step::Do("select the wall, the last object drawn", select_slab),
        Step::Wait(SETTLE),
        Step::Picture("grips-wall.png"),
    ]
}
