//! The project's details in Settings, General: its name, which the standard title block shows, its
//! number, and its author and subject. They are the document texts `Project`, `ProjectNumber`,
//! `Author` and `Subject`, kept in the model's file.

use crate::settings_general::Say;
use crate::*;

/// Each detail's document text, and the key of its label.
const DETAILS: [(&str, &str); 7] = [
    ("Project", "ui.settings.project_name"),
    ("ProjectNumber", "ui.settings.project_number"),
    ("DrawnBy", "ui.settings.drawn_by"),
    ("CheckedBy", "ui.settings.checked_by"),
    ("Author", "ui.settings.author"),
    ("Subject", "ui.settings.subject"),
    ("North", "ui.settings.north"),
];

/// The rows of the project's details. `typing` is the row being typed in and what is typed: it goes
/// into the model when the field is left, as one undo step, and Escape leaves the model as it was.
pub(crate) fn rows(
    ui: &mut egui::Ui,
    doc: &mut Document,
    typing: &mut Option<(usize, String)>,
    say: &Say<'_>,
) {
    for (at, (key, label)) in DETAILS.into_iter().enumerate() {
        let held = doc.state().document_text.get(key).cloned();
        let held = held.unwrap_or_default();
        let being_typed = typing.take_if(|(row, _)| *row == at);
        let mut typed = being_typed.map_or_else(|| held.clone(), |(_, typed)| typed);
        let field = ui_kit::setting(ui, &say(label), None, |ui| {
            ui.add(ui_kit::field(&mut typed).desired_width(ui_kit::PROJECT_FIELD))
        });
        ui_checks::note_spot(ui.ctx(), ("project", key), field.rect);
        // Asked of the memory: `has_focus` is false while another window is in front, and what is
        // typed must outlast a look at one.
        if ui.memory(|memory| memory.has_focus(field.id)) {
            *typing = Some((at, typed));
        } else if field.lost_focus()
            && typed.trim() != held
            && !ui.input(|input| input.key_pressed(egui::Key::Escape))
        {
            let before = doc.state().clone();
            doc.set_document_text(key, typed.trim());
            doc.record_change(before);
        }
    }
}
