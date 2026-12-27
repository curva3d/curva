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
        if undo || redo {
            // A command in progress is ended first, as its changes are not yet a step.
            if self.processor.is_running() {
                self.processor.cancel(&mut self.doc);
            }
            self.processor
                .submit(&mut self.doc, if redo { "redo" } else { "undo" });
        }
    }

    /// The File tab's keys, also taken before the command line sees them.
    fn file_keys(&mut self, ctx: &egui::Context) {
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
            self.run_from_button(name);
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
        let (copy, cut, paste, all, pasted) = ctx.input_mut(|input| {
            // A Curva clip on the system clipboard, read before the paste is taken out of events.
            let pasted = input.events.iter().find_map(|event| match event {
                egui::Event::Paste(text) if curva_document::clipboard::is_clip(text) => {
                    Some(text.clone())
                }
                _ => None,
            });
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
            (copy, cut, paste, all, pasted)
        });
        if copy || cut {
            self.copy_to_clipboard();
            if !self.clipboard.is_empty() {
                ctx.copy_text(self.clip_text());
            }
        }
        if cut && !self.clipboard.is_empty() {
            self.run_from_button("delete");
        }
        // A clip copied in another window is pasted from its text. This window's own copies paste
        // from memory, which keeps each object's wall and memory as they were.
        let other = pasted.as_deref().map(curva_document::clipboard::Clip::decode);
        match other {
            Some(Err(message)) if paste => self.processor.note(message),
            Some(Ok(clip)) if paste && clip.source != self.doc.identity() => {
                let mut left_out = 0;
                self.undoable(|doc| {
                    let made = doc.paste_clip(&clip);
                    doc.select(&made.added);
                    left_out = made.left_out;
                });
                if left_out > 0 {
                    self.processor.note(format!(
                        "{left_out} door or window left out: its wall is not in the copied objects"
                    ));
                }
            }
            _ if paste && !self.clipboard.is_empty() => {
                // Pasted in place, as in Rhino, and selected.
                let copied = self.clipboard.clone();
                let source = self.clipboard_source;
                self.undoable(|doc| {
                    let added = doc.paste(source, &copied);
                    doc.select(&added);
                });
            }
            _ => {}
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
        self.clipboard_source = self.doc.identity();
    }

    /// The text a copy leaves on the system clipboard: the objects copied, with the layers they
    /// are on, for another Curva window to paste. Curva's mark if that text cannot be written.
    fn clip_text(&self) -> String {
        let used: std::collections::BTreeSet<u64> = self
            .clipboard
            .iter()
            .map(|(object, _)| object.layer)
            .collect();
        let layers = self
            .doc
            .layers()
            .iter()
            .filter(|layer| used.contains(&layer.id))
            .map(|layer| (layer.id, layer.name.clone(), layer.colour))
            .collect();
        let clip = curva_document::clipboard::Clip::new(
            self.doc.identity(),
            self.doc.state().unit,
            self.clipboard.clone(),
            layers,
        );
        clip.encode().unwrap_or_else(|| CLIPBOARD_MARK.to_owned())
    }
}
