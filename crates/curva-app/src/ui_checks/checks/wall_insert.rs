//! The wall insert panel check: starts the wall command, places its first point, and saves a
//! picture with the command's options panel beside the view.

use super::*;

/// Starts Wall, places its first point, and saves the picture with the options panel beside it.
pub(super) fn wall_insert() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Type("Wall"),
        Step::Enter,
        Step::Wait(4),
        Step::Click(Spot::Pane(VIEW, 0.40, 0.50), false),
        Step::Wait(2),
        Step::Picture("wall-insert.png"),
        Step::Click(Spot::Pane(VIEW, 0.55, 0.50), false),
        Step::Wait(2),
        Step::Picture("wall-insert-preview.png"),
    ]
}
