//! Where a panel opens when the standard arrangement has no place for it.

use super::{
    DIALOG_ABOVE, DISPLAY_CORNER, Dock, FLOATING_GAP, FLOATING_STANDARD, GAP, Layout, Piece,
    TOP_BAR_HEIGHT,
};
use crate::panels::list::{Opening, Start};
use crate::ui_kit::{OPENING_LEAST, VIEW_TABS_GAP, VIEW_TABS_HEIGHT};
use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

impl Layout {
    /// Where `piece` opens in `window`, and its size, as the list of panels says: a dialog in the
    /// middle, and a panel to work with in the room that the docked panels leave, so it covers
    /// none of them. Its place is kept from below the top bar, where the panels are laid out.
    pub(super) fn opening_place(&self, piece: Piece, window: Rect) -> (Pos2, Vec2) {
        let opening = match piece.entry().start {
            Start::Called(opening) => opening,
            Start::Placed => Opening::Middle(FLOATING_STANDARD),
        };
        let room = self.room(window);
        let fits = |size: Vec2| size.min(room.size()).max(vec2(0.0, OPENING_LEAST));
        match opening {
            Opening::Middle(size) => {
                let spare = window.size() - size;
                let corner = pos2(spare.x / 2.0, spare.y * DIALOG_ABOVE - GAP - TOP_BAR_HEIGHT);
                let all = Rect::from_min_size(Pos2::ZERO, window.size());
                (self.beside(corner.max(Pos2::ZERO), size, all), size)
            }
            Opening::Small(size) => {
                let size = Vec2::from(size);
                (self.beside(DISPLAY_CORNER.to_pos2(), size, room), size)
            }
            Opening::UnderBar(size) => {
                let size = fits(size);
                (self.beside(room.min, size, room), size)
            }
            Opening::Column(width) => {
                let size = fits(vec2(width, room.height()));
                let corner = pos2((room.max.x - size.x).max(room.min.x), room.min.y);
                (self.beside(corner, size, room), size)
            }
        }
    }

    /// What the docked panels and the open views' tabs leave free, from the top left of where
    /// the panels are laid out.
    fn room(&self, window: Rect) -> Rect {
        let below = window.with_min_y(window.min.y + GAP + TOP_BAR_HEIGHT);
        let (_, free) = self.arrange(below);
        let mut room = free.translate(-below.min.to_vec2());
        room.max.y = (room.max.y - VIEW_TABS_HEIGHT - VIEW_TABS_GAP).max(room.min.y);
        room
    }

    /// Where a new floating panel of `size` goes: at `corner` if no floating panel is there,
    /// otherwise beside the one it would cover, to its right if that fits in `room`, else to its
    /// left (#482: a panel opened from Settings landed on top of it).
    fn beside(&self, corner: Pos2, size: Vec2, room: Rect) -> Pos2 {
        let wanted = Rect::from_min_size(corner, size);
        let covered = self.places.iter().find_map(|place| match place.dock {
            Dock::Floating { x, y } => {
                let rect = Rect::from_min_size(pos2(x, y), Vec2::from(place.size));
                rect.intersects(wanted).then_some(rect)
            }
            _ => None,
        });
        let Some(other) = covered else {
            return corner;
        };
        let right = other.max.x + FLOATING_GAP;
        let left = other.min.x - FLOATING_GAP - size.x;
        let x = if right + size.x <= room.max.x {
            right
        } else if left >= room.min.x {
            left
        } else if room.max.x - other.max.x >= other.min.x - room.min.x {
            // No room either side: against the edge with more room, overlapping as little as it
            // can.
            (room.max.x - size.x).max(room.min.x)
        } else {
            room.min.x
        };
        pos2(x, corner.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::list::PANELS;

    /// A panel to work with covers no other in the smallest window, nor in a large one; only
    /// Settings and Print, which are dialogs, open over the others.
    #[test]
    fn a_panel_to_work_with_opens_clear_of_the_others() {
        for size in [vec2(1280.0, 680.0), vec2(1920.0, 1080.0)] {
            let window = Rect::from_min_size(Pos2::ZERO, size);
            for panel in PANELS {
                let dialog = matches!(panel.start, Start::Called(Opening::Middle(_)));
                let expected = [Piece::Settings, Piece::Print].contains(&panel.piece);
                assert_eq!(dialog, expected, "{:?}", panel.piece);
                if dialog || panel.start == Start::Placed {
                    continue;
                }
                let layout = Layout::default().restored(panel.piece, window);
                let (placed, _) = layout.arrange(window.with_min_y(GAP + TOP_BAR_HEIGHT));
                let rect = |piece| placed.iter().find(|(p, _)| *p == piece).unwrap().1;
                let opened = rect(panel.piece).shrink(0.1);
                for (other, at) in &placed {
                    let covers = *other != panel.piece && at.intersects(opened);
                    assert!(
                        !covers,
                        "{:?} {opened:?} over {other:?} {at:?}",
                        panel.piece
                    );
                }
            }
        }
    }
}
