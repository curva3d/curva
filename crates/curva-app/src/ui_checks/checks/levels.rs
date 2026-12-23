//! The Levels checks: the panel clicked and typed into, walls drawn on its levels, and what a
//! wall's Properties shows.

use super::*;

/// A level added by the panel's button, a second one above it, a wall on the ground floor that
/// reaches the first floor, and the first floor raised by typing its height.
pub(super) fn levels() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("levels"),
        Step::Wait(SETTLE),
        Step::Picture("levels-empty.png"),
        // Add ground floor, then Add level.
        Step::Click(Spot::Inside(layout::Piece::Levels, ADD_X, ADD_EMPTY), false),
        Step::Wait(12),
        Step::Click(
            Spot::Inside(layout::Piece::Levels, ADD_X, ADD_AFTER_ONE),
            false,
        ),
        Step::Wait(12),
        Step::Check(
            "L1 the buttons add the ground floor and a level 3 m up",
            two_levels,
        ),
        Step::Picture("levels-two.png"),
        // The ground floor (the second row) is made the current level by its dot.
        Step::Click(Spot::Inside(layout::Piece::Levels, RADIO, ROW_TWO), false),
        Step::Wait(12),
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Wait(12),
        Step::Check(
            "L2 a wall drawn on the ground floor reaches the first: 3 m",
            wall_3000,
        ),
        // The first floor's height is typed over.
        Step::Click(
            Spot::Inside(layout::Piece::Levels, HEIGHT_BOX, ROW_ONE),
            false,
        ),
        Step::Wait(4),
        Step::Type("4000"),
        Step::Enter,
        Step::Wait(12),
        Step::Check(
            "L3 raising the first floor stretches the wall to 4 m",
            wall_4000,
        ),
        Step::Picture("levels-raised.png"),
        Step::Command("selall"),
        Step::Wait(SETTLE),
        Step::Do("frame the wall", frame_wall),
        Step::Click(Spot::Tab(layout::Piece::Properties), false),
        Step::Wait(SETTLE),
        Step::Picture("levels-properties.png"),
        Step::Command("undo"),
        Step::Wait(12),
        Step::Check(
            "L4 one undo takes the floor and the wall back to 3 m",
            wall_3000,
        ),
    ]
}

/// Where the panel's controls are, as fractions of the panel (measured on the new look's layout,
/// main 2de01bc6: rows about 30 pt apart, the Add level button just below them).
const ADD_X: f32 = 0.08;
const ADD_EMPTY: f32 = 0.085;
const ADD_AFTER_ONE: f32 = 0.165;
const ROW_ONE: f32 = 0.093;
const ROW_TWO: f32 = 0.160;
const RADIO: f32 = 0.030;
const HEIGHT_BOX: f32 = 0.353;

fn two_levels(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let levels: Vec<(String, f64)> = c
        .doc
        .state()
        .levels
        .highest_first()
        .iter()
        .map(|l| (l.name.clone(), l.elevation))
        .collect();
    verdict(
        levels.len() == 2 && levels[0].1 == 3000.0 && levels[1].1 == 0.0,
        format!("levels {levels:?}"),
    )
}

fn wall_of(c: &Curva, height: f64) -> Result<String, String> {
    let volumes = built_volumes(c);
    let expected = WALL_VOLUME / 3000.0 * height;
    verdict(
        volumes.len() == 1 && (volumes[0] - expected).abs() < 5e5,
        format!("volumes {volumes:.0?} against {expected:.0}"),
    )
}

fn wall_3000(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    wall_of(c, 3000.0)
}

fn wall_4000(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    wall_of(c, 4000.0)
}
