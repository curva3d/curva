//! Closing the window with unsaved changes asks first, as Rhino 8 does: Save, Don't save or
//! Cancel (#996). Save runs the `Save` command (which asks for a file for an untitled model) and
//! closes once the model is clean; a save that is cancelled or fails keeps the window open.

use crate::*;

/// Where a close with unsaved changes has got to.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closing {
    /// Nothing asked: a close with unsaved changes is held and the question is put.
    #[default]
    Idle,
    /// The question is on screen.
    Asking,
    /// Save was chosen: the window closes when the model is clean.
    Saving,
    /// Closing is allowed: the model was saved or left as it is.
    Confirmed,
}

impl Curva {
    /// Closes without asking, as a check, a picture run or a benchmark does when it has finished.
    pub(crate) fn close_now(&mut self, ctx: &egui::Context) {
        self.window_closing = Closing::Confirmed;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Holds a close with unsaved changes, asks what to do, and closes once that is answered.
    pub(crate) fn close_prompt(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let close_requested = ctx.input(|input| input.viewport().close_requested());
        // Any close asked for while the model has unsaved changes is held, whatever is on screen:
        // a second click on the window's close button during the question used to close the
        // window and lose the work (#1467-style data loss). Only a confirmed close goes through.
        if close_requested
            && self.window_closing != Closing::Confirmed
            && self.doc.unsaved_changes()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if self.window_closing == Closing::Idle {
                self.window_closing = Closing::Asking;
            }
        }
        match self.window_closing {
            Closing::Idle => {}
            Closing::Saving => {
                if !self.doc.unsaved_changes() {
                    self.window_closing = Closing::Confirmed;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else if !self.processor.is_running() {
                    // The save was cancelled or failed: the window stays open.
                    self.window_closing = Closing::Idle;
                }
            }
            Closing::Asking | Closing::Confirmed => {}
        }
        if self.window_closing != Closing::Asking {
            return;
        }
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let buttons = [
            ui_kit::main_choice(say("ui.close.save")),
            ui_kit::other_choice(say(if cfg!(target_os = "linux") {
                // As the other programs there say it.
                "ui.close.discard_linux"
            } else {
                "ui.close.discard"
            })),
            ui_kit::other_choice(say("ui.close.cancel")),
        ];
        let file = self.doc.path().and_then(|path| path.file_name());
        let file = file.map_or_else(
            || say("ui.untitled"),
            |name| name.to_string_lossy().into_owned(),
        );
        let title = Message::with("ui.close.title", vec![file]);
        let title = self.text.render(&title);
        let answer = ui_kit::dialog(&ctx, "close", &title, &buttons, |ui| {
            ui.label(say("ui.close.question"));
        });
        match answer {
            Some(0) => {
                if self.processor.is_running() {
                    // Another command is running, so nothing is saved: the window stays open, and
                    // a close asks again once that command is done.
                    self.window_closing = Closing::Idle;
                    return;
                }
                self.window_closing = Closing::Saving;
                self.processor.submit(&mut self.doc, "save");
            }
            Some(1) => {
                self.window_closing = Closing::Confirmed;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Some(_) => self.window_closing = Closing::Idle,
            None => {}
        }
    }
}
