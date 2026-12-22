//! Dialogs: one look for every question and every set of options Curva asks for in the middle of
//! the window, such as a format's import or export options, the mesh settings, getting a model
//! back after a crash, or an agent asking leave. The question at the top, in bold, the
//! contents, then the buttons in a row at the bottom right, in the order of the system, the main
//! one filled. Escape answers with the last button, which is Cancel or its like.

use super::{CONTROL_PAD, DIALOG_NARROWEST, DIALOG_WIDEST, ITEM_GAP, ROW, ROW_GAP, colours};
use eframe::egui;

/// A button in a dialog's row: its words, and whether it is the main answer.
pub(crate) struct Choice {
    pub(crate) word: String,
    pub(crate) main: bool,
}

/// The main answer, such as OK or Import, filled.
pub(crate) fn main_choice(word: String) -> Choice {
    Choice { word, main: true }
}

/// Another answer, such as Cancel.
pub(crate) fn other_choice(word: String) -> Choice {
    Choice { word, main: false }
}

/// A dialog in the middle of the window titled `title`, its contents drawn by `contents` and
/// `choices` as buttons along its bottom: given with the main one first and Cancel last, and put in
/// the order of the system. Returns the button
/// clicked, as an index into `choices`; Return answers with the main one, Escape or a click
/// outside with the last.
pub(crate) fn dialog(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    choices: &[Choice],
    contents: impl FnOnce(&mut egui::Ui),
) -> Option<usize> {
    let mut answer = None;
    let main = choices.iter().position(|c| c.main);
    let last = choices.len().checked_sub(1);
    // Modal: the window dims behind it and takes no clicks until it is answered (Apple's
    // guidelines; owner, 23 November 2026). Always solid, so the question reads clearly.
    let shown = egui::Modal::new(egui::Id::NULL.with(("dialog", id)))
        .frame(super::panel_frame_for(false, 0.0).inner_margin(super::DIALOG_PAD))
        .backdrop_color(colours::backdrop())
        .show(ctx, |ui| {
            ui.set_min_width(DIALOG_NARROWEST);
            ui.set_max_width(DIALOG_WIDEST);
            ui.label(egui::RichText::new(title).font(super::title_bold()));
            ui.add_space(ROW_GAP);
            contents(ui);
            ui.add_space(ITEM_GAP);
            let (apart, order) = System::HERE.order(choices.len());
            let at_end = egui::Layout::right_to_left(egui::Align::Center);
            ui.with_layout(at_end, |ui| {
                let mut button = |ui: &mut egui::Ui, index: usize| {
                    let key = match index {
                        index if Some(index) == main => Some("Return"),
                        index if Some(index) == last => Some("Esc"),
                        _ => None,
                    };
                    if choice_button(ui, id, index, &choices[index], key).clicked() {
                        answer = Some(index);
                    }
                };
                for index in order.into_iter().rev() {
                    button(ui, index);
                }
                if let Some(index) = apart {
                    let at_start = egui::Layout::left_to_right(egui::Align::Center);
                    ui.with_layout(at_start, |ui| button(ui, index));
                }
            });
        });
    // Escape or a click on the dimmed window answers with the last button, Return with the main.
    if answer.is_none() && shown.should_close() {
        answer = last;
    }
    let typing = ctx.text_edit_focused();
    if answer.is_none() && !typing && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
        answer = main;
    }
    answer
}

/// The system Curva runs on, whose order a dialog's buttons follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum System {
    Windows,
    Mac,
    Linux,
}

impl System {
    const HERE: Self = if cfg!(target_os = "windows") {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };

    /// Where each of `count` answers goes, given as Windows orders them: the main one first and
    /// Cancel last. Windows keeps that order; elsewhere the main answer is at the right end, and on
    /// a Mac the second of three (Don't Save) stands apart at the left, as the first of the pair
    /// returned; then the others from the left.
    fn order(self, count: usize) -> (Option<usize>, Vec<usize>) {
        match self {
            Self::Windows => (None, (0..count).collect()),
            Self::Mac if count == 3 => (Some(1), vec![2, 0]),
            Self::Mac | Self::Linux => (None, (0..count).rev().collect()),
        }
    }
}

/// One answer's button in the row, noted for the checks.
fn choice_button(
    ui: &mut egui::Ui,
    dialog: &str,
    index: usize,
    choice: &Choice,
    key: Option<&str>,
) -> egui::Response {
    let label = with_key(ui, &choice.word, key, choice.main);
    let button = if choice.main {
        main_button_job(ui, label)
    } else {
        ui.add(egui::Button::new(label).min_size(button_size()))
    };
    let name = ["first", "second", "third"].get(index).copied();
    crate::ui_checks::note_spot(ui.ctx(), (dialog, name.unwrap_or("other")), button.rect);
    button
}

/// The one filled button of a panel, such as Print's: what it does in words.
pub(crate) fn main_button(ui: &mut egui::Ui, enabled: bool, word: &str) -> egui::Response {
    let label = with_key(ui, word, None, true);
    ui.add_enabled_ui(enabled, |ui| main_button_job(ui, label))
        .inner
}

/// A button's words with, quieter and smaller after them, the key that presses it.
/// `filled` when it is on the main answer's filled ground.
fn with_key(ui: &egui::Ui, word: &str, key: Option<&str>, filled: bool) -> egui::text::LayoutJob {
    let (words, keys) = if filled {
        (colours::on_text(), colours::on_text())
    } else {
        (colours::text(), colours::quiet())
    };
    let font = egui::TextStyle::Button.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    let format = |font_id, color| egui::TextFormat {
        font_id,
        color,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(word, 0.0, format(font, words));
    if let Some(key) = key {
        job.append(key, 8.0, format(super::caption_font(), keys));
    }
    job
}

/// The least a dialog's button takes, so short words still make a button worth aiming at.
fn button_size() -> egui::Vec2 {
    egui::vec2(72.0, ROW)
}

/// The main answer's button with `label` (words and key), filled, as something switched on is.
fn main_button_job(ui: &mut egui::Ui, label: egui::text::LayoutJob) -> egui::Response {
    ui.add(
        egui::Button::new(label)
            .fill(colours::on())
            .stroke(egui::Stroke::NONE)
            .min_size(button_size() + egui::vec2(CONTROL_PAD, 0.0)),
    )
}

/// A button for an action that destroys something, such as Delete Layer: its words in red, so it
/// never reads as the safe choice (Apple's guidelines; owner, 23 November 2026).
pub(crate) fn danger_button(ui: &mut egui::Ui, word: impl Into<String>) -> egui::Response {
    ui.add(egui::Button::new(
        egui::RichText::new(word).color(colours::danger()),
    ))
}

/// An item in a menu: its words, and on the right, quieter, the keys that do the same. Dimmed
/// and inert while it cannot act, so people can still see it is there.
pub(crate) fn menu_item(
    ui: &mut egui::Ui,
    enabled: bool,
    word: String,
    keys: Option<&str>,
) -> egui::Response {
    let name = crate::ui_checks::recording().then(|| word.clone());
    let mut button = egui::Button::new(word).min_size(egui::vec2(super::MENU_WIDTH, ROW));
    if let Some(keys) = keys {
        button = button.shortcut_text(keys);
    }
    // Its words start where those of a choice do, in a menu with both.
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding.x = CONTROL_PAD;
            ui.add_enabled(enabled, button)
        })
        .inner;
    if let Some(name) = name {
        crate::ui_checks::note_spot(ui.ctx(), ("menu", &name), response.rect);
    }
    response
}

/// An item in a menu that opens a menu of its own, its words in line with those of the others.
pub(crate) fn menu_more<R>(
    ui: &mut egui::Ui,
    word: String,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = CONTROL_PAD;
        ui.menu_button(word, contents).inner
    })
    .inner
}

/// One of several choices in a menu, marked when it is the one `chosen`.
pub(crate) fn menu_choice(ui: &mut egui::Ui, chosen: bool, word: &str) -> egui::Response {
    let size = egui::vec2(super::MENU_WIDTH, ROW);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if chosen {
        super::chosen_mark(ui.painter(), rect);
    } else if response.hovered() {
        super::hover_wash(ui.painter(), rect);
    }
    ui.painter().text(
        rect.left_center() + egui::vec2(super::CONTROL_PAD, 0.0),
        egui::Align2::LEFT_CENTER,
        word,
        egui::TextStyle::Button.resolve(ui.style()),
        super::colours::text(),
    );
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItemRadio, true, chosen, word));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_follow_the_order_of_each_system() {
        // Save, Don't save, Cancel.
        assert_eq!(System::Windows.order(3), (None, vec![0, 1, 2]));
        assert_eq!(System::Mac.order(3), (Some(1), vec![2, 0]));
        assert_eq!(System::Linux.order(3), (None, vec![2, 1, 0]));
        assert_eq!(System::Mac.order(2), (None, vec![1, 0]));
    }
}
