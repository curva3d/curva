//! `--check windows`: a window placed in a wall by the command, cut into it, and one undo.

use super::architecture::{WALL_VOLUME, built_volumes, frame_wall};
use super::*;

/// The opening the type's own window cuts from a 230 mm wall.
const OPENING: f64 = 1200.0 * 1350.0 * 230.0;

pub(super) fn windows() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Command("window"),
        Step::Command("2000,300"),
        Step::Do("frame the wall", frame_wall),
        Step::Wait(SETTLE),
        Step::Picture("window-in-wall.png"),
        Step::Check("W1 the window is cut into the wall", |c, _, _| {
            volume(c, WALL_VOLUME - OPENING)
        }),
        Step::Do("select the window", select_window),
        Step::Click(Spot::Tab(layout::Piece::Properties), false),
        Step::Wait(SETTLE),
        Step::Picture("window-properties.png"),
        Step::Command("undo"),
        Step::Check("W2 one undo takes the window out again", |c, _, _| {
            volume(c, WALL_VOLUME)
        }),
    ]
}

fn select_window(c: &mut Curva, _: &egui::Ui, _: &mut UiChecks) -> Result<String, String> {
    let id = c
        .doc
        .state()
        .objects
        .last()
        .map(|o| o.id)
        .ok_or("no window")?;
    c.doc.select(&[id]);
    Ok(format!("selected object {id}"))
}

fn volume(c: &Curva, wanted: f64) -> Result<String, String> {
    let volumes = built_volumes(c);
    let found = format!("volumes {volumes:.0?} against {wanted:.0}");
    if volumes.iter().any(|v| (v - wanted).abs() < 5e5) {
        Ok(found)
    } else {
        Err(found)
    }
}
