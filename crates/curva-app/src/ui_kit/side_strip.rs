//! The strip a folded side leaves: an icon for each of its panels' tabs, and an arrow that brings
//! the side back.

use super::{BAR_ICON, MARK, ROUND_BUTTON, SIDE_STRIP, TIGHT_GAP, colours};
use crate::icons::panels::PanelIcon;
use eframe::egui;

/// The room round the strip's buttons, the same on every side.
const fn pad() -> f32 {
    (SIDE_STRIP - ROUND_BUTTON) / 2.0
}

/// How tall a strip of `icons` icons and its arrow is.
pub(crate) fn side_strip_height(icons: usize) -> f32 {
    let buttons = (icons + 1) as f32;
    buttons * ROUND_BUTTON + (buttons - 1.0) * TIGHT_GAP + 2.0 * pad()
}

/// The strip at `rect`, `shown` of the way in from its edge; `add` draws its buttons.
pub(crate) fn side_strip<R>(
    ctx: &egui::Context,
    id: &str,
    rect: egui::Rect,
    glass: bool,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let radius = super::round_ends(SIDE_STRIP);
    egui::Area::new(egui::Id::NULL.with(id))
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            if glass {
                super::glass_backdrop(ui, rect, radius);
            }
            super::panel_frame_for(glass, 0.0)
                .corner_radius(radius)
                .inner_margin(pad())
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = TIGHT_GAP;
                    ui.vertical(add).inner
                })
                .inner
        })
        .inner
}

/// One button of the strip, lit while its panel shows; `mark` draws in it, in the ink given.
fn round_button(
    ui: &mut egui::Ui,
    on: bool,
    name: &str,
    mark: impl FnOnce(&egui::Painter, egui::Rect, bool),
) -> egui::Response {
    let size = egui::Vec2::splat(ROUND_BUTTON);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
    let (painter, round) = (ui.painter(), super::round_ends(ROUND_BUTTON));
    if on {
        painter.rect_filled(rect, round, colours::chosen_fill());
    } else if response.hovered() {
        painter.rect_filled(rect, round, colours::hover());
    }
    mark(painter, rect, on || response.hovered());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    response
}

/// The icon of a panel in the strip.
pub(crate) fn strip_icon(
    ui: &mut egui::Ui,
    on: bool,
    icon: PanelIcon,
    name: &str,
) -> egui::Response {
    round_button(ui, on, name, |painter, rect, lit| {
        let ink = if lit {
            colours::text()
        } else {
            colours::quiet()
        };
        let place = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(BAR_ICON));
        crate::icons::panels::bar_icon(painter, place, icon, ink);
    })
}

/// The arrow under the icons that brings the side back, pointing the way it comes.
pub(crate) fn strip_arrow(ui: &mut egui::Ui, towards: egui::Vec2, name: &str) -> egui::Response {
    round_button(ui, false, name, |painter, rect, lit| {
        super::chevron(painter, rect.center(), towards, colours::mark(MARK, lit));
    })
}

/// The button that brings the panels back while they are hidden, its right end at `corner`.
pub(crate) fn floating_button(
    ctx: &egui::Context,
    id: &str,
    corner: egui::Pos2,
    glass: bool,
    icon: PanelIcon,
    name: &str,
) -> egui::Response {
    let height = super::NAVIGATION_HEIGHT;
    let font = egui::TextStyle::Button.resolve(&ctx.global_style());
    let words = ctx.fonts_mut(|fonts| fonts.layout_no_wrap(name.to_owned(), font, colours::text()));
    let width = words.size().x + BAR_ICON + super::BAR_ICON_GAP + height;
    let place =
        egui::Rect::from_min_size(corner - egui::vec2(width, 0.0), egui::vec2(width, height));
    super::small_bar(ctx, id, place, glass, |ui| {
        let room = place.shrink(super::NAVIGATION_PAD);
        let (rect, response) = ui.allocate_exact_size(room.size(), egui::Sense::click());
        if response.hovered() {
            super::hover_wash_round(ui.painter(), rect);
        }
        let left = (rect.width() - width + height) / 2.0;
        let middle = egui::pos2(rect.min.x + left + BAR_ICON / 2.0, rect.center().y);
        let at = egui::Rect::from_center_size(middle, egui::Vec2::splat(BAR_ICON));
        crate::icons::panels::bar_icon(ui.painter(), at, icon, colours::text());
        let from = egui::pos2(
            at.max.x + super::BAR_ICON_GAP,
            rect.center().y - words.size().y / 2.0,
        );
        ui.painter().galley(from, words, colours::text());
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        response
    })
}
