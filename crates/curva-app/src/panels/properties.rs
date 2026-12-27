//! The Properties panel (plan step 7): the selected object, or what several share, each value in a
//! row of its own; the view in use when nothing is selected; and, while a command runs, its
//! settings.

mod annotations;
mod drawing_frames;
mod memory;
mod object;
mod running;
mod shared;
mod view;

pub(crate) use running::Brought;

use crate::panels::opo_properties::Part;
use crate::*;

impl Curva {
    pub(crate) fn properties_panel(&mut self, ui: &mut egui::Ui) {
        if self.shows_command_settings() {
            return self.command_settings(ui);
        }
        let selection = self.doc.selection();
        if selection.len() < 2 {
            self.frames.panel_kind = None;
            self.frames.length_note = None;
        }
        match selection.as_slice() {
            [] => self.view_properties(ui),
            [only] => {
                let only = *only;
                let title = self.object_title(only);
                ui_kit::panel_title(ui, &title, "");
                self.detail_properties(ui, only);
                self.clipping_properties(ui, only);
                self.shape_properties(ui, only);
                self.shared_properties(ui, &selection);
                self.opo_properties(ui, &selection, Part::Describes);
                self.memory_properties(ui, only);
                self.command_buttons(ui, [("ui.properties.isolate", "Isolate"), HIDE]);
            }
            several => {
                let count = vec![several.len().to_string()];
                let title = Message::with("ui.properties.count", count);
                ui_kit::panel_title(ui, &self.text.render(&title), "");
                let for_panel = self.kinds_selected(ui, several);
                self.opo_properties(ui, &for_panel, Part::Shapes);
                self.shared_properties(ui, several);
                self.opo_properties(ui, &for_panel, Part::Describes);
                self.command_buttons(ui, [("ui.properties.isolate", "Isolate"), GROUP]);
            }
        }
    }

    /// How many of each kind are selected, as chips. Clicking a chip keeps the panel to that kind,
    /// and clicking it again keeps the panel to all of them. The selection on screen does not change.
    /// Returns the objects the panel's settings are for.
    fn kinds_selected(&mut self, ui: &mut egui::Ui, selection: &[u64]) -> Vec<u64> {
        let kinds = curva_commands::selection_report::kinds_with_index(&self.doc, selection);
        let kept = self
            .frames
            .panel_kind
            .filter(|kind| kinds.iter().any(|(index, _, _)| index == kind));
        let on = kept.and_then(|kind| kinds.iter().position(|(index, _, _)| *index == kind));
        let words: Vec<String> = kinds
            .iter()
            .map(|(_, message, _)| self.text.render(message))
            .collect();
        self.frames.panel_kind = match ui_kit::kind_chips_chosen(ui, &words, on) {
            Some(position) if kept == Some(kinds[position].0) => None,
            Some(position) => Some(kinds[position].0),
            None => kept,
        };
        let chosen = self
            .frames
            .panel_kind
            .and_then(|kind| kinds.iter().find(|(index, _, _)| *index == kind));
        match chosen {
            Some((_, _, ids)) => ids.clone(),
            None => selection.to_vec(),
        }
    }

    /// The two buttons at the foot, each running a command on what is selected: the key of the
    /// button's name, and the command.
    fn command_buttons(&mut self, ui: &mut egui::Ui, commands: [(&'static str, &str); 2]) {
        let names = commands.map(|(key, _)| self.text.render(&Message::new(key)));
        let clicked = ui_kit::foot_buttons(ui, names.each_ref().map(String::as_str), false);
        if let Some(index) = clicked {
            self.processor.submit(&mut self.doc, commands[index].1);
        }
    }

    /// Several changes of `edit`'s as one undo step.
    pub(crate) fn as_one_step(&mut self, edit: impl FnOnce(&mut Document)) {
        let mark = self.doc.undo_mark();
        let before = self.doc.state().clone();
        edit(&mut self.doc);
        self.doc.squash_undo(mark, before);
    }

    /// The word shown for a value the selected objects do not share.
    pub(crate) fn varies(&self) -> String {
        self.text.render(&Message::new("ui.width.varies"))
    }

    /// No and Yes, as a row that is one or the other shows them.
    pub(crate) fn no_and_yes(&self) -> [String; 2] {
        ["ui.no", "ui.yes"].map(|key| self.text.render(&Message::new(key)))
    }

    /// A row named `name` that is on or off; returns whether a click turned it over.
    pub(crate) fn switch_row(&self, ui: &mut egui::Ui, name: &str, on: &mut bool) -> bool {
        let words = self.no_and_yes();
        ui_kit::switch_row(ui, name, on, words.each_ref().map(String::as_str))
    }
}

const HIDE: (&str, &str) = ("ui.properties.hide", "Hide");
const GROUP: (&str, &str) = ("ui.properties.group", "Group");
