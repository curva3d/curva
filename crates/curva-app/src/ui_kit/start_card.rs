//! The card on an empty model: a title and a line, buttons with the first one filled, and the
//! files opened last.

use super::{BAR_ICON, CHIP_GAP, CONTROL_PAD, ITEM_GAP, ROW_GAP, SETTING_ROW, START_CARD, colours};
use eframe::egui;

/// What the card says.
pub(crate) struct StartWords {
    pub(crate) title: String,
    pub(crate) line: String,
    /// The buttons, the first one filled.
    pub(crate) buttons: [String; 3],
}

/// A file on the card: its name, its folder's name, when it was last open, and its whole path.
pub(crate) struct StartFile {
    pub(crate) name: String,
    pub(crate) folder: String,
    pub(crate) when: String,
    pub(crate) path: String,
}

/// What was clicked, as an index.
pub(crate) enum StartPressed {
    Button(usize),
    File(usize),
}

/// The card with its middle at `place`, `seen` from 0, not there, to 1.
pub(crate) fn start_card(
    ctx: &egui::Context,
    place: egui::Pos2,
    glass: bool,
    seen: f32,
    words: &StartWords,
    files: &[StartFile],
) -> Option<StartPressed> {
    let id = egui::Id::NULL.with("start card");
    let before = ctx.memory(|memory| memory.area_rect(id));
    let mut pressed = None;
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .pivot(egui::Align2::CENTER_CENTER)
        .fixed_pos(place)
        .show(ctx, |ui| {
            if let Some(rect) = before.filter(|_| glass && seen >= 1.0) {
                super::glass_backdrop(ui, rect, super::PANEL_RADIUS);
            }
            ui.set_opacity(seen);
            super::panel_frame_for(glass, 0.0)
                .inner_margin(super::DIALOG_PAD)
                .show(ui, |ui| {
                    ui.set_width(START_CARD - 2.0 * f32::from(super::DIALOG_PAD));
                    ui.label(egui::RichText::new(&words.title).font(super::title_bold()));
                    ui.label(super::quiet(&words.line));
                    ui.add_space(ROW_GAP);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = CHIP_GAP;
                        for (index, word) in words.buttons.iter().enumerate() {
                            let button = if index == 0 {
                                super::main_button(ui, true, word)
                            } else {
                                ui.button(word)
                            };
                            let spot = ["first", "second", "third"][index];
                            crate::ui_checks::note_spot(ui.ctx(), ("start", spot), button.rect);
                            if button.clicked() {
                                pressed = Some(StartPressed::Button(index));
                            }
                        }
                    });
                    if !files.is_empty() {
                        ui.separator();
                    }
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, file) in files.iter().enumerate() {
                        if file_row(ui, file).clicked() {
                            pressed = Some(StartPressed::File(index));
                        }
                    }
                });
        });
    pressed
}

/// A file's row: its name, its folder quieter after it, and when at the right.
fn file_row(ui: &mut egui::Ui, file: &StartFile) -> egui::Response {
    let size = egui::vec2(ui.available_width(), SETTING_ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    let middle = rect.center().y;
    let left = rect.min.x + CONTROL_PAD;
    let mark = egui::Rect::from_center_size(
        egui::pos2(left + BAR_ICON / 2.0, middle),
        egui::Vec2::splat(BAR_ICON),
    );
    let icon = crate::icons::panels::solid_view;
    crate::icons::panels::bar_icon(ui.painter(), mark, icon, colours::quiet());
    let when = super::galley(ui, file.when.clone(), super::title_font());
    let end = rect.max.x - CONTROL_PAD - when.size().x;
    let at = egui::pos2(end, middle - when.size().y / 2.0);
    ui.painter().galley(at, when, colours::quiet());
    let mut words = egui::text::LayoutJob::default();
    let format = |ink| egui::TextFormat::simple(super::title_font(), ink);
    words.append(&file.name, 0.0, format(colours::text()));
    words.append(&file.folder, ITEM_GAP, format(colours::quiet()));
    let start = mark.max.x + ITEM_GAP;
    words.wrap = egui::text::TextWrapping::truncate_at_width(end - ITEM_GAP - start);
    let words = ui.painter().layout_job(words);
    let at = egui::pos2(start, middle - words.size().y / 2.0);
    ui.painter().galley(at, words, colours::text());
    crate::ui_checks::note_spot(ui.ctx(), ("start", &file.name), rect);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &file.name));
    super::described(response, || file.path.clone().into())
}
