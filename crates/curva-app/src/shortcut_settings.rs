//! Settings → Shortcuts: the profile in use (Curva's own or one the user made), the keys each
//! command takes, and the mouse drags that move a view (#489, step 3). Reset puts back Curva's
//! own; Export and Import write and read a profile as a file; Duplicate and Rename keep more
//! named profiles.

use crate::keymap::{self, ACTIONS, Action, Shortcut};
use crate::navigation::{Button, Move, Rule, Views};
use crate::shortcut_profile::{self, Profile};
use crate::*;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

/// What the Shortcuts tab does with a file while the system's dialog is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShortcutJob {
    Export,
    Import,
}

/// A file dialog the Shortcuts tab opened, and where its answer comes back.
pub(crate) type ShortcutFile = (ShortcutJob, Receiver<Option<PathBuf>>);

/// The file name an export offers.
const FILE_NAME: &str = "curva-shortcuts.json";

/// The buttons on the tab's header row.
#[derive(Clone, Copy)]
enum Header {
    Reset,
    Export,
    Import,
}

impl Curva {
    /// Settings → Shortcuts: the profile picker, the keys, then the drags, with Reset, Export
    /// and Import above them.
    pub(crate) fn shortcuts_settings(&mut self, ui: &mut egui::Ui) {
        self.settings_ui.shortcut_drawn = true;
        self.serve_shortcut_file();
        self.profile_row(ui);
        self.profile_rename_row(ui);
        let header = self.shortcut_header(ui);
        self.capture_shortcut(ui);
        self.keys_section(ui);
        self.drags_section(ui);
        match header {
            Some(Header::Reset) => self.reset_shortcuts(),
            Some(Header::Export) => self.open_shortcut_file(ShortcutJob::Export),
            Some(Header::Import) => self.open_shortcut_file(ShortcutJob::Import),
            None => {}
        }
    }

    /// The profile row above the tab: the picker, then Duplicate and Rename.
    fn profile_row(&mut self, ui: &mut egui::Ui) {
        let text = &self.text;
        let say = |key: &'static str| text.render(&Message::new(key));
        let names = self.settings.profiles.names();
        let active = self.settings.profiles.active_name().to_owned();
        let mut chosen = active.clone();
        let mut picked = false;
        let mut duplicate = false;
        let mut rename = false;
        ui.horizontal(|ui| {
            ui.label(say("ui.shortcuts.profile"));
            ui_kit::dropdown(ui, "shortcut_profile", active.clone(), |ui| {
                for name in &names {
                    if ui_kit::pick(ui, &mut chosen, name.clone(), name.clone()).changed() {
                        picked = true;
                    }
                }
            });
            if ui.button(say("ui.shortcuts.duplicate")).clicked() {
                duplicate = true;
            }
            if ui.button(say("ui.shortcuts.rename")).clicked() {
                rename = true;
            }
        });
        if picked && chosen != active {
            self.switch_profile(&chosen);
        }
        if duplicate {
            self.duplicate_profile();
        }
        if rename && self.settings.profiles.is_own(&active) {
            self.settings_ui.rename_profile = Some(active);
        } else if rename {
            let notice = self
                .text
                .render(&Message::new("ui.shortcuts.name_built_in"));
            self.settings_ui.shortcut_notice = Some(notice);
        }
    }

    /// The Rename field, while a profile of the user's own is being renamed: Enter or the Rename
    /// button keeps the new name, Escape puts it back.
    fn profile_rename_row(&mut self, ui: &mut egui::Ui) {
        let Some(mut typed) = self.settings_ui.rename_profile.take() else {
            return;
        };
        let text = &self.text;
        let say = |key: &'static str| text.render(&Message::new(key));
        let mut apply = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            let field = ui.add(ui_kit::field(&mut typed));
            if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                apply = true;
            }
            if ui.button(say("ui.shortcuts.rename")).clicked() {
                apply = true;
            }
            cancel = ui.input(|input| input.key_pressed(egui::Key::Escape));
        });
        if apply {
            self.apply_rename(&typed);
        } else if !cancel {
            self.settings_ui.rename_profile = Some(typed);
        }
    }

    /// Renames the profile in use to the name typed, or says why it could not be.
    fn apply_rename(&mut self, typed: &str) {
        match self.settings.profiles.rename(typed) {
            Ok(name) => {
                self.settings_ui.rename_profile = None;
                self.save_settings();
                let notice = self
                    .text
                    .render(&Message::with("ui.shortcuts.renamed", vec![name]));
                self.settings_ui.shortcut_notice = Some(notice);
            }
            Err(error) => {
                let notice = self.text.render(&Message::new(profile_error_key(error)));
                self.settings_ui.shortcut_notice = Some(notice);
                self.settings_ui.rename_profile = Some(typed.to_owned());
            }
        }
    }

    /// Switches to the profile called `to`, keeping the profile in use as it is first.
    fn switch_profile(&mut self, to: &str) {
        let current = self.active_profile();
        if let Ok(next) = self.settings.profiles.switch(current, to) {
            self.settings.keys = next.keys;
            self.settings.navigation = next.navigation;
            self.settings_ui.capturing = None;
            self.settings_ui.rename_profile = None;
            self.save_settings();
        }
    }

    /// Copies the keys and drags in use into a new profile and switches to it.
    fn duplicate_profile(&mut self) {
        let current = self.active_profile();
        let active = self.settings.profiles.active_name().to_owned();
        let wanted = self
            .text
            .render(&Message::with("ui.shortcuts.copy_of", vec![active]));
        let name = self.settings.profiles.duplicate(current, &wanted);
        self.settings_ui.capturing = None;
        self.save_settings();
        let notice = self
            .text
            .render(&Message::with("ui.shortcuts.duplicated", vec![name]));
        self.settings_ui.shortcut_notice = Some(notice);
    }

    /// After a change to the keys or drags: keeps them in the profile in use, or, while Curva's
    /// own is in use, puts them into a new profile of the user's own copied from it, and saves.
    fn keep_edited_profile(&mut self) {
        let current = self.active_profile();
        if self.settings.profiles.active_name() == shortcut_profile::CURVA {
            let wanted = self.text.render(&Message::with(
                "ui.shortcuts.copy_of",
                vec![shortcut_profile::CURVA.to_owned()],
            ));
            let name = self.settings.profiles.duplicate(current, &wanted);
            let notice = self
                .text
                .render(&Message::with("ui.shortcuts.duplicated", vec![name]));
            self.settings_ui.shortcut_notice = Some(notice);
        } else {
            self.settings.profiles.keep(current);
        }
        self.save_settings();
    }

    /// The keys and drags in use now.
    fn active_profile(&self) -> Profile {
        Profile {
            keys: self.settings.keys.clone(),
            navigation: self.settings.navigation.clone(),
        }
    }

    /// The header row: Import, Export and Reset, with the last notice under it.
    fn shortcut_header(&self, ui: &mut egui::Ui) -> Option<Header> {
        let text = &self.text;
        let say = |key: &'static str| text.render(&Message::new(key));
        let mut chosen = None;
        ui.horizontal(|ui| {
            for (what, key) in [
                (Header::Import, "ui.shortcuts.import"),
                (Header::Export, "ui.shortcuts.export"),
                (Header::Reset, "ui.shortcuts.reset"),
            ] {
                if ui.button(say(key)).clicked() {
                    chosen = Some(what);
                }
            }
        });
        if let Some(notice) = &self.settings_ui.shortcut_notice {
            ui.label(ui_kit::quiet(notice.clone()));
        }
        chosen
    }

    /// Takes the next key press for the command the Keys list is changing. Escape gives up.
    fn capture_shortcut(&mut self, ui: &egui::Ui) {
        let Some(action) = self.settings_ui.capturing else {
            return;
        };
        let pressed = ui.ctx().input_mut(|input| {
            let at = input.events.iter().position(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            })?;
            match input.events.remove(at) {
                egui::Event::Key { key, modifiers, .. } => Some((key, modifiers)),
                _ => None,
            }
        });
        let Some((key, modifiers)) = pressed else {
            return;
        };
        self.settings_ui.capturing = None;
        if key != egui::Key::Escape {
            let shortcut = keymap::from_press(key, modifiers);
            keymap::set_only(&mut self.settings.keys, action, shortcut);
            self.keep_edited_profile();
        }
    }

    /// The Keys list: each command with its keys on a button that changes them, and a note where a
    /// key is shared with another command.
    fn keys_section(&mut self, ui: &mut egui::Ui) {
        let text = &self.text;
        let say = |key: &'static str| text.render(&Message::new(key));
        let ctx = ui.ctx().clone();
        let mut change = None;
        ui_kit::setting_group(ui, say("ui.shortcuts.keys"), |ui| {
            for action in ACTIONS {
                let keys = &self.settings.keys;
                let shortcuts = keymap::shortcuts_of(keys, action);
                let shown = if self.settings_ui.capturing == Some(action) {
                    say("ui.shortcuts.press_key")
                } else if shortcuts.is_empty() {
                    say("ui.shortcuts.none")
                } else {
                    shortcut_text(&ctx, &shortcuts)
                };
                // Pressing the keys shown changes them.
                let shared = keymap::is_shared(keys, action).then(|| say("ui.shortcuts.shared"));
                ui_kit::setting(ui, &say(action_key(action)), shared.as_deref(), |ui| {
                    let button = ui.button(shown);
                    let button = ui_kit::described(button, || say("ui.shortcuts.change").into());
                    if button.clicked() {
                        change = Some(action);
                    }
                });
            }
        });
        ui_kit::setting_note(ui, say("ui.shortcuts.fixed"));
        if change.is_some() {
            self.settings_ui.capturing = change;
        }
    }

    /// The Mouse list: each drag rule as an editable row, and a button to add a drag.
    fn drags_section(&mut self, ui: &mut egui::Ui) {
        let text = &self.text;
        let say = |key: &'static str| text.render(&Message::new(key));
        let rules = &mut self.settings.navigation;
        let mut changed = false;
        let mut remove = None;
        ui_kit::setting_group(ui, say("ui.shortcuts.mouse"), |ui| {
            for (index, rule) in rules.iter_mut().enumerate() {
                let before = *rule;
                if drag_row(ui, &say, index, rule) {
                    remove = Some(index);
                }
                changed |= *rule != before;
            }
        });
        if let Some(index) = remove {
            rules.remove(index);
            changed = true;
        }
        if ui.button(say("ui.shortcuts.add_drag")).clicked() {
            rules.push(Rule {
                button: Button::Secondary,
                shift: false,
                ctrl: false,
                views: Views::Any,
                what: Move::Orbit,
            });
            changed = true;
        }
        if changed {
            self.keep_edited_profile();
        }
    }

    /// Puts back Curva's own keys and drags in the profile in use (its name stays), and says so.
    fn reset_shortcuts(&mut self) {
        let profile = Profile::default();
        self.settings.keys = profile.keys;
        self.settings.navigation = profile.navigation;
        self.settings.profiles.keep(self.active_profile());
        self.settings_ui.capturing = None;
        self.save_settings();
        let done = self.text.render(&Message::new("ui.shortcuts.reset_done"));
        self.settings_ui.shortcut_notice = Some(done);
    }

    /// Opens the system's dialog to choose the file to export to, or import from.
    fn open_shortcut_file(&mut self, job: ShortcutJob) {
        if self.settings_ui.shortcut_file.is_some() {
            return;
        }
        let kind = self.text.render(&Message::new("ui.shortcuts.file_kind"));
        let save = job == ShortcutJob::Export;
        let mut dialog = rfd::AsyncFileDialog::new().add_filter(kind, &["json"]);
        if save {
            dialog = dialog.set_file_name(FILE_NAME);
        }
        let (send, picked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let chosen = pollster::block_on(async {
                if save {
                    dialog.save_file().await
                } else {
                    dialog.pick_file().await
                }
            });
            let _ = send.send(chosen.map(|file| file.path().to_path_buf()));
        });
        self.settings_ui.shortcut_file = Some((job, picked));
    }

    /// Exports or imports once the dialog the tab opened has closed.
    fn serve_shortcut_file(&mut self) {
        let Some((_, picked)) = &self.settings_ui.shortcut_file else {
            return;
        };
        let answer = match picked.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let Some((job, _)) = self.settings_ui.shortcut_file.take() else {
            return;
        };
        let Some(path) = answer else {
            return;
        };
        let notice = match job {
            ShortcutJob::Export => self.export_profile(&path),
            ShortcutJob::Import => self.import_profile(&path),
        };
        self.settings_ui.shortcut_notice = Some(notice);
    }

    /// Writes the profile to `path`, and says how that went.
    fn export_profile(&self, path: &Path) -> String {
        let profile = Profile {
            keys: self.settings.keys.clone(),
            navigation: self.settings.navigation.clone(),
        };
        let written = shortcut_profile::to_json(&profile)
            .map_err(|error| error.to_string())
            .and_then(|json| std::fs::write(path, json).map_err(|error| error.to_string()));
        match written {
            Ok(()) => self.text.render(&Message::new("ui.shortcuts.saved")),
            Err(error) => error,
        }
    }

    /// Reads the profile at `path` and puts it in use, or says why it could not be read.
    fn import_profile(&mut self, path: &Path) -> String {
        let read = std::fs::read_to_string(path)
            .map_err(|error| error.to_string())
            .and_then(|text| shortcut_profile::from_json(&text).map_err(|error| error.to_string()));
        match read {
            Ok(profile) => {
                self.settings.keys = profile.keys;
                self.settings.navigation = profile.navigation;
                self.settings_ui.capturing = None;
                // An imported profile becomes the user's own, so Curva's defaults stay intact.
                self.keep_edited_profile();
                self.text.render(&Message::new("ui.shortcuts.imported"))
            }
            Err(error) => error,
        }
    }
}

/// The wording key for a profile name that was refused.
fn profile_error_key(error: crate::shortcut_profile::ProfileError) -> &'static str {
    use crate::shortcut_profile::ProfileError;
    match error {
        ProfileError::BuiltIn => "ui.shortcuts.name_built_in",
        ProfileError::Empty => "ui.shortcuts.name_empty",
        // A switch to an unknown profile is ignored before it reaches this; if it ever does, the
        // name it was given is taken as it was.
        ProfileError::Used | ProfileError::Unknown => "ui.shortcuts.name_used",
    }
}

/// One drag rule as a row: its button, Shift and Ctrl, its views and its move, then Remove. True
/// when Remove is pressed.
fn drag_row(
    ui: &mut egui::Ui,
    say: &dyn Fn(&'static str) -> String,
    index: usize,
    rule: &mut Rule,
) -> bool {
    let mut remove = false;
    ui_kit::plain_row(ui, |ui| {
        let button = say(button_key(rule.button));
        ui_kit::dropdown_sized(ui, ("drag-button", index), button, 104.0, |ui| {
            for button in [Button::Primary, Button::Secondary, Button::Middle] {
                ui_kit::pick(ui, &mut rule.button, button, say(button_key(button)));
            }
        });
        ui_kit::toggle(ui, &mut rule.shift, say("ui.shortcuts.shift"));
        ui_kit::toggle(ui, &mut rule.ctrl, say("ui.shortcuts.ctrl"));
        let views = say(view_key(rule.views));
        ui_kit::dropdown_sized(ui, ("drag-views", index), views, 120.0, |ui| {
            for views in [Views::Any, Views::Perspective, Views::Parallel] {
                ui_kit::pick(ui, &mut rule.views, views, say(view_key(views)));
            }
        });
        let what = say(move_key(rule.what));
        ui_kit::dropdown_sized(ui, ("drag-move", index), what, 76.0, |ui| {
            for what in [Move::Orbit, Move::Pan, Move::Zoom] {
                ui_kit::pick(ui, &mut rule.what, what, say(move_key(what)));
            }
        });
        let at_end = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(at_end, |ui| {
            remove = ui.button(say("ui.shortcuts.remove")).clicked();
        });
    });
    remove
}

/// The shortcuts as they are read on this platform, comma-separated. A key egui does not know is
/// shown by the name in the file.
fn shortcut_text(ctx: &egui::Context, shortcuts: &[Shortcut]) -> String {
    shortcuts
        .iter()
        .map(|shortcut| match shortcut.to_egui() {
            Some(egui_shortcut) => ctx.format_shortcut(&egui_shortcut),
            None => shortcut.key.clone(),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The text key for a command's name in the Keys list.
fn action_key(action: Action) -> &'static str {
    match action {
        Action::Undo => "ui.shortcuts.action.undo",
        Action::Redo => "ui.shortcuts.action.redo",
        Action::ViewBack => "ui.shortcuts.action.view_back",
        Action::ViewAhead => "ui.shortcuts.action.view_ahead",
        Action::Save => "ui.shortcuts.action.save",
        Action::SaveAs => "ui.shortcuts.action.save_as",
        Action::Open => "ui.shortcuts.action.open",
        Action::New => "ui.shortcuts.action.new",
        Action::Settings => "ui.shortcuts.action.settings",
        Action::Copy => "ui.shortcuts.action.copy",
        Action::Cut => "ui.shortcuts.action.cut",
        Action::Paste => "ui.shortcuts.action.paste",
        Action::SelectAll => "ui.shortcuts.action.select_all",
        Action::PointsOn => "ui.shortcuts.action.points_on",
        Action::PointsOff => "ui.shortcuts.action.points_off",
        Action::Delete => "ui.shortcuts.action.delete",
        Action::Hide => "ui.shortcuts.action.hide",
        Action::Show => "ui.shortcuts.action.show",
        Action::Lock => "ui.shortcuts.action.lock",
        Action::Unlock => "ui.shortcuts.action.unlock",
        Action::ZoomExtents => "ui.shortcuts.action.zoom_extents",
        Action::Properties => "ui.shortcuts.action.properties",
        Action::InterfaceLarger => "ui.shortcuts.action.interface_larger",
        Action::InterfaceSmaller => "ui.shortcuts.action.interface_smaller",
        Action::InterfaceReset => "ui.shortcuts.action.interface_reset",
    }
}

/// The text key for a mouse button in a drag rule.
fn button_key(button: Button) -> &'static str {
    match button {
        Button::Primary => "ui.shortcuts.button.primary",
        Button::Secondary => "ui.shortcuts.button.secondary",
        Button::Middle => "ui.shortcuts.button.middle",
    }
}

/// The text key for the views a drag rule applies to.
fn view_key(views: Views) -> &'static str {
    match views {
        Views::Any => "ui.shortcuts.view.any",
        Views::Perspective => "ui.shortcuts.view.perspective",
        Views::Parallel => "ui.shortcuts.view.parallel",
    }
}

/// The text key for the move a drag makes.
fn move_key(what: Move) -> &'static str {
    match what {
        Move::Orbit => "ui.shortcuts.move.orbit",
        Move::Pan => "ui.shortcuts.move.pan",
        Move::Zoom => "ui.shortcuts.move.zoom",
    }
}
