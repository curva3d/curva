//! Laying the panels out in the window: along each edge in rows, then the floating ones.

use super::*;
use crate::ui_kit::{LEAST_BAR, SIDE_STRIP};

/// Whether a dock runs along the top or bottom.
pub(super) fn across(dock: Dock) -> bool {
    matches!(dock, Dock::Top | Dock::Bottom)
}

impl Layout {
    /// Each panel's rectangle in a window of this size, and the area the showing panels leave
    /// free for the viewports. A hidden panel keeps the place it would have, to slide from, but
    /// leaves its space to the viewports.
    #[must_use]
    pub fn arrange(&self, window: Rect) -> (Vec<(PanelId, Rect)>, Rect) {
        // Where each would be with everything showing, which the ones away slide from.
        let (all, _) = self.arrange_these(window, false, |_| true);
        let away = |place: &Place| place.hidden || self.is_tucked(place);
        let (shown, free) = self.arrange_these(window, true, |place| !away(place));
        let placed = self
            .places
            .iter()
            .filter_map(|place| {
                let from = if away(place) { &all } else { &shown };
                from.iter().find(|(p, _)| *p == place.id()).copied()
            })
            .collect();
        (placed, free)
    }

    /// Lays out the panels that `counts`, beside the strips of the folded sides when `folds`.
    fn arrange_these(
        &self,
        window: Rect,
        folds: bool,
        counts: impl Fn(&Place) -> bool,
    ) -> (Vec<(PanelId, Rect)>, Rect) {
        let inner = window.shrink(GAP);
        let cap = end_cap(inner);
        let between = self.bar_between(inner, folds, &counts);
        let mut free = inner;
        let mut placed = Vec::new();
        // Top and bottom first, so side panels fit between them.
        for dock in [Dock::Top, Dock::Bottom, Dock::Left, Dock::Right] {
            if folds && self.is_folded(dock) {
                match dock {
                    Dock::Left => free.min.x += SIDE_STRIP + GAP,
                    _ => free.max.x -= SIDE_STRIP + GAP,
                }
            }
            let mut on_edge: Vec<&Place> = self
                .places
                .iter()
                .filter(|p| p.dock == dock && counts(p))
                .collect();
            // The corner keeps the corner, the drawing aids stand beside it, and the command line
            // goes over them when it does not fit between, as it can grow tall.
            if dock == Dock::Bottom {
                on_edge.sort_by_key(|p| (p.is_command_alone(), p.pieces != [Piece::Corner]));
            }
            // A side column makes room only for the top and bottom panels it overlaps, so a
            // panel elsewhere along an edge never changes it (owner, 22 November 2026: raising the
            // centred command bar shortened the Layers panel beside it).
            let edge_free = if across(dock) {
                free
            } else {
                column_room(&on_edge, (&placed, between), free, inner, dock, cap)
            };
            for row in rows(&on_edge, edge_free, dock, cap) {
                let thickness = row
                    .iter()
                    .map(|(_, rect)| {
                        if across(dock) {
                            rect.height()
                        } else {
                            rect.width()
                        }
                    })
                    .fold(0.0, f32::max);
                for (panel, rect) in row {
                    let rect = match dock {
                        Dock::Top => rect.translate(vec2(0.0, free.min.y - rect.min.y)),
                        Dock::Bottom => rect.translate(vec2(0.0, free.max.y - rect.max.y)),
                        Dock::Left => rect.translate(vec2(free.min.x - rect.min.x, 0.0)),
                        _ => rect.translate(vec2(free.max.x - rect.max.x, 0.0)),
                    };
                    placed.push((panel, rect));
                }
                match dock {
                    Dock::Top => free.min.y = (free.min.y + thickness + GAP).min(free.max.y),
                    Dock::Bottom => free.max.y = (free.max.y - thickness - GAP).max(free.min.y),
                    Dock::Left => free.min.x = (free.min.x + thickness + GAP).min(free.max.x),
                    _ => free.max.x = (free.max.x - thickness - GAP).max(free.min.x),
                }
            }
        }
        if let Some(bar) = between
            && let Some((_, rect)) = placed.iter_mut().find(|(panel, _)| *panel == bar)
        {
            (rect.min.x, rect.max.x) = (free.min.x, free.max.x);
        }
        let floating = self.places.iter().filter(|p| counts(p));
        placed.extend(floating.filter_map(|p| floated(p, window, inner)));
        self.fit_command_line(&mut placed, inner);
        // Back in the order of `places`, so drawing and hit testing agree on what is on top.
        placed.sort_by_key(|(panel, _)| self.places.iter().position(|p| p.id() == *panel));
        (placed, free)
    }

    /// The command bar, where it stands between the columns at the window's sides: along the top
    /// on its own, with room for it there. With less, it lies across the window over them.
    fn bar_between(
        &self,
        inner: Rect,
        folds: bool,
        counts: impl Fn(&Place) -> bool,
    ) -> Option<PanelId> {
        let bar = self.places.iter().find(|p| {
            p.is_command_tabs_alone() && p.dock == Dock::Top && p.align == Align::Fill && counts(p)
        })?;
        let beside = |dock| {
            if folds && self.is_folded(dock) {
                return SIDE_STRIP + GAP;
            }
            let columns = self.places.iter().filter(|p| p.dock == dock && counts(p));
            let widest = columns.map(|p| p.size[0] + GAP).fold(0.0, f32::max);
            widest.min(end_cap(inner) + GAP)
        };
        let room = inner.width() - beside(Dock::Left) - beside(Dock::Right);
        (room >= LEAST_BAR).then(|| bar.id())
    }

    /// How tall the command line is: one row while it is folded or has nothing to show, up to
    /// three past lines above it, or as tall as it was dragged.
    #[must_use]
    pub fn command_height(&self, dragged: f32) -> f32 {
        if self.command_folded || (self.command_lines == 0 && dragged <= COMMAND_HEIGHT) {
            BAR_HEIGHT
        } else if dragged <= COMMAND_HEIGHT {
            BAR_HEIGHT + PAST_GAP + self.command_lines as f32 * PAST_LINE
        } else {
            dragged
        }
    }

    /// Gives the command line, on its own, the height it has now: up to the panels above it, and
    /// between those at the sides, over the model (owner, 22 December 2026: "extend the command up
    /// as far as I want").
    fn fit_command_line(&self, placed: &mut [(PanelId, Rect)], inner: Rect) {
        let Some(place) = self.places.iter().find(|p| p.is_command_alone()) else {
            return;
        };
        let Some(index) = placed.iter().position(|(p, _)| *p == place.id()) else {
            return;
        };
        let mut rect = placed[index].1;
        let height = self.command_height(place.size[1]);
        match place.dock {
            Dock::Bottom => {
                let docked = |dock: Dock| {
                    placed.iter().filter_map(move |(panel, rect)| {
                        self.place(*panel).filter(|p| p.dock == dock).map(|_| *rect)
                    })
                };
                let top = docked(Dock::Top)
                    .filter(|r| r.max.x > rect.min.x && r.min.x < rect.max.x)
                    .map(|r| r.max.y + GAP)
                    .fold(inner.min.y, f32::max);
                // The open views' tabs stay in sight over it.
                let top = top + VIEW_TABS_HEIGHT + VIEW_TABS_GAP;
                rect.min.y = (rect.max.y - height).max(top.min(rect.max.y - BAR_HEIGHT));
                let beside = |r: &Rect| r.max.y > rect.min.y;
                let left = docked(Dock::Left).filter(beside).map(|r| r.max.x + GAP);
                let right = docked(Dock::Right).filter(beside).map(|r| r.min.x - GAP);
                let (left, right) = (
                    left.fold(rect.min.x, f32::max),
                    right.fold(rect.max.x, f32::min),
                );
                if right - left >= MIN_PANEL.x {
                    (rect.min.x, rect.max.x) = (left, right);
                }
            }
            Dock::Top | Dock::Floating { .. } => {
                rect.max.y = (rect.min.y + height).min(inner.max.y.max(rect.min.y + BAR_HEIGHT));
            }
            Dock::Left | Dock::Right => {}
        }
        placed[index].1 = rect;
    }

    /// The command line between its three past lines and the whole height of the `window`, as F2
    /// and a double-click on its top edge make it.
    #[must_use]
    pub fn stretched(&self, window: Rect) -> Self {
        let mut layout = self.clone();
        let tall = !self.command_folded;
        layout.command_folded = false;
        if let Some(place) = layout.places.iter_mut().find(|p| p.is_command_alone()) {
            place.size[1] = if tall && place.size[1] > COMMAND_HEIGHT {
                COMMAND_HEIGHT
            } else {
                window.height()
            };
        }
        layout
    }

    /// The bars as wide as what they hold, `wanted` for the coordinates, the drawing aids and the corner. At
    /// the bottom beside the command line the coordinates give way first, down to the numbers.
    pub fn fit_bars(&mut self, wanted: [f32; 3], window: Rect) {
        let [coordinates, aids, corner] = wanted;
        let beside = self
            .places
            .iter()
            .any(|p| p.is_command_alone() && p.dock == Dock::Bottom && !p.hidden);
        for place in self.places.iter_mut().filter(|p| p.is_fitted_bar()) {
            place.size[1] = BAR_HEIGHT;
            place.size[0] = if place.pieces == [Piece::Aids] {
                aids
            } else if place.pieces == [Piece::Corner] {
                corner
            } else if beside && place.dock == Dock::Bottom {
                let room = window.width() - 5.0 * GAP - aids - corner - COMMAND_LEAST;
                coordinates.min(room.max(STATUS_LEAST))
            } else {
                coordinates
            };
        }
    }
}

/// Where a floating panel is, kept whole inside the window.
fn floated(place: &Place, window: Rect, inner: Rect) -> Option<(PanelId, Rect)> {
    let Dock::Floating { x, y } = place.dock else {
        return None;
    };
    let size = Vec2::from(place.size).min(inner.size());
    let corner = (window.min + vec2(x, y)).clamp(inner.min, (inner.max - size).max(inner.min));
    Some((place.id(), Rect::from_min_size(corner, size)))
}

/// The room for the column of side panels on `dock`: as wide as `free` across, and as tall as
/// the window between the top and bottom panels already `placed` that overlap the column, so a
/// top or bottom panel beside the column (the centred command bar) leaves it alone.
fn column_room(
    on_edge: &[&Place],
    (placed, between): (&[(PanelId, Rect)], Option<PanelId>),
    free: Rect,
    inner: Rect,
    dock: Dock,
    cap: f32,
) -> Rect {
    let width = on_edge
        .iter()
        .map(|p| p.size[0].min(cap))
        .fold(0.0, f32::max)
        .min(free.width());
    let (left, right) = if dock == Dock::Left {
        (free.min.x, free.min.x + width)
    } else {
        (free.max.x - width, free.max.x)
    };
    let overlaps = |rect: &Rect| rect.max.x > left && rect.min.x < right;
    let (mut top, mut bottom) = (inner.min.y, inner.max.y);
    // The command bar stands between the columns, which reach up beside it.
    let over = |(panel, rect): &&(PanelId, Rect)| Some(*panel) != between && overlaps(rect);
    for (piece, rect) in placed.iter().filter(over) {
        // The view's buttons stand over the corner's bar.
        let over = if *piece == Piece::Corner && rect.height() <= BAR_HEIGHT {
            CORNER_GAP + NAVIGATION_HEIGHT
        } else if *piece == Piece::Command && rect.height() <= COMMAND_HEIGHT {
            // The open views' tabs stand over the command line.
            VIEW_TABS_GAP + VIEW_TABS_HEIGHT
        } else {
            0.0
        };
        if rect.center().y < inner.center().y {
            top = top.max(rect.max.y + GAP);
        } else {
            bottom = bottom.min(rect.min.y - over - GAP);
        }
    }
    Rect::from_min_max(pos2(free.min.x, top), pos2(free.max.x, bottom.max(top)))
}

/// A panel in a row: which, where it starts along the edge, its length and its thickness.
type RowItem = (PanelId, f32, f32, f32);

/// A panel's length along its edge and its thickness, as it asks for them but held within half
/// the room across and, at the ends of an edge or in a side column, within `cap`.
fn capped_size(place: &Place, free: Rect, dock: Dock, cap: f32) -> (f32, f32) {
    let (along_size, thickness, half) = if across(dock) {
        (place.size[0], place.size[1], free.height() / 2.0)
    } else {
        (place.size[1], place.size[0], free.width() / 2.0)
    };
    // The command line takes the same room however tall it is: a taller one lies over the model.
    let thickness = if place.is_command_alone() && across(dock) {
        COMMAND_HEIGHT
    } else {
        thickness
    };
    let thickness = thickness.min(half).max(0.0);
    if across(dock) {
        let at_end = matches!(place.align, Align::Start | Align::End);
        (
            if at_end { held(place, cap) } else { along_size },
            thickness,
        )
    } else {
        (along_size, thickness.min(cap))
    }
}

/// How long a panel at the end of a top or bottom edge is: a bar as long as what it holds, any
/// other within `cap`.
fn held(place: &Place, cap: f32) -> f32 {
    if place.is_fitted_bar() {
        place.size[0]
    } else {
        place.size[0].min(cap)
    }
}

/// How much of an edge a panel at one of its ends takes.
fn at_the_end(place: &Place, dock: Dock, cap: f32) -> f32 {
    let size = if across(dock) {
        held(place, cap)
    } else {
        place.size[1]
    };
    // The coordinates' bar grows with its first long numbers: the command line stands clear of
    // that from the start, so nothing in it moves away from a click.
    if place.pieces == [Piece::Status] {
        size.max(STATUS_LEAST)
    } else {
        size
    }
}

/// How long a centred panel that would take `wanted` is along an edge `length` long, and how far
/// along it, clear of the panels at the edge's ends: in the exact middle when it keeps a good size
/// there, else in the middle of what is between them, else, with too little there, as long as it
/// likes, for a row of its own.
fn centred(wanted: f32, length: f32, at_start: f32, at_end: f32) -> (f32, f32) {
    let ends = at_start.max(at_end);
    let even = if ends > 0.0 {
        length - 2.0 * (ends + GAP)
    } else {
        length
    };
    let between = length - at_start - at_end - 2.0 * GAP;
    if even >= wanted.min(COMMAND_LEAST) || between < COMMAND_SQUEEZED {
        let size = if even >= wanted.min(COMMAND_LEAST) {
            wanted.min(even)
        } else {
            // Clear of the view's buttons, which stand over the corner.
            wanted.min(length - 2.0 * (NAVIGATION_WIDTH + GAP))
        };
        (size, (length - size) / 2.0)
    } else {
        let size = wanted.min(between);
        (size, at_start + GAP + (between - size) / 2.0)
    }
}

/// Whether a panel stands beside the others like it at the far end of a top or bottom edge, the
/// first one outermost, as the bars of the drawing aids and the corner do.
fn queues(place: &Place, dock: Dock) -> bool {
    across(dock) && place.align == Align::End && place.is_fitted_bar()
}

/// The panels on one edge, laid out in rows running along it (columns, for a side), each
/// row's rectangles placed along the edge but not yet against it. A panel that fills its edge
/// has a row to itself; shorter ones share a row while they fit side by side.
fn rows(on_edge: &[&Place], free: Rect, dock: Dock, cap: f32) -> Vec<Vec<(PanelId, Rect)>> {
    let length = if across(dock) {
        free.width()
    } else {
        free.height()
    };
    let start = if across(dock) { free.min.x } else { free.min.y };
    // A centred panel narrows to leave room for those at the ends of its row, as the command
    // line does between the coordinates and the drawing aids.
    let longest = |align: Align| {
        on_edge
            .iter()
            .filter(|p| p.align == align)
            .map(|p| at_the_end(p, dock, cap))
            .fold(0.0, f32::max)
    };
    let queued: f32 = on_edge
        .iter()
        .filter(|p| queues(p, dock))
        .map(|p| p.size[0] + GAP)
        .sum();
    let at_start = longest(Align::Start);
    let at_end = longest(Align::End).max(queued - GAP);
    let mut queue = 0.0;
    // Each row: whether a filling panel has it, and its panels as their start, length along
    // the edge and thickness.
    let mut rows: Vec<(bool, Vec<RowItem>)> = Vec::new();
    for place in on_edge {
        let (along_size, thickness) = capped_size(place, free, dock, cap);
        let fills = place.align == Align::Fill || along_size <= 0.0;
        let along_size = if fills {
            length
        } else {
            along_size.min(length)
        };
        let (along_size, from) = match place.align {
            Align::Fill | Align::Start => (along_size, start),
            Align::Centre => {
                let (size, from) = centred(along_size, length, at_start, at_end);
                (size, start + from)
            }
            Align::End => {
                let from = start + length - along_size;
                let before = if queues(place, dock) { queue } else { 0.0 };
                queue = before + along_size + GAP;
                (along_size, (from - before).max(start))
            }
        };
        let item = (place.id(), from, along_size, thickness);
        let fits = |row: &[RowItem]| {
            row.iter()
                .all(|(_, f, s, _)| from + along_size + GAP <= *f || *f + *s + GAP <= from)
        };
        match rows.last_mut() {
            Some((false, row)) if !fills && fits(row) => row.push(item),
            _ => rows.push((fills, vec![item])),
        }
    }
    rows.into_iter()
        .map(|(_, row)| {
            row.into_iter()
                .map(|(panel, from, along_size, thickness)| {
                    let rect = if across(dock) {
                        Rect::from_min_size(pos2(from, free.min.y), vec2(along_size, thickness))
                    } else {
                        Rect::from_min_size(pos2(free.min.x, from), vec2(thickness, along_size))
                    };
                    (panel, rect)
                })
                .collect()
        })
        .collect()
}

/// The most a panel at either end of an edge may take, across or along: enough that a centred
/// panel of the smallest size still fits between two of them, so in a small window the side
/// columns and the corner panels narrow together instead of pushing the command bar into a row of
/// its own.
fn end_cap(inner: Rect) -> f32 {
    ((inner.width() - MIN_PANEL.x) / 2.0 - GAP).max(MIN_PANEL.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In a small window the coordinates' bar widens as the pointer reaches the model; the
    /// command line, and an option about to be clicked in it, stays where it is.
    #[test]
    fn the_command_line_stays_as_the_coordinates_grow() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let at = |coordinates: f32| {
            let mut layout = Layout::default();
            layout.fit_bars([coordinates, AIDS_WIDTH, CORNER_WIDTH], window);
            let (placed, _) = layout.arrange(window);
            placed.iter().find(|(p, _)| *p == Piece::Command).unwrap().1
        };
        assert_eq!(at(230.0), at(STATUS_LEAST));
    }

    #[test]
    fn the_command_line_gives_way_to_the_bars_beside_it() {
        let bars = (STATUS_WIDTH, AIDS_WIDTH);
        let at = |length: f32, (start, end)| centred(COMMAND_WIDTH, length, start, end);
        // Whole, in the middle.
        assert_eq!(at(1600.0, bars), (COMMAND_WIDTH, 520.0));
        // Shorter, still in the middle.
        let (size, from) = at(1300.0, bars);
        assert_eq!(size, 1300.0 - 2.0 * (STATUS_WIDTH + GAP));
        assert_eq!(from + size / 2.0, 650.0);
        // Between them, off the middle.
        let narrow = (STATUS_LEAST, AIDS_WIDTH);
        let (size, from) = at(972.0, narrow);
        assert!((COMMAND_SQUEEZED..COMMAND_LEAST).contains(&size));
        assert_eq!(from, STATUS_LEAST + GAP);
        assert_eq!(from + size + GAP + AIDS_WIDTH, 972.0);
        // Too little between them: a row of its own, clear of the view's buttons.
        let (size, from) = at(772.0, narrow);
        assert_eq!(size, 772.0 - 2.0 * (NAVIGATION_WIDTH + GAP));
        assert_eq!(from + size / 2.0, 386.0);
        assert_eq!(at(972.0, (STATUS_LEAST, 600.0)).0, COMMAND_WIDTH);
    }

    #[test]
    fn the_command_line_is_as_tall_as_what_it_shows_until_it_is_dragged() {
        let mut layout = Layout::default();
        let mut tall = |lines, folded, dragged| {
            layout.command_lines = lines;
            layout.command_folded = folded;
            layout.command_height(dragged)
        };
        assert_eq!(
            tall(0, false, COMMAND_HEIGHT),
            BAR_HEIGHT,
            "nothing ran yet"
        );
        assert_eq!(
            tall(1, false, COMMAND_HEIGHT),
            BAR_HEIGHT + PAST_GAP + PAST_LINE
        );
        assert_eq!(tall(3, false, COMMAND_HEIGHT), COMMAND_HEIGHT);
        assert_eq!(tall(3, true, 500.0), BAR_HEIGHT, "folded");
        assert_eq!(tall(1, false, 500.0), 500.0);
    }

    #[test]
    fn a_tall_command_line_leaves_the_model_its_room() {
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0));
        let layout = Layout::default();
        let tall = layout.stretched(window);
        let ((before, free), (after, same)) = (layout.arrange(window), tall.arrange(window));
        assert_eq!(free, same);
        let of =
            |placed: &[(PanelId, Rect)], piece| placed.iter().find(|(p, _)| *p == piece).unwrap().1;
        let (was, is) = (of(&before, Piece::Command), of(&after, Piece::Command));
        assert_eq!(is.max.y, was.max.y);
        // Up to the open views' tabs, which stay in sight a gap under the command bar.
        let tabs = VIEW_TABS_HEIGHT + VIEW_TABS_GAP;
        assert_eq!(is.min.y, of(&after, Piece::CommandTabs).max.y + GAP + tabs);
        assert_eq!(tall.stretched(window), layout, "and back");
    }

    #[test]
    fn the_command_bar_stands_between_the_columns_when_it_has_the_room() {
        let layout = Layout::default();
        let at = |layout: &Layout, width: f32| {
            let window = Rect::from_min_size(Pos2::ZERO, vec2(width, 900.0));
            let (placed, _) = layout.arrange(window);
            let of = |piece| {
                let shown = layout.places.iter().find(|p| p.pieces.contains(&piece));
                let id = shown.unwrap().id();
                placed.iter().find(|(p, _)| *p == id).unwrap().1
            };
            (of(Piece::CommandTabs), of(Piece::Layers))
        };
        for width in [1280.0, 1600.0, 2560.0] {
            let (bar, layers) = at(&layout, width);
            assert_eq!(bar.max.x + GAP, layers.min.x, "{width}");
            assert_eq!(bar.min.y, layers.min.y, "level with the panels");
        }
        // Folded to icons, the side gives the bar its room.
        let folded = layout.with_folded(Dock::Right, true);
        let window = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 900.0));
        let strip = folded.strip_rect(Dock::Right, window);
        let (bar, _) = at(&folded, 1280.0);
        assert_eq!((bar.max.x + GAP, bar.min.y), (strip.min.x, strip.min.y));
        // Too little between them: across the window, with the columns under it.
        let (bar, layers) = at(&layout, 900.0);
        assert_eq!(bar.width(), 900.0 - 2.0 * GAP);
        assert_eq!(layers.min.y, bar.max.y + GAP);
    }
}
