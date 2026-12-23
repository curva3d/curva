//! The Views panel: the saved views, each with its name to change in place and a button to place it
//! on the open sheet. Each change is one undo step.

use crate::*;
use curva_kernel::Curve;
use eframe::egui;

/// The frame a placed view gets, in sheet units, at the sheet's top left. The person can move or
/// size it afterwards.
const FRAME: [[f64; 3]; 4] = [
    [20.0, 20.0, 0.0],
    [120.0, 20.0, 0.0],
    [120.0, 100.0, 0.0],
    [20.0, 100.0, 0.0],
];

impl Curva {
    /// The saved views, one row each. A view can be placed only while a sheet is open.
    pub(crate) fn views_list_panel(&mut self, ui: &mut egui::Ui) {
        let rows: Vec<(u64, String)> = self
            .doc
            .views()
            .iter()
            .map(|view| (view.id, view.name.clone()))
            .collect();
        if rows.is_empty() {
            let text = self.text.render(&Message::new("ui.views.none"));
            ui.label(text);
            return;
        }
        let sheet = self.doc.space();
        for (id, name) in rows {
            self.view_row(ui, id, name, sheet);
        }
        if sheet.is_none() {
            let text = self.text.render(&Message::new("ui.views.no_sheet"));
            ui.label(text);
        }
    }

    /// One view: its name, changed when the field loses focus, and its placement button.
    fn view_row(&mut self, ui: &mut egui::Ui, id: u64, name: String, sheet: Option<u64>) {
        ui.horizontal(|ui| {
            // The text being typed is kept by the view's id, so it survives a rename.
            let key = ui.id().with(("view_name", id));
            let mut text: String = ui
                .data(|data| data.get_temp(key))
                .unwrap_or_else(|| name.clone());
            let field = ui.add(egui::TextEdit::singleline(&mut text).desired_width(180.0));
            if field.lost_focus() && text.trim() != name {
                let new = text.trim().to_owned();
                text = if self.rename_view_to(&name, &new) {
                    new
                } else {
                    name.clone()
                };
            }
            ui.data_mut(|data| data.insert_temp(key, text));
            let label = self.text.render(&Message::new("ui.views.place"));
            let place = ui.add_enabled(sheet.is_some(), egui::Button::new(label));
            if place.clicked() {
                if let Some(sheet) = sheet {
                    self.place_view(id, &name, sheet);
                }
            }
            // The row's actions take the view's current name, which a rename this frame may have changed.
            let current = self
                .doc
                .view_by_id(id)
                .map_or_else(|| name.clone(), |view| view.name.clone());
            if ui
                .button(self.text.render(&Message::new("ui.views.update")))
                .clicked()
            {
                self.update_view(&current);
            }
            if ui
                .button(self.text.render(&Message::new("ui.views.duplicate")))
                .clicked()
            {
                self.duplicate_view_named(&current);
            }
            if ui
                .button(self.text.render(&Message::new("ui.views.delete")))
                .clicked()
            {
                self.delete_view_named(&current);
            }
        });
    }

    /// Renames a view as one undo step. An empty name, or one another view has, is refused with a
    /// line on the command line. Returns whether the view was renamed.
    fn rename_view_to(&mut self, old: &str, new: &str) -> bool {
        if new.is_empty() || (new != old && self.doc.saved_view(new).is_some()) {
            self.view_note("error.view_rename", Vec::new());
            return false;
        }
        let mut renamed = false;
        self.undoable(|doc| renamed = doc.rename_view(old, new));
        if !renamed {
            self.view_note("error.view_rename", Vec::new());
        }
        renamed
    }

    /// Places a view on the open sheet in a new frame, as one undo step. If the view cannot be
    /// placed, the frame is taken away again and the command line says so.
    fn place_view(&mut self, view: u64, name: &str, sheet: u64) {
        let mut placed = false;
        self.undoable(|doc| {
            let Ok(outline) = Curve::polyline(FRAME.to_vec(), true) else {
                return;
            };
            let frame = doc.add(outline);
            placed = doc.place_view_on_layout(view, sheet, frame).is_ok();
            if !placed {
                doc.remove(&[frame]);
            }
        });
        if placed {
            self.view_note("done.view_placed", vec![name.to_owned()]);
        } else {
            self.view_note("error.view_place", vec![name.to_owned()]);
        }
    }

    /// Copies a view under a new name, as one undo step, and says the copy's name.
    fn duplicate_view_named(&mut self, name: &str) {
        let mut copy = None;
        self.undoable(|doc| copy = doc.duplicate_view(name));
        match copy {
            Some(copy) => self.view_note("done.view_copied", vec![copy]),
            None => self.view_note("error.view_copy", vec![name.to_owned()]),
        }
    }

    /// Deletes a view, as one undo step. The line on the command line names the sheets it was on: their
    /// details keep their picture but show no view.
    fn delete_view_named(&mut self, name: &str) {
        let sheets = self
            .doc
            .saved_view(name)
            .map(|view| self.doc.sheets_showing_view(view.id))
            .unwrap_or_default();
        let mut deleted = false;
        self.undoable(|doc| deleted = doc.delete_view(name));
        if !deleted {
            self.view_note("error.view_delete", vec![name.to_owned()]);
        } else if sheets.is_empty() {
            self.view_note("done.view_deleted", vec![name.to_owned()]);
        } else {
            self.view_note(
                "done.view_deleted_on",
                vec![name.to_owned(), sheets.join(", ")],
            );
        }
    }

    /// Says a line on the command line, in the words of its key.
    fn view_note(&mut self, key: &'static str, args: Vec<String>) {
        let line = self.text.render(&Message::with(key, args));
        self.processor.note(line);
    }
}
