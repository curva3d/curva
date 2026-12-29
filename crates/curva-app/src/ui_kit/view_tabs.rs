//! The tabs of the open views: a rounded row of names over the command line, with arrows at its
//! ends when there are more than fit, and a plus.

use super::{
    BAR_ICON_GAP, CHIP_RADIUS, MARK, ROW, SLIDE_TIME, TAB_ICON, TAB_PAD, TIGHT_GAP, VIEW_TAB_CLOSE,
    VIEW_TAB_NAME, VIEW_TABS_HEIGHT, VIEW_TABS_PAD, colours, glide,
};
use crate::icons::panels::{PanelIcon, bar_icon};
use eframe::egui;

/// One tab: a number of its own, its name and its icon.
pub(crate) struct ViewTab<'a> {
    pub(crate) id: u64,
    pub(crate) name: &'a str,
    pub(crate) icon: PanelIcon,
}

/// A tab's name laid out, shortened when it is long.
type Name = std::sync::Arc<egui::Galley>;

/// Where a tab starts along the row, and how wide it is.
type Span = (f32, f32);

/// How far the row has been slid along, in points.
#[derive(Default)]
pub(crate) struct Roll(f32);

/// What the pointer did in the row.
pub(crate) struct TabRow {
    pub(crate) rect: egui::Rect,
    pub(crate) tabs: Vec<egui::Response>,
    /// The cross on the tab showing, when it may be closed.
    pub(crate) close: Option<egui::Response>,
    /// The arrows, when there are more tabs than fit.
    pub(crate) previous: Option<egui::Response>,
    pub(crate) next: Option<egui::Response>,
    pub(crate) add: egui::Response,
}

/// How much of the row its tabs get, and whether the arrows are there: `total` long in all, in a
/// row at most `widest`.
fn room(total: f32, widest: f32) -> (f32, bool) {
    let most = widest - 2.0 * VIEW_TABS_PAD - ROW - TIGHT_GAP;
    if total <= most {
        (total, false)
    } else {
        ((most - 2.0 * (ROW + TIGHT_GAP)).max(0.0), true)
    }
}

/// How far to slide a row `total` long in `room`, now at `roll`, so that the tab from `from`,
/// `width` wide, is in sight with a little of the one beside it.
fn rolled(roll: f32, (from, width): Span, total: f32, room: f32) -> f32 {
    let beside = ROW;
    let to = if from + width + beside > roll + room {
        from + width + beside - room
    } else if from - beside < roll {
        from - beside
    } else {
        roll
    };
    to.min(total - room).max(0.0)
}

/// Draws the row with its bottom edge on that of `place` and at most as wide, centred in it.
/// `on` is the tab showing. With `follow` the row slides to bring it in sight.
pub(crate) fn view_tabs(
    ctx: &egui::Context,
    place: egui::Rect,
    glass: bool,
    (tabs, on): (&[ViewTab<'_>], usize),
    (roll, follow): (&mut Roll, bool),
) -> TabRow {
    let id = egui::Id::NULL.with("open views");
    let radius = super::round_ends(VIEW_TABS_HEIGHT);
    let area = egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(place.min)
        .constrain(false);
    let shown = area.show(ctx, |ui| {
        let names: Vec<_> = tabs.iter().map(|tab| name_of(ui, tab.name)).collect();
        let closable = tabs.len() > 1;
        let (spans, total) = spans_of(&names, on, closable);
        let (inner, more) = room(total, place.width());
        if let Some(span) = spans.get(on).filter(|_| follow) {
            roll.0 = rolled(roll.0, *span, total, inner);
        }
        let ends = if more { ROW + TIGHT_GAP } else { 0.0 };
        let wanted = 2.0 * (VIEW_TABS_PAD + ends) + inner + TIGHT_GAP + ROW;
        let width = glide(ctx, id.with("width"), wanted, SLIDE_TIME);
        let middle = place.center().x;
        let rect = egui::Rect::from_min_max(
            egui::pos2(middle - width / 2.0, place.min.y),
            egui::pos2(middle + width / 2.0, place.max.y),
        );
        // Its shadow ends where the command line starts.
        let above = ui
            .clip_rect()
            .with_max_y(place.max.y + super::VIEW_TABS_GAP);
        ui.painter().with_clip_rect(above).add(
            super::panel_frame_for(glass, 0.0)
                .inner_margin(0.0)
                .corner_radius(radius)
                .paint(rect),
        );
        ui.allocate_rect(rect, egui::Sense::hover());
        let row = rect.shrink(VIEW_TABS_PAD);
        let square =
            |x: f32| egui::Rect::from_min_size(egui::pos2(x, row.min.y), egui::Vec2::splat(ROW));
        let previous = more.then(|| arrow(ui, id.with("previous"), square(row.min.x), super::LEFT));
        let after = row.max.x - ROW;
        let next = more.then(|| {
            let at = square(after - TIGHT_GAP - ROW);
            arrow(ui, id.with("next"), at, super::RIGHT)
        });
        let add = plus(ui, id.with("add"), square(after));
        let window = egui::Rect::from_min_max(
            egui::pos2(row.min.x + ends, row.min.y),
            egui::pos2(after - TIGHT_GAP - ends, row.max.y),
        );
        if ui.rect_contains_pointer(window) && more {
            let wheel = ui.input(|input| input.smooth_scroll_delta);
            roll.0 -= wheel.x + wheel.y;
        }
        roll.0 = roll.0.min(total - inner).max(0.0);
        let slid = glide(ctx, id.with("roll"), roll.0, SLIDE_TIME);
        let start = window.min.x - slid;
        let (responses, close) = tabs_in(ui, window, start, (tabs, names, &spans), on);
        TabRow {
            rect,
            tabs: responses,
            close,
            previous,
            next,
            add,
        }
    });
    shown.inner
}

/// Draws the tabs in the row's `window`, the first from `start`: what the pointer did on each, and
/// on the cross of the one `on`.
fn tabs_in(
    ui: &egui::Ui,
    window: egui::Rect,
    start: f32,
    (tabs, names, spans): (&[ViewTab<'_>], Vec<Name>, &[Span]),
    on: usize,
) -> (Vec<egui::Response>, Option<egui::Response>) {
    let id = egui::Id::NULL.with("open views");
    let closable = tabs.len() > 1;
    let painter = ui.painter().with_clip_rect(window);
    if let Some((from, width)) = spans.get(on) {
        let from = glide(ui.ctx(), id.with("mark"), *from, SLIDE_TIME);
        let width = glide(ui.ctx(), id.with("mark width"), *width, SLIDE_TIME);
        let mark = egui::pos2(start + from, window.min.y);
        let mark = egui::Rect::from_min_size(mark, egui::vec2(width, ROW));
        super::chosen_mark_inside(&painter, mark, CHIP_RADIUS);
    }
    let mut close = None;
    let mut responses = Vec::new();
    for (at, ((tab, name), (from, width))) in tabs.iter().zip(names).zip(spans).enumerate() {
        let from = glide(ui.ctx(), id.with(("from", tab.id)), *from, SLIDE_TIME);
        let corner = egui::pos2(start + from, window.min.y);
        let rect = egui::Rect::from_min_size(corner, egui::vec2(*width, ROW));
        let clip = in_sight(rect, window);
        let response = ui.interact(clip, id.with(("tab", tab.id)), egui::Sense::click());
        if at != on && response.hovered() {
            super::hover_wash_round(&painter, rect);
        }
        paint_tab(&painter, rect, tab, name, at == on || response.hovered());
        response
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, at == on, tab.name));
        if at == on && closable {
            close = Some(cross(ui, &painter, id.with("close"), rect, window));
        }
        responses.push(response);
    }
    (responses, close)
}

/// Where each tab starts and how wide it is once all is still, and how long they are in all.
fn spans_of(names: &[Name], on: usize, closable: bool) -> (Vec<Span>, f32) {
    let mut total = -TIGHT_GAP;
    let mut spans = Vec::new();
    for (at, name) in names.iter().enumerate() {
        let cross = if at == on && closable {
            VIEW_TAB_CLOSE
        } else {
            0.0
        };
        let width = 2.0 * TAB_PAD + TAB_ICON + BAR_ICON_GAP + name.size().x.ceil() + cross;
        spans.push((total + TIGHT_GAP, width));
        total += TIGHT_GAP + width;
    }
    (spans, total)
}

/// The part of a tab that shows in the row's `window`, empty when none of it does.
fn in_sight(tab: egui::Rect, window: egui::Rect) -> egui::Rect {
    let shown = tab.intersect(window);
    if shown.is_positive() {
        shown
    } else {
        egui::Rect::from_min_size(window.min, egui::Vec2::ZERO)
    }
}

/// A tab's icon and name in `rect`.
fn paint_tab(painter: &egui::Painter, rect: egui::Rect, tab: &ViewTab<'_>, name: Name, lit: bool) {
    let ink = ink(lit);
    let middle = egui::pos2(rect.min.x + TAB_PAD + TAB_ICON / 2.0, rect.center().y);
    let icon = egui::Rect::from_center_size(middle, egui::Vec2::splat(TAB_ICON));
    bar_icon(painter, icon, tab.icon, ink);
    let words = egui::pos2(
        icon.max.x + BAR_ICON_GAP,
        rect.center().y - name.size().y / 2.0,
    );
    painter.galley_with_override_text_color(words, name, ink);
}

fn ink(lit: bool) -> egui::Color32 {
    if lit {
        colours::text()
    } else {
        colours::quiet()
    }
}

/// A tab's name, shortened with dots when it is long.
fn name_of(ui: &egui::Ui, name: &str) -> Name {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let ink = egui::Color32::PLACEHOLDER;
    let mut job = egui::text::LayoutJob::simple_singleline(name.to_owned(), font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(VIEW_TAB_NAME);
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn round_button(ui: &egui::Ui, id: egui::Id, rect: egui::Rect) -> egui::Response {
    let response = ui.interact(rect, id, egui::Sense::click());
    if response.hovered() {
        super::hover_wash_round(ui.painter(), rect);
    }
    response
}

fn arrow(ui: &egui::Ui, id: egui::Id, rect: egui::Rect, towards: egui::Vec2) -> egui::Response {
    let response = round_button(ui, id, rect);
    let stroke = colours::mark(MARK, response.hovered());
    super::chevron(ui.painter(), rect.center(), towards, stroke);
    response
}

fn plus(ui: &egui::Ui, id: egui::Id, rect: egui::Rect) -> egui::Response {
    let response = round_button(ui, id, rect);
    let ink = if response.hovered() {
        colours::text()
    } else {
        colours::quiet()
    };
    let place = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(TAB_ICON));
    bar_icon(ui.painter(), place, crate::icons::panels::plus, ink);
    response
}

/// The cross at the end of the tab at `tab`.
fn cross(
    ui: &egui::Ui,
    painter: &egui::Painter,
    id: egui::Id,
    tab: egui::Rect,
    window: egui::Rect,
) -> egui::Response {
    let least = egui::pos2(tab.max.x - ROW, tab.min.y);
    let place = egui::Rect::from_min_max(least, tab.max);
    let response = ui.interact(place.intersect(window), id, egui::Sense::click());
    let ink = if response.hovered() {
        super::hover_wash_round(painter, place);
        colours::text()
    } else {
        colours::quiet()
    };
    let icon = egui::Rect::from_center_size(place.center(), egui::Vec2::splat(TAB_ICON));
    bar_icon(painter, icon, crate::icons::panels::cross, ink);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_is_never_wider_than_the_command_line() {
        assert_eq!(room(300.0, 560.0), (300.0, false));
        let (inner, more) = room(900.0, 560.0);
        assert!(more);
        let whole = inner + 2.0 * VIEW_TABS_PAD + 3.0 * (ROW + TIGHT_GAP);
        assert!((whole - 560.0).abs() < 0.01, "{whole}");
    }

    #[test]
    fn the_tab_showing_is_slid_into_sight() {
        // Already in sight: it stays.
        assert_eq!(rolled(100.0, (200.0, 80.0), 900.0, 400.0), 100.0);
        // Past the end, before the start, and the last one, which leaves nothing empty.
        assert_eq!(rolled(0.0, (600.0, 80.0), 900.0, 400.0), 280.0 + ROW);
        assert_eq!(rolled(300.0, (200.0, 80.0), 900.0, 400.0), 200.0 - ROW);
        assert_eq!(rolled(0.0, (820.0, 80.0), 900.0, 400.0), 500.0);
        assert_eq!(rolled(300.0, (0.0, 80.0), 900.0, 400.0), 0.0);
    }
}
