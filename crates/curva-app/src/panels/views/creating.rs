//! The Views panel's making parts: the clone folder controls, the New view, New elevation and folder
//! buttons, and the notes they give. Each change is one undo step.

use crate::*;
use eframe::egui;

impl Curva {
    /// The clone folder controls: a set-up view and a folder, then Make one view per level. The folder takes a view
    /// for each level, and follows the levels from then on.
    /// The clone folder controls: a set-up view and a folder, then Make one view per level. The folder takes a view
    /// for each level, and follows the levels from then on.
    pub(super) fn clone_controls(&mut self, ui: &mut egui::Ui) {
        let heading = self.text.render(&Message::new("ui.views.clone"));
        let template_hint = self.text.render(&Message::new("ui.views.clone_template"));
        let folder_hint = self.text.render(&Message::new("ui.views.clone_folder"));
        let make = self.text.render(&Message::new("ui.views.make_clones"));
        // Every level, by id: the clone folder follows the levels on its own from here.
        let levels: Vec<u64> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| level.id)
            .collect();
        ui.separator();
        ui.strong(heading);
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.template)
                .hint_text(template_hint)
                .desired_width(f32::INFINITY),
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.folder)
                .hint_text(folder_hint)
                .desired_width(f32::INFINITY),
        );
        let template = self.frames.views_ui.template.trim().to_owned();
        let folder = self.frames.views_ui.folder.trim().to_owned();
        let ready = !template.is_empty() && !folder.is_empty();
        // The copies of levels that are gone stay until asked to go, and say so here.
        let folders: Vec<String> = self
            .doc
            .clone_folders()
            .iter()
            .map(|c| c.folder.clone())
            .collect();
        for folder in folders {
            let gone = self.doc.gone_copies(&folder).len();
            if gone == 0 {
                continue;
            }
            let words = self.text.render(&Message::with(
                "ui.views.gone_copies",
                vec![gone.to_string(), folder.clone()],
            ));
            ui.label(words);
            let delete = self.text.render(&Message::new("ui.views.delete_gone"));
            if ui.button(delete).clicked() {
                self.undoable(|doc| {
                    doc.delete_gone_copies(&folder);
                });
            }
        }
        if ui.add_enabled(ready, egui::Button::new(make)).clicked() {
            // The set-up view is named in the template field; the folder is made from it.
            if let Some(from) = self.doc.saved_view(&template).map(|saved| saved.id) {
                let before = self.doc.state().clone();
                if self.doc.add_clone_folder(&folder, from, &levels).is_ok() {
                    self.doc.record_change(before);
                }
            }
        }
    }

    /// A new view from the active viewport as it is now, named "View" or, when that is taken, "View 2" and so on.
    pub(super) fn new_view(&mut self) {
        let base = self.text.render(&Message::new("ui.views.new_view_name"));
        let name = (1..=1000)
            .map(|number| {
                if number == 1 {
                    base.clone()
                } else {
                    format!("{base} {number}")
                }
            })
            .find(|name| self.doc.saved_view(name).is_none());
        let Some(name) = name else {
            return;
        };
        let before = self.doc.state().clone();
        self.save_view_as(name);
        self.doc.record_change(before);
    }

    /// Makes the elevations of the model from the chosen sides (0 North, 1 East, 2 South, 3 West), each looking in
    /// from its side with the project north turned in, framed on the whole model, as one undo step.
    pub(super) fn new_elevations(&mut self, sides: &[usize]) {
        let words = [
            "ui.views.side.north",
            "ui.views.side.east",
            "ui.views.side.south",
            "ui.views.side.west",
        ];
        let turn = curva_document::sheet::north_angle(self.doc.state()).to_radians();
        let north = [turn.sin(), turn.cos(), 0.0];
        let east = [north[1], -north[0], 0.0];
        let from = [north, east, north.map(|v| -v), east.map(|v| -v)];
        let (centre, distance) = model_frame(&self.doc);
        let before = self.doc.state().clone();
        for &side in sides {
            let Some(key) = words.get(side) else {
                continue;
            };
            let side_name = self.text.render(&Message::new(*key));
            let base = self
                .text
                .render(&Message::with("ui.views.elevation_name", vec![side_name]));
            let name = unique_elevation_name(&self.doc, &base);
            // The view looks the way the side faces away from: its forward is inward, its right is forward turned.
            let forward = from[side].map(|v| -v);
            let right = [forward[1], -forward[0], 0.0];
            let mut view = curva_viewport::StandardView::Front
                .camera()
                .saved(name.clone(), curva_viewport::StandardView::Front);
            view.name = name;
            view.kind = "Elevation".to_owned();
            view.folder = Some("Elevations".to_owned());
            view.axes = Some([forward, right, [0.0, 0.0, 1.0]]);
            view.parallel = true;
            view.target = centre;
            view.distance = distance;
            self.doc.save_view(view);
        }
        self.doc.record_change(before);
    }

    /// A new folder, named in turn "New folder", "New folder 2", and so on, as one undo step.
    pub(super) fn create_folder(&mut self) {
        let base = self.text.render(&Message::new("ui.views.new_folder"));
        let mut created = None;
        self.undoable(|doc| {
            for number in 1..=99 {
                let name = if number == 1 {
                    base.clone()
                } else {
                    format!("{base} {number}")
                };
                if doc.create_view_folder(&name) {
                    created = Some(name);
                    break;
                }
            }
        });
        if let Some(name) = created {
            self.view_note("done.folder_created", vec![name]);
        }
    }

    /// Renames a folder with its views, as one undo step. An empty name, or one another folder has,
    /// is refused on the command line. Returns whether the folder was renamed.
    pub(super) fn rename_folder_to(&mut self, old: &str, new: &str) -> bool {
        let taken = self
            .doc
            .view_folders()
            .iter()
            .any(|held| held.eq_ignore_ascii_case(new) && !held.eq_ignore_ascii_case(old));
        if new.is_empty() || taken {
            self.view_note("error.view_folder_rename", Vec::new());
            return false;
        }
        let mut renamed = false;
        self.undoable(|doc| renamed = doc.rename_view_folder(old, new));
        if !renamed {
            self.view_note("error.view_folder_rename", Vec::new());
        }
        renamed
    }

    /// Deletes a folder as one undo step. Its views stay and move out of every folder; none is lost.
    pub(super) fn delete_folder_named(&mut self, folder: &str) {
        let mut moved = 0;
        self.undoable(|doc| moved = doc.delete_view_folder(folder));
        self.view_note(
            "done.folder_deleted",
            vec![folder.to_owned(), moved.to_string()],
        );
    }

    /// Says a line on the command line, in the words of its key.
    pub(super) fn view_note(&mut self, key: &'static str, args: Vec<String>) {
        let line = self.text.render(&Message::with(key, args));
        self.processor.note(line);
    }
}
