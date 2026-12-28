//! File templates: the list `New` shows, the question of `SaveAsTemplate`, and the one new files start
//! with. A new file from the keys or at the start takes that one at once; "New from template…" shows
//! the list. What a template keeps is in `curva_document::file_templates`.

use crate::*;
use curva_commands::Panel;
use curva_document::file_templates::{self, BUILT_IN, EMPTY, is_built_in};

/// The two windows, while they are open.
#[derive(Default)]
pub(crate) struct FileTemplates {
    /// The names listed and the one chosen, while `New` asks.
    choosing: Option<(Vec<String>, String)>,
    /// The name typed and whether the objects go along, while `SaveAsTemplate` asks.
    saving: Option<(String, bool)>,
    /// Whether the `New` that runs takes the default without asking.
    at_once: bool,
}

/// The names to choose from: Curva's own, "Empty" first, then the person's.
fn names() -> Vec<String> {
    let own = file_templates::folder().map(|folder| file_templates::names_in(&folder));
    let own = own.unwrap_or_default();
    let own = own.into_iter().filter(|name| !is_built_in(name));
    BUILT_IN
        .iter()
        .map(|&name| name.to_owned())
        .chain(own)
        .collect()
}

/// The folder of the person's own file templates.
pub(crate) fn use_own_folder() {
    if let Some(folder) = recovery::app_folder() {
        file_templates::use_folder(folder.join("file-templates"));
    }
}

/// The words for a name: Curva's own in the language in use.
fn words(name: &str, text: &Translations) -> String {
    if name == EMPTY {
        return text.render(&Message::new("ui.file_template.empty"));
    }
    name.to_owned()
}

impl Curva {
    /// Makes the next `New` start with the default file template, as its keys do.
    pub(crate) fn new_at_once(&mut self) {
        self.file_templates.at_once = true;
    }

    /// The default file template's model, or `None` for an empty one. One that is missing or
    /// damaged is said in the command line, and the file starts empty.
    fn default_template(&mut self) -> Option<Document> {
        let name = self.settings.file_template.clone();
        match file_templates::start(&name, file_templates::folder().as_deref()) {
            Ok(model) => model,
            Err(error) => {
                let line = Message::with("ui.file_template.unread", vec![name, error.0]);
                self.processor.note(self.text.render(&line));
                None
            }
        }
    }

    /// Curva opens with the default file template when no file was given.
    pub(crate) fn start_with_template(&mut self) {
        if let Some(model) = self.default_template() {
            self.doc.replace_with(model);
        }
    }

    /// Shows the window a command asks for, and answers the command.
    pub(crate) fn file_template_windows(&mut self, ctx: &egui::Context) {
        let asks = self.processor.current_request().and_then(|r| r.panel);
        if !self.processor.is_running() {
            self.file_templates.at_once = false;
        }
        if asks == Some(Panel::FileTemplates) {
            self.choose_template(ctx);
        } else {
            self.file_templates.choosing = None;
        }
        if asks == Some(Panel::SaveTemplate) {
            self.name_template(ctx);
        } else {
            self.file_templates.saving = None;
        }
    }

    /// The list of file templates; a double-click or Return starts with the one chosen.
    fn choose_template(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.file_templates.at_once) {
            let found = self.default_template().is_some();
            let name = if found {
                &self.settings.file_template
            } else {
                EMPTY
            };
            self.processor.submit(&mut self.doc, name);
            return;
        }
        let (names, mut chosen) = self.file_templates.choosing.take().unwrap_or_else(|| {
            let names = names();
            let last = &self.settings.last_file_template;
            let at = names.iter().position(|name| name == last).unwrap_or(0);
            let chosen = names[at].clone();
            (names, chosen)
        });
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let buttons = [
            ui_kit::main_choice(say("ui.file_template.create")),
            ui_kit::other_choice(say("ui.units.cancel")),
        ];
        let mut double = false;
        let title = say("ui.file_template.new");
        let answer = ui_kit::dialog(ctx, "new file", &title, &buttons, |ui| {
            ui_kit::scroll_list(ui, ui_kit::DIALOG_LIST, |ui| {
                for name in &names {
                    let row = ui_kit::list_row(ui, false, *name == chosen, |ui| {
                        ui.add_space(ui_kit::CONTROL_PAD);
                        ui_kit::row_words(ui, words(name, &self.text));
                    });
                    ui_checks::note_spot(ui.ctx(), ("file template", name), row.rect);
                    if row.clicked() || row.double_clicked() {
                        chosen.clone_from(name);
                    }
                    double |= row.double_clicked();
                }
            });
        });
        match answer {
            Some(1) => self.processor.cancel(&mut self.doc),
            Some(_) => self.start_from(&chosen),
            None if double => self.start_from(&chosen),
            None => self.file_templates.choosing = Some((names, chosen)),
        }
    }

    /// Starts from the one called `name` and keeps it as the one last used.
    fn start_from(&mut self, name: &str) {
        if self.settings.last_file_template != name {
            name.clone_into(&mut self.settings.last_file_template);
            self.save_settings();
        }
        self.processor.submit(&mut self.doc, name);
    }

    /// The name of a new file template, and whether the objects go along. The command asks itself
    /// before another one of that name is replaced.
    fn name_template(&mut self, ctx: &egui::Context) {
        let (mut name, mut with_objects) = self.file_templates.saving.take().unwrap_or_default();
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let buttons = [
            ui_kit::main_choice(say("ui.menu.save")),
            ui_kit::other_choice(say("ui.units.cancel")),
        ];
        let title = say("ui.file_template.save");
        let mut entered = false;
        let answer = ui_kit::dialog(ctx, "save template", &title, &buttons, |ui| {
            entered = ui_kit::name_field(ui, &mut name);
            ui.add_space(ui_kit::ROW_GAP);
            let words = ["ui.file_template.without", "ui.file_template.with"].map(say);
            ui_kit::either(ui, &mut with_objects, words);
            ui.label(ui_kit::caption(say("ui.file_template.sheets")));
        });
        let named = !name.trim().is_empty();
        if answer == Some(1) {
            self.processor.cancel(&mut self.doc);
        } else if named && (answer == Some(0) || entered) {
            self.processor.submit(&mut self.doc, name.trim());
            // A name that cannot be used has ended the command.
            if self.processor.is_running() {
                let kept = if with_objects {
                    "WithObjects"
                } else {
                    "WithoutObjects"
                };
                self.processor.submit(&mut self.doc, kept);
            }
        } else {
            self.file_templates.saving = Some((name, with_objects));
        }
    }
}

/// Settings: the file template that new files start with.
pub(crate) fn default_choice(
    ui: &mut egui::Ui,
    settings: &mut theme::Settings,
    text: &Translations,
) {
    let say = |key: &'static str| text.render(&Message::new(key));
    let note = say("ui.file_template.default_note");
    ui_kit::setting(ui, &say("ui.file_template.default"), Some(&note), |ui| {
        let shown = words(&settings.file_template, text);
        ui_kit::dropdown(ui, "file template", shown, |ui| {
            for name in names() {
                let row = words(&name, text);
                ui_kit::pick(ui, &mut settings.file_template, name, row);
            }
        });
    });
}
