//! The keys Curva takes before the command line can see them: undo and redo, stepping through
//! a viewport's views, the File tab's keys, the clipboard's and the interface size's. Which key does what comes from the
//! active profile (`keymap.rs`).

use crate::keymap::{self, Action};
use crate::*;

impl Curva {
    /// The undo keys, taken before the command line can see them: Ctrl+Z undoes and Ctrl+Y or
    /// Ctrl+Shift+Z redoes the last change to the model, even while the command line has focus,
    /// unless it holds typed text, which keeps its own undo. Alt+Z and Alt+Shift+Z step through
    /// the last-used viewport's views. Also keeps each viewport's view history.
    pub(crate) fn history_keys(&mut self, ctx: &egui::Context) {
        self.alt_held = ctx.input(|input| input.modifiers.alt);
        let moving = ctx.input(|input| {
            input.pointer.any_down() || input.smooth_scroll_delta != egui::Vec2::ZERO
        });
        for pane in &mut self.panes {
            pane.track_view(moving);
        }
        // What the Edit menu asked for, done by the same code as its keys.
        let wanted = self.bar.wanted_edit.take();
        // The Shortcuts tab takes the next key press for a command, so no shortcut may take it
        // first. The tab takes one only while it was drawn in the last frame.
        if !std::mem::take(&mut self.settings_ui.shortcut_drawn) {
            self.settings_ui.capturing = None;
        }
        if !self.typed.is_empty()
            || self.naming_layer
            || self.searching(ctx)
            || self.settings_ui.capturing.is_some()
        {
            return;
        }
        let keys = &self.settings.keys;
        let ahead = keymap::shortcuts_for(keys, Action::ViewAhead);
        let back = keymap::shortcuts_for(keys, Action::ViewBack);
        let redo_keys = keymap::shortcuts_for(keys, Action::Redo);
        let undo_keys = keymap::shortcuts_for(keys, Action::Undo);
        let (redo, undo, view_ahead, view_back) = ctx.input_mut(|input| {
            // The fuller shortcuts are taken first, as a plain one also matches them.
            let view_ahead = keymap::consume(input, &ahead);
            let view_back = keymap::consume(input, &back);
            let redo = keymap::consume(input, &redo_keys);
            let undo = keymap::consume(input, &undo_keys);
            (redo, undo, view_ahead, view_back)
        });
        let redo = redo || wanted == Some(menus::EditAction::Redo);
        let undo = undo || wanted == Some(menus::EditAction::Undo);
        self.file_keys(ctx);
        self.clipboard_keys(ctx, wanted);
        if view_back || view_ahead {
            self.panes[self.active].step_view(view_ahead);
        }
        // A running command ends on its own; the last step is left alone (see `undo_or_redo`).
        if undo || redo {
            self.processor.undo_or_redo(&mut self.doc, redo);
        }
        // The Undo Several list takes back that many steps at once. A running command that ends
        // keeps one more step on top (the list was shown before it ended), which the count must take
        // back too, or the picked step is not reached.
        if let Some(menus::EditAction::UndoTo(steps)) = wanted {
            let mark = self.doc.undo_mark();
            if self.processor.is_running() {
                self.processor.cancel(&mut self.doc);
            }
            let kept = self.doc.undo_mark() - mark;
            self.doc.undo_steps(steps + kept);
        }
    }

    /// Ctrl+S while a command runs: the model is saved as it stands and the command goes on. A
    /// save that needs a question waits until the command has ended.
    fn save_beside_command(&mut self) {
        let line = match curva_commands::save_beside_command(&mut self.doc) {
            Some(Ok(message)) | Some(Err(message)) => self.text.render(&message),
            None => self.text.render(&Message::new("done.save.later")),
        };
        self.processor.note(line);
    }

    /// The File tab's keys, also taken before the command line sees them.
    fn file_keys(&mut self, ctx: &egui::Context) {
        self.workspace_keys(ctx);
        let keys = &self.settings.keys;
        // The fuller shortcut first: Save As (Ctrl+Shift+S) before Save (Ctrl+S).
        let file_command = ctx.input_mut(|input| {
            [
                ("SaveAs", Action::SaveAs),
                ("Save", Action::Save),
                ("Open", Action::Open),
                ("New", Action::New),
            ]
            .into_iter()
            .find(|&(_, action)| keymap::consume(input, &keymap::shortcuts_for(keys, action)))
            .map(|(name, _)| name)
        });
        // Ctrl+, opens Settings, the standard key for an app's settings.
        if ctx.input_mut(|input| {
            keymap::consume(input, &keymap::shortcuts_for(keys, Action::Settings))
        }) {
            self.open_settings(SettingsTab::General);
        }
        self.interface_size_keys(ctx);
        if let Some(name) = file_command {
            if name == "New" {
                self.new_at_once();
            }
            if name == "Save" && self.processor.is_running() {
                self.save_beside_command();
            } else {
                self.run_from_button(name);
            }
        }
    }

    /// Ctrl+Plus and Ctrl+Minus make the interface larger or smaller a step at a time, and Ctrl+0
    /// puts it back to 100%, as in a browser; Settings shows the size chosen. The keys come from
    /// the active profile.
    fn interface_size_keys(&mut self, ctx: &egui::Context) {
        let keys = &self.settings.keys;
        let larger = keymap::shortcuts_for(keys, Action::InterfaceLarger);
        let smaller = keymap::shortcuts_for(keys, Action::InterfaceSmaller);
        let reset = keymap::shortcuts_for(keys, Action::InterfaceReset);
        let before = self.settings.interface_size;
        let mut size = before;
        ctx.input_mut(|input| {
            if keymap::consume(input, &larger) {
                size = (size + 25).min(crate::settings::LARGEST_SIZE);
            } else if keymap::consume(input, &smaller) {
                size = size.saturating_sub(25).max(crate::settings::SMALLEST_SIZE);
            } else if keymap::consume(input, &reset) {
                size = 100;
            }
        });
        if size != before {
            self.settings.interface_size = size;
            self.save_settings();
        }
    }

    /// The clipboard keys every program has, on the selected objects. The window turns them
    /// into egui's Copy, Cut and Paste events rather than key presses, so those are taken here,
    /// before the command line could; a paste is the objects' only while the system clipboard
    /// still holds the mark their copy put there.
    fn clipboard_keys(&mut self, ctx: &egui::Context, wanted: Option<menus::EditAction>) {
        let keys = &self.settings.keys;
        let copy_keys = keymap::shortcuts_for(keys, Action::Copy);
        let cut_keys = keymap::shortcuts_for(keys, Action::Cut);
        let paste_keys = keymap::shortcuts_for(keys, Action::Paste);
        let all_keys = keymap::shortcuts_for(keys, Action::SelectAll);
        let anything_selected = !self.doc.selection().is_empty();
        let (copy, cut, paste, all) = ctx.input_mut(|input| {
            let (mut copy, mut cut, mut paste) = (
                keymap::consume(input, &copy_keys),
                keymap::consume(input, &cut_keys),
                keymap::consume(input, &paste_keys),
            );
            let (c, x, v) = clipboard_requests(&mut input.events, anything_selected);
            (copy, cut, paste) = (copy || c, cut || x, paste || v);
            copy |= wanted == Some(menus::EditAction::Copy);
            cut |= wanted == Some(menus::EditAction::Cut);
            paste |= wanted == Some(menus::EditAction::Paste);
            let all = keymap::consume(input, &all_keys);
            (copy, cut, paste, all)
        });
        if copy || cut {
            self.copy_to_clipboard();
            if !self.clipboard.is_empty() {
                ctx.copy_text(CLIPBOARD_MARK.to_owned());
            }
        }
        if cut && !self.clipboard.is_empty() {
            self.run_from_button("delete");
        }
        if paste && !self.clipboard.is_empty() {
            // Pasted in place, as in Rhino, and selected.
            let copied = self.clipboard.clone();
            let source = self.clipboard_extras.source;
            let profiles = self.clipboard_extras.profiles.clone();
            let layers = self.clipboard_extras.layers.clone();
            self.undoable(|doc| {
                let mut members = copied.clone();
                doc.adopt_layers_for_paste(&layers, &mut members);
                doc.adopt_for_paste(&profiles, &mut members);
                let added = doc.paste(source, &members);
                doc.select(&added);
            });
        }
        if all {
            self.run_from_button("selall");
        }
    }

    /// Keeps the selected objects, each with its memory, for Ctrl+V, and the document they are from.
    pub(crate) fn copy_to_clipboard(&mut self) {
        let selection = self.doc.selection();
        self.clipboard = selection
            .iter()
            .filter_map(|&id| {
                let object = (**self.doc.state().object(id)?).clone();
                Some((object, self.doc.copy_memory_of(id)))
            })
            .collect();
        self.clipboard_extras.source = self.doc.identity();
        // The layers of the copied objects travel with them, so a paste elsewhere finds them by name.
        self.clipboard_extras.layers = Vec::new();
        for (object, _) in &self.clipboard {
            if let Some(layer) = self.doc.state().layer(object.layer)
                && !self
                    .clipboard_extras
                    .layers
                    .iter()
                    .any(|l| l.id == layer.id)
            {
                self.clipboard_extras.layers.push(layer.clone());
            }
        }
        let used: Vec<u64> = (self.clipboard.iter())
            .filter_map(|(object, _)| match &object.shape {
                curva_document::Shape::Opo(opo) => opo.own_profile,
                _ => None,
            })
            .collect();
        self.clipboard_extras.profiles = (self.doc.own_profiles().iter())
            .filter(|p| used.contains(&p.id))
            .cloned()
            .collect();
    }
}

/// What a paste needs beside the copied objects: the document they came from, the layers they are
/// on (so a paste into another file finds them by name), and the own profiles they name.
#[derive(Default)]
pub(crate) struct ClipboardExtras {
    /// The document the objects were copied from, so a paste knows whether their walls are there.
    pub(crate) source: u64,
    /// The layers the copied objects are on, so a paste into another file finds them by name.
    pub(crate) layers: Vec<curva_document::Layer>,
    /// The own profiles the copied objects name, as they were in the copying document (Ctrl+V).
    pub(crate) profiles: Vec<curva_document::OwnProfile>,
}
