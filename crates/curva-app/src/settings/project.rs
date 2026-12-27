//! The project's details in Settings, General: its name, which the standard title block shows, its
//! number, and its author and subject. They are the document texts `Project`, `ProjectNumber`,
//! `Author` and `Subject`, kept in the model's file.

use super::Say;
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
pub(super) fn rows(
    ui: &mut egui::Ui,
    doc: &mut Document,
    typing: &mut Option<(usize, String)>,
    say: &Say<'_>,
) {
    ui_kit::section(ui, say("ui.settings.project"));
    for (at, (key, label)) in DETAILS.into_iter().enumerate() {
        let held = doc.state().document_text.get(key).cloned();
        let held = held.unwrap_or_default();
        let being_typed = typing.take_if(|(row, _)| *row == at);
        let mut typed = being_typed.map_or_else(|| held.clone(), |(_, typed)| typed);
        let field = ui_kit::form_row(ui, say(label), |ui| {
            let room = ui.available_width();
            ui.add(ui_kit::field(&mut typed).desired_width(room))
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
    revisions(ui, doc, say);
}

/// The document's revision list as a plain table: number, date, description, and whether it is
/// issued. Ticking issued locks the revision; unticking unlocks it (`doc_revisions.rs`).
fn revisions(ui: &mut egui::Ui, doc: &mut Document, say: &Say<'_>) {
    ui_kit::section(ui, say("ui.settings.revisions"));
    let list: Vec<(String, String, String, bool)> = doc
        .document_revisions()
        .iter()
        .map(|r| (r.number.clone(), r.date.clone(), r.description.clone(), r.issued))
        .collect();
    if list.is_empty() {
        ui.label(say("ui.settings.revisions_none"));
        return;
    }
    egui::Grid::new("document revisions").show(ui, |ui| {
        ui.label(say("ui.settings.revision_number"));
        ui.label(say("ui.settings.revision_date"));
        ui.label(say("ui.settings.revision_description"));
        ui.label(say("ui.settings.revision_issued"));
        ui.end_row();
        for (number, date, description, issued) in list {
            ui.label(number.as_str());
            ui.label(date.as_str());
            ui.label(description.as_str());
            let mut flag = issued;
            if ui.checkbox(&mut flag, "").changed() {
                let before = doc.state().clone();
                let _ = doc.set_revision_issued(&number, flag);
                doc.record_change(before);
            }
            ui.end_row();
        }
    });
}
