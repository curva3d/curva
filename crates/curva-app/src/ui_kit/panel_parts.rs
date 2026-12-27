//! The parts of a panel's own chrome: the title chip, title tabs, the strip a hidden panel
//! leaves at its edge. The panel code decides what they do; these draw them.

use super::{CONTROL_RADIUS, colours};
use eframe::egui;

/// A panel's title or one of its tabs: `galley` at `tab`, middle of `row` height, marked as
/// chosen when it is the one `showing`, else quiet.
pub(crate) fn title_tab(
    ui: &egui::Ui,
    row: egui::Rect,
    tab: egui::Rect,
    galley: std::sync::Arc<egui::Galley>,
    showing: bool,
) {
    if showing {
        tab_ground(ui.painter(), tab);
    }
    let colour = if showing {
        colours::text()
    } else {
        colours::quiet()
    };
    ui.painter().galley(
        egui::pos2(
            tab.min.x + super::TAB_PAD,
            row.center().y - galley.size().y / 2.0,
        ),
        galley,
        colour,
    );
}

/// The ground of the tab that shows.
fn tab_ground(painter: &egui::Painter, tab: egui::Rect) {
    painter.rect_filled(tab, super::CHIP_RADIUS, colours::control());
}

/// A button at the end of a panel's title row, a small `mark` with a round ground under the
/// pointer.
pub(crate) fn title_button(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    about: super::Description,
    mark: impl FnOnce(&egui::Painter, egui::Pos2, egui::Stroke),
) -> egui::Response {
    let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::click());
    let response = super::described(response, || about);
    let lit = response.hovered();
    if lit {
        let round = super::round_ends(super::TITLE_BUTTON);
        ui.painter().rect_filled(rect, round, colours::control());
    }
    mark(ui.painter(), rect.center(), colours::mark(super::MARK, lit));
    response
}

/// The cross at the end of a dialog's `head`, which closes it.
pub(crate) fn dialog_cross(
    ui: &egui::Ui,
    head: egui::Rect,
    about: super::Description,
) -> egui::Response {
    let half = super::DIALOG_CROSS / 2.0;
    let at = head.right_center() - egui::vec2(super::DIALOG_CROSS_PAD + half, 0.0);
    let rect = egui::Rect::from_center_size(at, egui::Vec2::splat(super::DIALOG_CROSS));
    let response = ui.interact(rect, ui.scope_id().with("cross"), egui::Sense::click());
    let response = super::described(response, || about);
    if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    let icon = egui::Rect::from_center_size(at, egui::Vec2::splat(super::TOOL_ICON));
    crate::icons::paint_in(ui.painter(), icon, "cross", colours::text());
    crate::ui_checks::note_spot(ui.ctx(), ("dialog", "cross"), rect);
    response
}

/// A panel's tab shown as its icon at `tab` (drawn by `draw` in the given rectangle and colour),
/// marked as chosen when it is the one `showing`, else quiet, where the names do not fit.
pub(crate) fn title_icon_tab(
    ui: &egui::Ui,
    tab: egui::Rect,
    showing: bool,
    draw: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
) {
    if showing {
        tab_ground(ui.painter(), tab);
    }
    let colour = if showing {
        colours::text()
    } else {
        colours::quiet()
    };
    draw(ui.painter(), tab.shrink(4.0), colour);
}

/// The strip a hidden panel leaves along its edge, at `rect`, with its pieces' `names`, running
/// upwards when `upright`.
pub(crate) fn edge_strip(
    ui: &egui::Ui,
    rect: egui::Rect,
    hovered: bool,
    names: String,
    upright: bool,
) {
    let fill = if hovered {
        colours::edge()
    } else {
        colours::panel()
    };
    ui.painter().rect_filled(rect, CONTROL_RADIUS, fill);
    let galley = ui
        .painter()
        .layout_no_wrap(names, super::small_font(), colours::quiet());
    let size = galley.size();
    let (position, angle) = if upright {
        (
            egui::pos2(
                rect.center().x - size.y / 2.0,
                rect.center().y + size.x / 2.0,
            ),
            -std::f32::consts::FRAC_PI_2,
        )
    } else {
        (rect.center() - size / 2.0, 0.0)
    };
    ui.painter()
        .add(egui::epaint::TextShape::new(position, galley, colours::quiet()).with_angle(angle));
}

/// A filled tile `size` big with a drawing above its name, marked as chosen when `chosen`: one
/// choice among several shown as pictures, as the view picker's views. `picture` draws in the
/// rectangle it is given, in the colour it is given.
pub(crate) fn picture_tile(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    chosen: bool,
    name: &str,
    picture: impl FnOnce(&egui::Painter, egui::Rect, egui::Color32),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let ink = colours::text();
    let painter = ui.painter();
    if chosen {
        super::chosen_mark(painter, rect);
    } else {
        let fill = if response.hovered() {
            colours::hover()
        } else {
            colours::control()
        };
        painter.rect_filled(rect, CONTROL_RADIUS, fill);
    }
    let room = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.min.y + 15.0),
        egui::vec2(32.0, 20.0),
    );
    picture(painter, room, ink);
    let at = egui::pos2(rect.center().x, rect.max.y - 4.0);
    painter.text(
        at,
        egui::Align2::CENTER_BOTTOM,
        name,
        super::caption_font(),
        ink,
    );
    response
}

/// A thin line along the top of `along`, between its rounded corners, filled from `from` to `to` (fractions of its
/// width), for a job's progress.
pub(crate) fn progress_line(ui: &egui::Ui, along: egui::Rect, from: f32, to: f32) {
    let along = along.shrink2(egui::vec2(f32::from(super::BAR_RADIUS), 0.0));
    let line = egui::Rect::from_min_size(along.left_top(), egui::vec2(along.width(), 3.0));
    let x = |f: f32| line.left() + line.width() * f.clamp(0.0, 1.0);
    let filled = egui::Rect::from_x_y_ranges(x(from)..=x(to), line.y_range());
    ui.painter().rect_filled(filled, 0.0, colours::text());
}

/// A round chip with a spinner and `label` over everything, its bottom right corner at `corner`,
/// solid and outlined: something is busy, and a click on it says more.
pub(crate) fn busy_chip(ctx: &egui::Context, corner: egui::Pos2, label: String) -> egui::Response {
    egui::Area::new(egui::Id::NULL.with("busy chip"))
        .order(egui::Order::Foreground)
        .fixed_pos(corner)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .show(ctx, |ui| {
            let words = super::small_font();
            let galley = ui.painter().layout_no_wrap(label, words, colours::text());
            let size = egui::vec2(galley.size().x + 34.0, galley.size().y + 8.0);
            let (chip, response) = ui.allocate_exact_size(size, egui::Sense::click());
            let round = size.y / 2.0;
            ui.painter().rect(
                chip,
                round,
                colours::panel(),
                colours::strong_line(super::LINE),
                egui::StrokeKind::Inside,
            );
            let spinner = egui::Rect::from_center_size(
                egui::pos2(chip.left() + 14.0, chip.center().y),
                egui::vec2(10.0, 10.0),
            );
            egui::Spinner::new().size(10.0).paint_at(ui, spinner);
            let at = egui::pos2(chip.left() + 24.0, chip.center().y - galley.size().y / 2.0);
            ui.painter().galley(at, galley, colours::text());
            response.on_hover_cursor(egui::CursorIcon::PointingHand)
        })
        .inner
}
