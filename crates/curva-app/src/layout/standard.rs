//! Where every panel stands until the user moves it.

use super::*;

impl Default for Layout {
    /// The standard arrangement: command tabs across the top, Views and Layouts down the left,
    /// Layers and Properties down the right, and along the bottom the coordinates, the command
    /// line in the middle and the drawing aids.
    fn default() -> Self {
        Self {
            places: vec![
                Place::new(
                    vec![Piece::CommandTabs],
                    Dock::Top,
                    Align::Fill,
                    [0.0, COMMAND_TABS_HEIGHT],
                ),
                Place::new(
                    vec![Piece::Command],
                    Dock::Bottom,
                    Align::Centre,
                    [COMMAND_WIDTH, COMMAND_HEIGHT],
                ),
                // At the bottom left, level with the command line (owner, 23 November 2026), a
                // panel like any other (owner, 25 November 2026).
                Place::new(
                    vec![Piece::Status],
                    Dock::Bottom,
                    Align::Start,
                    [STATUS_WIDTH, BAR_HEIGHT],
                ),
                Place::new(
                    vec![Piece::Corner],
                    Dock::Bottom,
                    Align::End,
                    [CORNER_WIDTH, BAR_HEIGHT],
                ),
                Place::new(
                    vec![Piece::Aids],
                    Dock::Bottom,
                    Align::End,
                    [AIDS_WIDTH, BAR_HEIGHT],
                ),
                // What the model is looked at and drawn with (owner, 22 December 2026).
                Place::new(
                    vec![Piece::Views, Piece::Layouts],
                    Dock::Left,
                    Align::Fill,
                    [VIEWS_WIDTH, 0.0],
                ),
                Place::new(
                    vec![Piece::Properties, Piece::Layers],
                    Dock::Right,
                    Align::Fill,
                    [SIDE_WIDTH, 0.0],
                ),
            ],
            closed: PANELS
                .iter()
                .filter(|panel| matches!(panel.start, Start::Called(_)))
                .map(|panel| panel.piece)
                .collect(),
            layer_table: Columns::default(),
            folds: Folds::default(),
            command_folded: false,
            command_lines: PAST_LINES,
        }
    }
}
