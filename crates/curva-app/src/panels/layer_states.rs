//! Layer states in the Layers panel, as Rhino's: every layer's settings kept under a name. The
//! Tools menu keeps one, and restores, updates or deletes each.

use crate::*;

/// What was chosen for a layer state.
#[derive(Clone, Copy)]
enum Chosen {
    Restore,
    Update,
    Delete,
}

impl Curva {
    /// The Tools menu's items for layer states: one to keep the layers as they are, and each state
    /// kept with what can be done with it.
    pub(super) fn layer_states_menu(&mut self, ui: &mut egui::Ui) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::menu_heading(ui, &say("ui.layer.states"));
        let keep = ui_kit::menu_item(ui, true, say("ui.layer.state_keep"), None).clicked();
        let actions = [
            ("ui.layer.state_restore", Chosen::Restore),
            ("ui.layer.state_update", Chosen::Update),
            ("ui.layer.state_delete", Chosen::Delete),
        ]
        .map(|(key, does)| (say(key), does));
        let mut chosen = None;
        for state in self.doc.layer_states() {
            ui_kit::submenu(ui, &state.name, |ui| {
                for (words, does) in &actions {
                    if ui_kit::menu_item(ui, true, words, None).clicked() {
                        chosen = Some((state.name.clone(), *does));
                    }
                }
            });
        }
        if keep {
            self.frames.layers_ui.naming_state = Some(String::new());
        }
        if let Some((name, does)) = chosen {
            self.undoable(|doc| match does {
                Chosen::Restore => {
                    doc.restore_layer_state(&name);
                }
                Chosen::Update => doc.keep_layer_state(&name),
                Chosen::Delete => doc.delete_layer_state(&name),
            });
        }
    }

    /// The field for the name of a layer state to keep, in the search field's place so that
    /// nothing moves: Enter keeps it, Escape or a click elsewhere does not. Returns whether it
    /// shows.
    pub(super) fn layer_state_name(&mut self, ui: &mut egui::Ui) -> bool {
        let hint = self.text.render(&Message::new("ui.layer.state_name"));
        let Some(name) = self.frames.layers_ui.naming_state.as_mut() else {
            return false;
        };
        let field = ui.add(
            ui_kit::field(name)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        if !field.lost_focus() {
            ui_kit::keep_keys(&field);
            return true;
        }
        let entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
        let name = self.frames.layers_ui.naming_state.take();
        if let Some(name) = name.filter(|_| entered) {
            self.undoable(|doc| doc.keep_layer_state(&name));
        }
        true
    }
}
