//! What stands between and over views that share the window: the dividers, and each view's name
//! and display style.

use super::{
    CHIP_GAP, DIVIDER_GRIP, DIVIDER_REACH, MARK, PANE_GAP, POINT_GRIP, ROW, VIEW_TABS_HEIGHT,
    VIEW_TABS_PAD, colours,
};
use eframe::egui;

/// A divider along `line`, or the point where two cross when it has no length, with a bar to hold
/// at `hold`: clicked, dragged or hovered.
pub(crate) fn view_divider(
    ctx: &egui::Context,
    name: &str,
    line: egui::Rect,
    hold: egui::Pos2,
    about: super::Description,
) -> egui::Response {
    let reach = line.expand(DIVIDER_REACH / 2.0);
    let area = egui::Area::new(egui::Id::NULL.with(("divider", name)))
        .order(egui::Order::Middle)
        .fixed_pos(reach.min)
        .constrain(false);
    let shown = area.show(ctx, |ui| {
        let response = ui.allocate_rect(reach, egui::Sense::click_and_drag());
        let lit = response.hovered() || response.dragged();
        let (upright, level) = (line.height() > 0.0, line.width() > 0.0);
        let ink = if lit {
            colours::text()
        } else {
            colours::quiet()
        };
        if upright || level {
            let edge = egui::Stroke::new(PANE_GAP / 2.0, colours::edge());
            ui.painter()
                .line_segment([line.left_top(), line.right_bottom()], edge);
            let size = if upright {
                DIVIDER_GRIP
            } else {
                egui::vec2(DIVIDER_GRIP.y, DIVIDER_GRIP.x)
            };
            let bar = egui::Rect::from_center_size(hold, size);
            ui.painter().rect_filled(bar, super::CHIP_RADIUS, ink);
        } else {
            ui.painter().circle_filled(hold, POINT_GRIP, ink);
        }
        let cursor = match (upright, level) {
            (true, _) => egui::CursorIcon::ResizeHorizontal,
            (_, true) => egui::CursorIcon::ResizeVertical,
            _ => egui::CursorIcon::Move,
        };
        super::described(response.on_hover_cursor(cursor), || about)
    });
    shown.inner
}

/// A small bar at `at` for the name of a view and its style, no wider than `room`.
pub(crate) fn view_head(
    ctx: &egui::Context,
    id: (&str, usize),
    at: egui::Pos2,
    room: f32,
    glass: bool,
    add: impl FnOnce(&mut egui::Ui),
) {
    let radius = super::round_ends(VIEW_TABS_HEIGHT);
    egui::Area::new(egui::Id::NULL.with(id))
        .order(egui::Order::Middle)
        .fixed_pos(at)
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_max_width(room);
            super::panel_frame_for(glass, 0.0)
                .corner_radius(radius)
                .inner_margin(VIEW_TABS_PAD)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        add(ui);
                    });
                });
        });
}

/// A view's name in its bar, quiet unless it is the view `in_use`.
pub(crate) fn head_name(ui: &mut egui::Ui, name: &str, in_use: bool) -> egui::Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let width = super::text_width(ui, name, &font).ceil() + 2.0 * CHIP_GAP + super::CHEVRON_ROOM;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ROW), egui::Sense::click());
    if response.hovered() {
        super::hover_wash_round(ui.painter(), rect);
    }
    let ink = if in_use || response.hovered() {
        colours::text()
    } else {
        colours::quiet()
    };
    let at = egui::pos2(rect.min.x + CHIP_GAP, rect.center().y);
    ui.painter()
        .text(at, egui::Align2::LEFT_CENTER, name, font, ink);
    let at = egui::pos2(rect.max.x - super::CHEVRON_ROOM / 2.0, rect.center().y);
    let stroke = colours::mark(MARK, response.hovered());
    super::chevron(ui.painter(), at, super::DOWN, stroke);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ComboBox, true, in_use, name));
    response
}
