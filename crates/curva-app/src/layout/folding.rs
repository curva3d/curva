//! Sides folded to icons (spec `ui-frame.md`, step 8): the panels docked to a folded side go
//! away and leave a strip with an icon for each of their tabs, which opens its panel beside it.

use super::*;
use crate::ui_kit::{SIDE_STRIP, side_strip_height};

/// Whether one side is folded, and the panel opened from its strip for now, which is not saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Fold {
    folded: bool,
    #[serde(skip)]
    opened: Option<PanelId>,
}

/// The two sides, each folded or not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folds {
    left: Fold,
    right: Fold,
}

impl Folds {
    fn of(&self, side: Dock) -> Fold {
        match side {
            Dock::Left => self.left,
            Dock::Right => self.right,
            _ => Fold::default(),
        }
    }

    fn at(&mut self, side: Dock) -> Option<&mut Fold> {
        match side {
            Dock::Left => Some(&mut self.left),
            Dock::Right => Some(&mut self.right),
            _ => None,
        }
    }
}

impl Layout {
    /// The panels docked to `side`, outermost first.
    pub fn on_side(&self, side: Dock) -> impl Iterator<Item = &Place> {
        self.places.iter().filter(move |place| place.dock == side)
    }

    /// Whether `side` is folded to a strip of icons; never when no panel is there.
    #[must_use]
    pub fn is_folded(&self, side: Dock) -> bool {
        self.folds.of(side).folded && self.on_side(side).next().is_some()
    }

    /// Whether `place` is behind its icon, on a folded side and not opened from there.
    #[must_use]
    pub fn is_tucked(&self, place: &Place) -> bool {
        self.is_folded(place.dock) && self.folds.of(place.dock).opened != Some(place.id())
    }

    /// Whether the panel of `piece` is opened from the strip of its folded side.
    #[must_use]
    pub fn is_out_of_strip(&self, piece: Piece) -> bool {
        let place = self.places.iter().find(|p| p.pieces.contains(&piece));
        place.is_some_and(|place| self.is_folded(place.dock) && !self.is_tucked(place))
    }

    /// The arrangement with `side` folded to its icons, or whole again.
    #[must_use]
    pub fn with_folded(&self, side: Dock, folded: bool) -> Self {
        let mut layout = self.clone();
        if let Some(fold) = layout.folds.at(side) {
            *fold = Fold {
                folded,
                opened: None,
            };
        }
        layout
    }

    /// The arrangement with `piece` showing beside the strip of the folded side it is on, and any
    /// other panel opened from there back behind its icon.
    #[must_use]
    pub fn with_opened(&self, piece: Piece) -> Self {
        let mut layout = self.clone();
        let Some(place) = layout.places.iter_mut().find(|p| p.pieces.contains(&piece)) else {
            return layout;
        };
        place.active = place.pieces.iter().position(|p| *p == piece).unwrap_or(0);
        let (side, panel) = (place.dock, place.id());
        if let Some(fold) = layout.folds.at(side) {
            fold.opened = Some(panel);
        }
        layout
    }

    /// The arrangement after a click on the icon of `piece` in a folded side's strip: opened, or
    /// put back if it is the one showing.
    #[must_use]
    pub fn with_icon_clicked(&self, piece: Piece) -> Self {
        let place = self.places.iter().find(|p| p.pieces.contains(&piece));
        let Some(place) = place.filter(|place| !self.is_tucked(place) && place.showing() == piece)
        else {
            return self.with_opened(piece);
        };
        self.with_folded(place.dock, true)
    }

    /// Which side `panel`, drawn at `rect`, goes to as icons: the one it is docked to, or for a
    /// floating one the nearer. None for a panel along the top or bottom.
    #[must_use]
    pub fn tucks_to(&self, panel: PanelId, rect: Rect, window: Rect) -> Option<Dock> {
        match self.place(panel)?.dock {
            side @ (Dock::Left | Dock::Right) => Some(side),
            Dock::Floating { .. } if rect.center().x < window.center().x => Some(Dock::Left),
            Dock::Floating { .. } => Some(Dock::Right),
            Dock::Top | Dock::Bottom => None,
        }
    }

    /// The arrangement with `panel` as an icon on `side`, with the others there. One opened from
    /// its icon just goes back to it.
    #[must_use]
    pub fn tucked(&self, panel: PanelId, side: Dock) -> Self {
        let layout = if self.place(panel).is_some_and(|place| place.dock == side) {
            self.clone()
        } else {
            self.moved(panel, side, Vec2::ZERO)
        };
        layout.with_folded(side, true)
    }

    /// Where the strip of a folded `side` stands: against the edge, under the panels along the
    /// top.
    #[must_use]
    pub fn strip_rect(&self, side: Dock, window: Rect) -> Rect {
        let inner = window.shrink(GAP);
        let icons = self.on_side(side).map(|place| place.pieces.len()).sum();
        let left = if side == Dock::Left {
            inner.min.x
        } else {
            inner.max.x - SIDE_STRIP
        };
        let across = left..=left + SIDE_STRIP;
        let (placed, _) = self.arrange(window);
        let above = placed.iter().filter(|(panel, rect)| {
            let place = self.place(*panel);
            place.is_some_and(|place| place.dock == Dock::Top && !place.hidden)
                && rect.max.x > *across.start()
                && rect.min.x < *across.end()
        });
        let top = above.map(|(_, rect)| rect.max.y + GAP);
        Rect::from_min_size(
            pos2(left, top.fold(inner.min.y, f32::max)),
            vec2(SIDE_STRIP, side_strip_height(icons)),
        )
    }

    /// The arrangement with only the command line, the drawing aids and the corner showing, for
    /// the model with the panels out of the way.
    #[must_use]
    pub fn bare(&self) -> Self {
        let mut layout = self.clone();
        layout.folds = Folds::default();
        for place in &mut layout.places {
            let kept = [Piece::Command, Piece::Aids, Piece::Corner];
            place.hidden |= !place.pieces.iter().any(|piece| kept.contains(piece));
        }
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))
    }

    fn rect_of(layout: &Layout, piece: Piece) -> Rect {
        let (placed, _) = layout.arrange(window());
        placed.iter().find(|(p, _)| *p == piece).unwrap().1
    }

    #[test]
    fn a_folded_side_leaves_a_strip_and_gives_its_room_away() {
        let layout = Layout::default();
        let folded = layout.with_folded(Dock::Right, true);
        let free = folded.arrange(window()).1;
        let strip = folded.strip_rect(Dock::Right, window());
        assert_eq!(strip.max.x, 1600.0 - GAP);
        assert_eq!(free.max.x, strip.min.x - GAP);
        assert_eq!(strip.min.y, rect_of(&layout, Piece::Layers).min.y);
        assert!(!folded.is_in_view(Piece::Layers));
        assert_eq!(folded.with_folded(Dock::Right, false), layout, "and back");
    }

    #[test]
    fn an_icon_opens_its_panel_beside_the_strip_and_closes_it() {
        let folded = Layout::default().with_folded(Dock::Right, true);
        let open = folded.with_icon_clicked(Piece::Properties);
        assert!(open.is_in_view(Piece::Properties));
        let strip = open.strip_rect(Dock::Right, window());
        let panel = rect_of(&open, Piece::Layers);
        assert_eq!(panel.max.x, strip.min.x - GAP);
        assert_eq!(panel.min.y, strip.min.y);
        let other = open.with_icon_clicked(Piece::Layers);
        assert!(other.is_in_view(Piece::Layers) && !other.is_in_view(Piece::Properties));
        assert!(
            !other
                .with_icon_clicked(Piece::Layers)
                .is_in_view(Piece::Layers)
        );
    }

    #[test]
    fn a_floating_panel_folds_into_the_side_it_is_nearer() {
        let layout = Layout::default().restored(Piece::Settings, window());
        let near = |x: f32| Rect::from_min_size(pos2(x, 200.0), vec2(300.0, 400.0));
        let side = |x: f32| layout.tucks_to(Piece::Settings, near(x), window());
        assert_eq!(side(100.0), Some(Dock::Left));
        assert_eq!(side(1100.0), Some(Dock::Right));
        assert_eq!(
            layout.tucks_to(Piece::Command, near(100.0), window()),
            None,
            "a bar along the bottom has no icon"
        );
        let tucked = layout.tucked(Piece::Settings, Dock::Left);
        assert!(tucked.is_folded(Dock::Left) && !tucked.is_folded(Dock::Right));
        assert!(!tucked.is_in_view(Piece::Settings) && tucked.is_in_view(Piece::Layers));
    }

    #[test]
    fn a_folded_side_is_kept_with_the_arrangement_and_what_was_opened_is_not() {
        let folded = Layout::default().with_folded(Dock::Right, true);
        let text = serde_json::to_string(&folded.with_opened(Piece::Layers)).unwrap();
        assert_eq!(serde_json::from_str::<Layout>(&text).unwrap(), folded);
    }

    #[test]
    fn dropping_a_panel_on_a_folded_side_opens_the_side() {
        let layout = Layout::default().restored(Piece::Settings, window());
        let folded = layout.with_folded(Dock::Right, true);
        let dropped = folded.moved(Piece::Settings, Dock::Right, Vec2::ZERO);
        assert!(!dropped.is_folded(Dock::Right));
    }

    #[test]
    fn the_bare_view_keeps_the_command_line_and_the_bars_beside_it() {
        let bare = Layout::default().bare();
        let shown = bare.places.iter().filter(|p| !p.hidden).map(Place::id);
        let shown: Vec<Piece> = shown.collect();
        assert_eq!(shown, [Piece::Command, Piece::Corner, Piece::Aids]);
    }
}
