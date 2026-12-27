//! The menus along the top bar: File, Edit, View and Help (owner, 23 November 2026, after Apple's
//! guidelines: every command has a menu home with its shortcut beside it, and an ellipsis marks
//! the items that ask for more before they act).

use crate::*;

/// An edit asked for from the Edit menu, carried out by the same code as its keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditAction {
    Undo,
    Redo,
    /// Undo this many steps at once, from the Undo Several list.
    UndoTo(usize),
    Cut,
    Copy,
    Paste,
}

/// The pieces the View menu can show, with their names' keys.
const SHOWN_PIECES: &[layout::Piece] = &[
    layout::Piece::CommandTabs,
    layout::Piece::Display,
    layout::Piece::Status,
    layout::Piece::Layers,
    layout::Piece::Properties,
    layout::Piece::Command,
    layout::Piece::Agent,
    layout::Piece::Styles,
];

/// The item that runs `New` with its list, where "New" starts at once.
const FROM_TEMPLATE: &str = "New from Template";

impl Curva {
    /// The menus' row in the top bar. Returns a command to run.
    pub(crate) fn menus(&mut self, ui: &mut egui::Ui) -> Option<&'static str> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let (file, edit, commands, view, help) = (
            say("ui.menu.file"),
            say("ui.menu.edit"),
            say("ui.menu.commands"),
            say("ui.menu.view"),
            say("ui.menu.help"),
        );
        let mut chosen = None;
        ui.menu_button(file, |ui| chosen = self.file_menu(ui));
        ui.menu_button(edit, |ui| {
            if let Some(name) = self.edit_menu(ui) {
                chosen = Some(name);
            }
        });
        // One menu for the commands of every area, so the top row gains one item, not five.
        ui.menu_button(commands, |ui| {
            if let Some(name) = self.area_menus(ui) {
                chosen = Some(name);
            }
        });
        ui.menu_button(view, |ui| {
            if let Some(name) = self.view_menu(ui) {
                chosen = Some(name);
            }
        });
        ui.menu_button(help, |ui| self.help_menu(ui));
        chosen
    }

    /// File: New, which starts with the default file template, New from Template…, which lists them,
    /// Open…, Save, Save As…, Save as Template…, then Import…, Export…, Export Selected…, then Print….
    fn file_menu(&mut self, ui: &mut egui::Ui) -> Option<&'static str> {
        let selected = !self.doc.selection().is_empty();
        let items: [(&str, &str, Option<&str>, bool); 11] = [
            ("New", "ui.menu.new", Some("Ctrl+N"), true),
            (FROM_TEMPLATE, "ui.menu.new_from", None, true),
            ("Open", "ui.menu.open", Some("Ctrl+O"), true),
            ("Save", "ui.menu.save", Some("Ctrl+S"), true),
            ("SaveAs", "ui.menu.save_as", Some("Ctrl+Shift+S"), true),
            ("SaveAsTemplate", "ui.menu.save_template", None, true),
            ("", "", None, true),
            ("Import", "ui.menu.import", None, true),
            ("Export", "ui.menu.export", None, true),
            ("ExportSelected", "ui.menu.export_selected", None, selected),
            ("Print", "ui.menu.print", None, true),
        ];
        match self.menu_items(ui, &items) {
            Some("New") => {
                self.new_at_once();
                Some("New")
            }
            Some(FROM_TEMPLATE) => Some("New"),
            other => other,
        }
    }

    /// The items of a menu that each run a command; an empty name is a separator.
    fn menu_items(
        &self,
        ui: &mut egui::Ui,
        items: &[(&'static str, &'static str, Option<&str>, bool)],
    ) -> Option<&'static str> {
        let mut chosen = None;
        for (name, key, keys, enabled) in items {
            if name.is_empty() {
                ui_kit::menu_line(ui);
                continue;
            }
            let label = self.text.render(&Message::new(key));
            if ui_kit::menu_item(ui, *enabled, label, *keys).clicked() {
                chosen = Some(*name);
                ui.close();
            }
        }
        chosen
    }

    /// The commands of each area of the command bar's tabs (Draw, Architecture, Modify, Annotate,
    /// Views), as submenus. Each tab is a heading with its commands under it, shown by name as
    /// the bar's tiles show them, so a command on the bar is in its menu by the same table.
    fn area_menus(&mut self, ui: &mut egui::Ui) -> Option<&'static str> {
        let mut chosen = None;
        for group in crate::command_bar::ARCHITECTURE_GROUPS {
            let title = self.text.render(&Message::new(group.name));
            ui_kit::submenu(ui, title, |ui| {
                for (index, tab) in group.tabs.iter().enumerate() {
                    if index > 0 {
                        ui_kit::menu_line(ui);
                    }
                    let heading = self.text.render(&Message::new(tab.name));
                    ui_kit::menu_heading(ui, &heading);
                    for name in tab.commands {
                        if ui_kit::menu_item(ui, true, name, None).clicked() {
                            chosen = Some(*name);
                            ui.close();
                        }
                    }
                }
            });
        }
        chosen
    }

    /// Edit: Undo and Redo, the clipboard and Delete, selecting, then Settings….
    fn edit_menu(&mut self, ui: &mut egui::Ui) -> Option<&'static str> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let selected = !self.doc.selection().is_empty();
        let held = !self.clipboard.is_empty();
        // The Undo and Redo lines name the step they take back, as "Undo Move".
        let named = |key: &'static str, name: Option<&str>| match name {
            Some(name) => self.text.render(&Message::with(key, vec![name.to_owned()])),
            None => say(key),
        };
        let undo_label = named("ui.menu.undo_named", self.doc.undo_name());
        let redo_label = named("ui.menu.redo_named", self.doc.redo_name());
        let undo_list = self.doc.undo_names();
        let edits = [
            (EditAction::Undo, undo_label, "Ctrl+Z", true),
            (EditAction::Redo, redo_label, "Ctrl+Y", true),
            (EditAction::Cut, say("ui.menu.cut"), "Ctrl+X", selected),
            (EditAction::Copy, say("ui.menu.copy"), "Ctrl+C", selected),
            (EditAction::Paste, say("ui.menu.paste"), "Ctrl+V", held),
        ];
        let mut wanted = None;
        for (index, (action, label, keys, enabled)) in edits.into_iter().enumerate() {
            if index == 2 {
                // The steps to undo several at once, newest first, under the two undo lines.
                ui.add_enabled_ui(!undo_list.is_empty(), |ui| {
                    ui_kit::submenu(ui, say("ui.menu.undo_several"), |ui| {
                        for (back, name) in undo_list.iter().enumerate() {
                            if ui_kit::menu_item(ui, true, name.clone(), None).clicked() {
                                wanted = Some(EditAction::UndoTo(back + 1));
                                ui.close();
                            }
                        }
                    });
                });
                ui_kit::menu_line(ui);
            }
            if ui_kit::menu_item(ui, enabled, label, Some(keys)).clicked() {
                wanted = Some(action);
                ui.close();
            }
        }
        self.bar.wanted_edit = wanted;
        let rest: [(&str, &str, Option<&str>, bool); 4] = [
            ("Delete", "ui.menu.delete", Some("Del"), selected),
            ("", "", None, true),
            ("SelAll", "ui.menu.select_all", Some("Ctrl+A"), true),
            ("SelNone", "ui.menu.select_none", Some("Esc"), selected),
        ];
        let chosen = self.menu_items(ui, &rest);
        ui_kit::menu_line(ui);
        if ui_kit::menu_item(ui, true, say("ui.menu.settings"), Some("Ctrl+,")).clicked() {
            self.open_settings(SettingsTab::General);
            ui.close();
        }
        chosen
    }

    /// View: the panels to bring back, Hide Panels, Focus View, and Zoom Extents.
    fn view_menu(&mut self, ui: &mut egui::Ui) -> Option<&'static str> {
        for piece in SHOWN_PIECES.iter().copied() {
            let name = self.text.render(&Message::new(piece.name_key()));
            if ui_kit::menu_item(ui, true, name, None).clicked() {
                self.open_piece(piece);
                ui.close();
            }
        }
        ui_kit::menu_line(ui);
        let focus = self.text.render(&Message::new("ui.menu.focus"));
        if ui_kit::menu_item(ui, true, focus, Some("F12")).clicked() {
            self.toggle_panels();
            ui.close();
        }
        let focus = self.text.render(&Message::new("ui.menu.focus_view"));
        if ui_kit::menu_item(ui, true, focus, Some("Shift+F12")).clicked() {
            self.ask_focus(true);
            ui.close();
        }
        let items: [(&str, &str, Option<&str>, bool); 1] =
            [("ZoomExtents", "ui.menu.zoom_extents", None, true)];
        self.menu_items(ui, &items)
    }

    /// Help: Curva's documentation, and About Curva.
    fn help_menu(&mut self, ui: &mut egui::Ui) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        if ui_kit::menu_item(ui, true, say("ui.menu.docs"), None).clicked() {
            open_link("https://curva3d.com/docs/");
            ui.close();
        }
        ui_kit::menu_line(ui);
        if ui_kit::menu_item(ui, true, say("ui.menu.about"), None).clicked() {
            self.open_settings(SettingsTab::About);
            ui.close();
        }
    }
}
