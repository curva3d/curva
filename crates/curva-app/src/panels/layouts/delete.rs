//! Deleting a layout that holds views: the question first, then the layout and, if asked, the views only it
//! showed. Each is one undo step.

use crate::*;
use eframe::egui;

impl Curva {
    /// The question before a layout that holds views goes: its views are named, and Delete may
    /// take them too. Keep is the default; a view placed on another sheet is never taken.
    pub(super) fn ask_delete_layout(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.frames.layouts_ui.asked_delete else {
            return;
        };
        let name = self
            .doc
            .layouts()
            .iter()
            .find(|layout| layout.id == id)
            .map(|layout| layout.name.clone())
            .unwrap_or_default();
        let views = self.doc.views_on_layout(id);
        let text = self.text.render(&Message::with(
            "ui.layouts.delete_views",
            vec![name, views.join(", ")],
        ));
        let title = self.text.render(&Message::new("ui.layouts.delete_title"));
        let delete = self
            .text
            .render(&Message::new("ui.layouts.delete_views_yes"));
        let keep = self.text.render(&Message::new("ui.views.keep"));
        let choices = [ui_kit::other_choice(delete), ui_kit::main_choice(keep)];
        let ctx = ui.ctx().clone();
        match ui_kit::dialog(&ctx, "layout delete", &title, &choices, |ui| {
            ui.label(text);
        }) {
            Some(answer) => {
                self.frames.layouts_ui.asked_delete = None;
                self.delete_layout(id, answer == 0);
            }
            None => (),
        }
    }

    /// Deletes a layout as one undo step, and with `with_views` the views only it showed (a view
    /// placed on another sheet stays, and so does the Views panel's copy of it).
    pub(super) fn delete_layout(&mut self, id: u64, with_views: bool) {
        if self.open_layout() == Some(id) {
            self.go_to_space(None);
        }
        self.undoable(|doc| {
            let own: Vec<String> = if with_views {
                let sheet = doc
                    .layouts()
                    .iter()
                    .find(|l| l.id == id)
                    .map(|l| l.name.clone());
                doc.views_on_layout(id)
                    .into_iter()
                    .filter(|view| {
                        let sheets = doc
                            .saved_view(view)
                            .map(|v| doc.sheets_showing_view(v.id))
                            .unwrap_or_default();
                        sheets.iter().all(|s| Some(s) == sheet.as_ref())
                    })
                    .collect()
            } else {
                Vec::new()
            };
            doc.delete_layout(id);
            for view in own {
                doc.delete_view(&view);
            }
        });
    }
}
