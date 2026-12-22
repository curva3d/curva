//! Layout files saved by earlier versions, read and brought up to date.

use super::{Align, Dock, Piece, Place};
use crate::ui_kit::{
    AIDS_WIDTH, BAR_HEIGHT, COMMAND_HEIGHT, COMMAND_WIDTH, DISPLAY_CORNER, DISPLAY_WIDTH,
    OLD_COMMAND_HEIGHT, OLD_COMMAND_WIDTH, OLD_DISPLAY_CORNER, OLD_SIDE_WIDTH, SIDE_WIDTH,
    STATUS_WIDTH,
};
use eframe::egui::vec2;
use serde::Deserialize;

#[derive(Deserialize)]
enum PanelId {
    CommandTabs,
    Side,
    CommandBar,
}

#[derive(Deserialize)]
struct OldPlace {
    panel: PanelId,
    dock: Dock,
    size: [f32; 2],
}

#[derive(Deserialize)]
pub struct Layout {
    places: Vec<OldPlace>,
}

impl Layout {
    /// The same arrangement in today's terms. The command bar keeps its place, and the
    /// agent connection, once part of it, takes its standard one.
    pub fn updated(self) -> super::Layout {
        let mut places: Vec<Place> = self
            .places
            .into_iter()
            .map(|old| {
                // A command bar along the bottom becomes today's compact, centred one.
                if matches!(old.panel, PanelId::CommandBar)
                    && old.dock == Dock::Bottom
                    && let Some(standard) = super::Layout::default()
                        .places
                        .into_iter()
                        .find(|p| p.pieces == [Piece::Command])
                {
                    return standard;
                }
                let pieces = match old.panel {
                    PanelId::CommandTabs => vec![Piece::CommandTabs],
                    PanelId::Side => vec![Piece::Layers, Piece::Properties],
                    PanelId::CommandBar => vec![Piece::Command],
                };
                Place::new(pieces, old.dock, Align::Fill, old.size)
            })
            .collect();
        if let Some(agent) = super::Layout::default()
            .places
            .into_iter()
            .find(|p| p.pieces == [Piece::Agent])
        {
            places.push(agent);
        }
        super::Layout {
            places,
            closed: Vec::new(),
            folds: super::Folds::default(),
            command_folded: false,
            command_lines: super::PAST_LINES,
            layer_table: super::Columns::default(),
        }
        .completed()
    }
}

impl super::Layout {
    /// A panel at a side was hidden alone, leaving a tab at the edge; now its side folds.
    fn fold_hidden_sides(&mut self) {
        for side in [Dock::Left, Dock::Right] {
            let mut hidden = false;
            for place in self.places.iter_mut().filter(|p| p.dock == side) {
                hidden |= std::mem::take(&mut place.hidden);
            }
            if hidden {
                *self = self.with_folded(side, true);
            }
        }
    }

    /// The arrangement with any piece it lacks (a piece newer than the file) given its standard
    /// place, or closed if it starts closed, as Settings does.
    #[must_use]
    pub fn completed(mut self) -> Self {
        let standard = Self::default();
        // The assistant stood where the drawing aids do now. Left there it goes behind its icon in
        // the top row; moved anywhere else it stays.
        let aids_known = self.panel_of(Piece::Aids).is_some() || self.closed.contains(&Piece::Aids);
        if !aids_known
            && let Some(corner) = self.places.iter_mut().find(|p| {
                p.pieces == [Piece::Agent] && p.dock == Dock::Bottom && p.align == Align::End
            })
        {
            corner.pieces = vec![Piece::Aids];
            corner.size = [AIDS_WIDTH, BAR_HEIGHT];
            self.closed.insert(0, Piece::Agent);
        }
        self.close_unmoved_display();
        self.fold_hidden_sides();
        for piece in Piece::ALL {
            let has = self.places.iter().any(|p| p.pieces.contains(&piece))
                || self.closed.contains(&piece);
            if has {
                continue;
            }
            match standard.places.iter().find(|p| p.pieces.contains(&piece)) {
                Some(place) => {
                    let place = Place {
                        pieces: vec![piece],
                        active: 0,
                        ..place.clone()
                    };
                    // The drawing aids' neighbour goes before them, as in the standard one.
                    let at = self
                        .places
                        .iter()
                        .position(|p| piece == Piece::Corner && p.pieces == [Piece::Aids]);
                    self.places.insert(at.unwrap_or(self.places.len()), place);
                }
                None => self.closed.push(piece),
            }
        }
        // A Display panel saved narrower than its names need opens wide enough for them (#470).
        for place in &mut self.places {
            if place.pieces == [Piece::Display] {
                place.size[0] = place.size[0].max(DISPLAY_WIDTH);
            }
            // A panel at the side column's old width, which dragging never gives (it settles on
            // whole gaps), was never resized: it opens at the new one (#488).
            if place.size[0] == OLD_SIDE_WIDTH {
                place.size[0] = SIDE_WIDTH;
            }
            // Likewise the command panel as 0.2.0 had it, with the snaps in it, and the Display
            // panel where it stood below the command tabs.
            if place.is_command_alone() && place.size[0] == OLD_COMMAND_WIDTH {
                place.size[0] = COMMAND_WIDTH;
                if place.size[1] == OLD_COMMAND_HEIGHT {
                    place.size[1] = COMMAND_HEIGHT;
                }
            }
            if place.pieces == [Piece::Status] {
                place.size = [STATUS_WIDTH, BAR_HEIGHT];
            }
            if let Dock::Floating { x, y } = &mut place.dock
                && vec2(*x, *y) == OLD_DISPLAY_CORNER
            {
                (*x, *y) = (DISPLAY_CORNER.x, DISPLAY_CORNER.y);
            }
        }
        self
    }

    /// Closes the Display panel where it started before the corner and the open views' tabs took
    /// over what it holds. Moved anywhere else it stays.
    fn close_unmoved_display(&mut self) {
        let corner_known =
            self.panel_of(Piece::Corner).is_some() || self.closed.contains(&Piece::Corner);
        if !corner_known {
            let starts = [OLD_DISPLAY_CORNER, DISPLAY_CORNER].map(|at| (at.x, at.y));
            let before = self.places.len();
            self.places.retain(|p| {
                let unmoved = matches!(p.dock, Dock::Floating { x, y } if starts.contains(&(x, y)));
                p.pieces != [Piece::Display] || !unmoved
            });
            if self.places.len() < before {
                self.closed.push(Piece::Display);
                self.closed
                    .sort_by_key(|piece| Piece::ALL.iter().position(|p| p == piece));
            }
        }
    }
}
