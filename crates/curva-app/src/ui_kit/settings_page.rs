//! Pages of settings, as Settings and Print show them: the pages' names down the left side, and
//! on a page rounded groups of rows, each a name (with a quiet note under it) and at the right the
//! control that sets it. Also the switch and the row to tick.

use super::{CONTROL_PAD, CONTROL_RADIUS, ITEM_GAP, LINE, ROW, ROW_GAP, colours};
use super::{
    SETTING_PAD, SETTING_ROW, SIDE_NAMES, SIDE_NAMES_LEAST, SWITCH, SWITCH_KNOB, TIGHT_GAP,
};
use crate::icons::panels::{PanelIcon, bar_icon};
use eframe::egui;

/// A page's name and icon, for [`side_pages`].
pub(crate) type SidePage = (String, PanelIcon);

/// The pages' names down the left with the page `add` draws beside them, scrolling down by itself;
/// in a panel too narrow for both, the names stand in rows above it. A `dialog` has the names on a
/// ground that reaches its edge, and over the page its name. Returns the name clicked, as an index
/// into `pages`.
pub(crate) fn side_pages(
    ui: &mut egui::Ui,
    pages: &[SidePage],
    chosen: usize,
    dialog: bool,
    add: impl FnOnce(&mut egui::Ui),
) -> Option<usize> {
    let mut clicked = None;
    let beside = if dialog { super::PAGE_PAD.x } else { ITEM_GAP };
    let page = |ui: &mut egui::Ui| {
        // Each page keeps its own place in its scrolling.
        ui.push_id(("page", chosen), |ui| {
            super::scroll(ui, super::Scroll::Down, |ui| {
                ui.set_max_width(ui.available_width() - beside);
                add(ui);
                if dialog {
                    ui.add_space(super::PAGE_PAD.y);
                }
            });
        });
    };
    if ui.available_width() < SIDE_NAMES_LEAST {
        ui.horizontal_wrapped(|ui| {
            for (index, (name, _)) in pages.iter().enumerate() {
                if super::tab(ui, index == chosen, name.clone()).clicked() {
                    clicked = Some(index);
                }
            }
        });
        ui.add_space(ROW_GAP);
        page(ui);
        return clicked;
    }
    let all = ui.available_rect_before_wrap();
    let (mut names, mut rest) = all.split_left_right_at_x(all.min.x + SIDE_NAMES);
    if dialog {
        let round = super::PANEL_RADIUS;
        let corners = egui::CornerRadius {
            nw: round,
            sw: round,
            ne: 0,
            se: 0,
        };
        ui.painter().rect_filled(names, corners, colours::control());
        names = names.shrink2(super::SIDE_NAMES_PAD);
        page_name(ui, rest, pages.get(chosen).map_or("", |(name, _)| name));
        rest.min.y += super::DIALOG_HEAD;
    }
    let mut side = ui.new_child(egui::UiBuilder::new().id_salt("names").max_rect(names));
    side.spacing_mut().item_spacing.y = TIGHT_GAP;
    for (index, entry) in pages.iter().enumerate() {
        if side_name(&mut side, entry, index == chosen).clicked() {
            clicked = Some(index);
        }
    }
    let rest = rest.with_min_x(rest.min.x + super::PAGE_PAD.x);
    let mut side = ui.new_child(egui::UiBuilder::new().id_salt("page").max_rect(rest));
    page(&mut side);
    // It fills the panel, whatever either side scrolls.
    super::with_hidden_height(ui, |ui| ui.advance_cursor_after_rect(all));
    clicked
}

/// The name of the page over it, in a dialog's head.
fn page_name(ui: &egui::Ui, page: egui::Rect, name: &str) {
    let at = page.min + egui::vec2(super::PAGE_PAD.x, super::DIALOG_HEAD / 2.0);
    let font = super::semibold(super::DIALOG_TITLE);
    let middle = egui::Align2::LEFT_CENTER;
    ui.painter().text(at, middle, name, font, colours::text());
}

/// One name down the left of [`side_pages`], its icon before it.
fn side_name(ui: &mut egui::Ui, (name, icon): &SidePage, chosen: bool) -> egui::Response {
    let size = egui::vec2(ui.available_width(), super::SIDE_NAME);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if chosen {
        super::chosen_mark_inside(ui.painter(), rect, CONTROL_RADIUS);
    } else if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    let left = rect.min.x + super::SIDE_NAME_PAD;
    let mark = egui::Rect::from_min_size(
        egui::pos2(left, rect.center().y - super::BAR_ICON / 2.0),
        egui::Vec2::splat(super::BAR_ICON),
    );
    bar_icon(ui.painter(), mark, *icon, colours::text());
    let words = super::galley(ui, name.clone(), super::title_font());
    let at = egui::pos2(
        mark.max.x + super::SIDE_NAME_GAP,
        rect.center().y - words.size().y / 2.0,
    );
    ui.painter().galley(at, words, colours::text());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, chosen, name));
    crate::ui_checks::note_spot(ui.ctx(), ("page", name), rect);
    response
}

/// A rounded group of rows (see [`setting`]) under its quiet `title`.
pub(crate) fn setting_group<R>(
    ui: &mut egui::Ui,
    title: impl Into<String>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(super::SETTING_TITLE_ABOVE);
    let words = egui::RichText::new(title)
        .font(super::small_font())
        .color(colours::quiet());
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: super::SETTING_TITLE.x as i8,
            ..egui::Margin::ZERO
        })
        .show(ui, |ui| ui.label(words));
    ui.add_space(super::SETTING_TITLE.y);
    setting_rows(ui, add)
}

/// A rounded group of rows (see [`setting`]) with no name over it.
pub(crate) fn setting_rows<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(colours::control())
        .corner_radius(super::SETTING_RADIUS)
        .inner_margin(egui::vec2(SETTING_PAD, 0.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let gaps = ui.spacing().item_spacing;
            ui.spacing_mut().item_spacing.y = 0.0;
            let out = ui.push_id("rows", |ui| {
                let out = add(ui);
                ui.spacing_mut().item_spacing = gaps;
                out
            });
            out.inner
        })
        .inner
}

/// A row of a [`setting_group`]: its `name`, with a quiet `note` under it, and at the right the
/// control `add` draws. A control too wide to stand beside the name goes under it.
pub(crate) fn setting<R>(
    ui: &mut egui::Ui,
    name: &str,
    note: Option<&str>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let id = ui.scope_id().with(("setting", name));
    let before = ui.data(|data| data.get_temp::<egui::Vec2>(id));
    let size = before.unwrap_or(egui::vec2(ui.available_width() / 2.0, ROW));
    let width = ui.available_width();
    let title = super::galley(ui, name.to_owned(), super::title_font());
    let beside = title.size().x + ITEM_GAP + size.x <= width;
    let room = if beside {
        width - size.x - 2.0 * ITEM_GAP
    } else {
        width
    };
    let note = note.map(|note| {
        ui.painter().layout(
            note.to_owned(),
            super::caption_font(),
            colours::quiet(),
            room.max(title.size().x),
        )
    });
    let words = title.size().y + note.as_ref().map_or(0.0, |note| note.size().y);
    let inside = if beside {
        words.max(size.y)
    } else {
        words + ROW_GAP + size.y
    };
    let first = ui.min_rect().height() <= 0.0;
    let height = (inside + 2.0 * ROW_GAP).max(SETTING_ROW);
    let (rect, row) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    if !first {
        ui.painter()
            .hline(rect.x_range(), rect.min.y, (LINE, colours::edge()));
    }
    let named = name.to_owned();
    row.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &named));
    let top = if beside {
        rect.center().y - words / 2.0
    } else {
        rect.min.y + ROW_GAP
    };
    let below = top + title.size().y;
    ui.painter()
        .galley(egui::pos2(rect.min.x, top), title, colours::text());
    if let Some(note) = note {
        ui.painter()
            .galley(egui::pos2(rect.min.x, below), note, colours::quiet());
    }
    let place = if beside {
        egui::Align2::RIGHT_CENTER.align_size_within_rect(size, rect)
    } else {
        egui::Rect::from_min_size(egui::pos2(rect.min.x, top + words + ROW_GAP), size)
    };
    crate::ui_checks::note_spot(ui.ctx(), ("setting", name), place);
    let mut control = egui::UiBuilder::new()
        .id_salt(("control", name))
        .max_rect(place)
        .layout(egui::Layout::left_to_right(egui::Align::Center));
    // Its size is known once it has been drawn: until then it is not shown.
    if before.is_none() {
        control = control.invisible();
    }
    let mut control = ui.new_child(control);
    control.spacing_mut().item_spacing = egui::vec2(ITEM_GAP, ROW_GAP);
    let out = add(&mut control);
    let took = control.min_rect().size();
    if before.is_none_or(|before| (before - took).length() > 0.5) {
        ui.data_mut(|data| data.insert_temp(id, took));
        ui.request_discard("a setting's control has another size");
    }
    out
}

/// A row of a [`setting_group`] that is all controls, with the line above it.
pub(crate) fn plain_row(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let first = ui.min_rect().height() <= 0.0;
    let top = ui.cursor().min;
    if !first {
        let across = egui::Rangef::new(top.x, top.x + ui.available_width());
        ui.painter().hline(across, top.y, (LINE, colours::edge()));
    }
    ui.add_space(ROW_GAP);
    ui.horizontal(add);
    ui.add_space(ROW_GAP);
}

/// The usual gap between rows, for free contents inside a [`setting_group`].
pub(crate) fn rows_apart(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing.y = 2.0 * ROW_GAP;
}

/// A row that says something, with nothing to set.
pub(crate) fn setting_note(ui: &mut egui::Ui, words: impl Into<String>) {
    ui.add_space(ROW_GAP);
    ui.label(super::quiet(words));
    ui.add_space(ROW_GAP);
}

/// Something that is on or off, set at once: a knob that slides across. `name` is for screen
/// readers, as the row beside it says it on screen. The response says `changed` when it did.
pub(crate) fn switch(ui: &mut egui::Ui, on: &mut bool, name: &str) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(SWITCH, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let at = super::glide(
        ui.ctx(),
        response.id.with("knob"),
        if *on { 1.0 } else { 0.0 },
        super::QUICK_TIME,
    );
    let round = super::round_ends(SWITCH.y);
    ui.painter().rect_filled(rect, round, colours::hover());
    let line = egui::StrokeKind::Inside;
    ui.painter()
        .rect_stroke(rect, round, colours::strong_line(LINE), line);
    let ground = colours::on().gamma_multiply(at);
    ui.painter().rect_filled(rect, round, ground);
    let inset = (SWITCH.y - SWITCH_KNOB) / 2.0;
    let from = rect.min.x + inset + SWITCH_KNOB / 2.0;
    let way = SWITCH.x - 2.0 * inset - SWITCH_KNOB;
    let knob = colours::mix(colours::quiet(), colours::on_text(), at);
    let centre = egui::pos2(from + way * at, rect.center().y);
    ui.painter().circle_filled(centre, SWITCH_KNOB / 2.0, knob);
    let shown = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, shown, name));
    response
}

/// A row with a [`switch`] for `name`. Returns whether it changed.
pub(crate) fn setting_switch(
    ui: &mut egui::Ui,
    on: &mut bool,
    name: &str,
    note: Option<&str>,
) -> bool {
    setting(ui, name, note, |ui| switch(ui, on, name).changed())
}

/// A whole row to tick, as each sheet to print: a tick when it is on, then its name.
pub(crate) fn tick_row(ui: &mut egui::Ui, on: &mut bool, name: &str) -> egui::Response {
    numbered_tick_row(ui, on, None, name)
}

/// A row to tick with a number before its name, as a sheet's: the number stands out, the name
/// after it is quiet.
pub(crate) fn numbered_tick_row(
    ui: &mut egui::Ui,
    on: &mut bool,
    number: Option<&str>,
    name: &str,
) -> egui::Response {
    let size = egui::vec2(ui.available_width(), super::TICK_ROW);
    let (rect, mut response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    let left = rect.min.x + CONTROL_PAD;
    let mark = egui::Rect::from_min_size(
        egui::pos2(left, rect.center().y - SWITCH_KNOB / 2.0),
        egui::Vec2::splat(SWITCH_KNOB),
    );
    let round = super::TICK_RADIUS;
    if *on {
        ui.painter().rect_filled(mark, round, colours::on());
        let stroke = egui::Stroke::new(super::MARK, colours::on_text());
        super::tick_mark(ui.painter(), mark.center(), stroke);
    } else {
        let line = egui::Stroke::new(super::TICK_LINE, colours::quiet());
        ui.painter()
            .rect_stroke(mark, round, line, egui::StrokeKind::Inside);
    }
    let mut words = egui::text::LayoutJob::default();
    let number = number.filter(|number| !number.is_empty());
    if let Some(number) = number {
        let format = egui::TextFormat::simple(super::sheet_number_font(), colours::text());
        words.append(number, 0.0, format);
    }
    let (room, ink) = match number {
        Some(_) => (super::NUMBER_GAP, colours::quiet()),
        None => (0.0, colours::text()),
    };
    let format = egui::TextFormat::simple(super::title_font(), ink);
    words.append(name, room, format);
    words.wrap = egui::text::TextWrapping::truncate_at_width(
        rect.max.x - mark.max.x - ITEM_GAP - CONTROL_PAD,
    );
    let words = ui.painter().layout_job(words);
    let at = egui::pos2(
        mark.max.x + super::SIDE_NAME_GAP,
        rect.center().y - words.size().y / 2.0,
    );
    ui.painter().galley(at, words, colours::text());
    let shown = *on;
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, shown, name));
    crate::ui_checks::note_spot(ui.ctx(), ("tick", name), rect);
    response
}

/// The head of the About page: Curva's mark, bare, its name and version, and one line.
pub(crate) fn about_heading(
    ui: &mut egui::Ui,
    mark: Option<&egui::TextureHandle>,
    name: String,
    line: String,
) {
    ui.vertical_centered(|ui| {
        ui.add_space(ITEM_GAP);
        if let Some(mark) = mark {
            let size = egui::Vec2::splat(super::ABOUT_MARK);
            ui.add(egui::Image::new(mark).fit_to_exact_size(size));
        }
        super::heading(ui, name);
        ui.label(super::quiet(line));
        ui.add_space(ITEM_GAP);
    });
}

/// Two parts side by side, `left` as wide as Print's sheets; one under the other in a panel too
/// narrow for both, leaving `foot` free under them. Both draw from `what`.
pub(crate) fn two_sides<T>(
    ui: &mut egui::Ui,
    what: &mut T,
    foot: f32,
    left: impl FnOnce(&mut egui::Ui, &mut T),
    right: impl FnOnce(&mut egui::Ui, &mut T),
) {
    let narrow = ui.available_width() < super::PRINT_SIDE_LEAST;
    let mut all = ui.available_rect_before_wrap();
    all.max.y = (all.max.y - foot).max(all.min.y);
    if narrow {
        // One under the other, scrolling over the foot, which stays in sight.
        let mut one = ui.new_child(egui::UiBuilder::new().id_salt("one").max_rect(all));
        super::scroll(&mut one, super::Scroll::Down, |ui| {
            left(ui, what);
            ui.add_space(ITEM_GAP);
            right(ui, what);
        });
        ui.advance_cursor_after_rect(all);
        return;
    }
    let (near, far) = all.split_left_right_at_x(all.min.x + super::PRINT_SIDE);
    let mut side = ui.new_child(egui::UiBuilder::new().id_salt("left").max_rect(near));
    super::with_hidden_height(&mut side, |ui| {
        super::scroll(ui, super::Scroll::Down, |ui| left(ui, what));
    });
    let far = far.with_min_x(far.min.x + super::PRINT_SIDES_APART);
    right(
        &mut ui.new_child(egui::UiBuilder::new().id_salt("right").max_rect(far)),
        what,
    );
    ui.advance_cursor_after_rect(all);
}

/// "1 / 2" between two arrows, in the middle: steps through `count` pages, round from the last to
/// the first. Returns the page to go to.
pub(crate) fn step_through(ui: &mut egui::Ui, at: usize, count: usize) -> Option<usize> {
    if count < 2 {
        return None;
    }
    let mut to = None;
    let (row, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), egui::Sense::hover());
    let words = super::galley(ui, format!("{} / {count}", at + 1), super::title_font());
    let half = words.size().x / 2.0 + ITEM_GAP + ROW / 2.0;
    ui.painter()
        .galley(row.center() - words.size() / 2.0, words, colours::text());
    for (name, way, side, next) in [
        ("previous", super::LEFT, -half, (at + count - 1) % count),
        ("next", super::RIGHT, half, (at + 1) % count),
    ] {
        let centre = row.center() + egui::vec2(side, 0.0);
        let place = egui::Rect::from_center_size(centre, egui::Vec2::splat(ROW));
        let id = ui.scope_id().with(name);
        let response = ui.interact(place, id, egui::Sense::click());
        if response.hovered() {
            super::hover_wash_round(ui.painter(), place);
        }
        let stroke = egui::Stroke::new(super::MARK, colours::text());
        super::chevron(ui.painter(), centre, way, stroke);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        crate::ui_checks::note_spot(ui.ctx(), ("print", name), place);
        if response.clicked() {
            to = Some(next);
        }
    }
    to
}
