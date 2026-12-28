//! The menus of the Views panel: on a folder's row and on a view's.

use super::asked::Asked;
use super::{Row, is_standard};
use crate::*;
use curva_document::layouts::scale_text;
use curva_document::{SavedView, default_view_folder};

/// The scales offered for a flat view, as model lengths to one on paper.
const SCALES: [f64; 9] = [5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0];

impl Curva {
    /// The menu on a folder's row: `own` is the row of a folder of the user's.
    pub(super) fn view_folder_menu(
        &self,
        response: &egui::Response,
        own: Option<Row>,
    ) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut asked = None;
        response.context_menu(|ui| {
            let mut item = |ui: &mut egui::Ui, key, does| {
                if ui_kit::menu_item(ui, true, say(key), None).clicked() {
                    asked = Some(does);
                }
            };
            item(ui, "ui.layouts.new_folder", Asked::NewFolder);
            if let Some(Row::Folder(name)) = own {
                let rename = Asked::Rename(Row::Folder(name.clone()));
                item(ui, "ui.layouts.rename", rename);
                ui_kit::menu_line(ui);
                let delete = ui_kit::menu_danger(ui, say("ui.layouts.delete_folder"));
                let keeps = || say("ui.views.folder_keeps").into();
                if ui_kit::described(delete, keeps).clicked() {
                    asked = Some(Asked::DeleteFolder(name));
                }
            }
        });
        asked
    }

    /// The menu on a view's row, which is `on` screen or not.
    pub(super) fn view_row_menu(
        &self,
        response: &egui::Response,
        view: &SavedView,
        on: bool,
    ) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut asked = None;
        response.context_menu(|ui| {
            let name = || view.name.clone();
            let mut item = |ui: &mut egui::Ui, enabled, key, does| {
                if ui_kit::menu_item(ui, enabled, say(key), None).clicked() {
                    asked = Some(does);
                }
            };
            item(ui, true, "ui.layouts.open", Asked::Open(name()));
            let free = !view.locked;
            item(ui, on && free, "ui.views.set_here", Asked::SetView(name()));
            ui_kit::menu_line(ui);
            let rename = Asked::Rename(Row::View(name()));
            item(ui, free, "ui.layouts.rename", rename);
            item(ui, true, "ui.views.duplicate", Asked::Duplicate(name()));
            let with = Asked::DuplicateWithAnnotation(name());
            item(ui, true, "ui.views.duplicate_with", with);
            if ui_kit::menu_choice(ui, view.locked, &say("ui.views.locked")).clicked() {
                asked = Some(Asked::Lock(name()));
            }
            asked = self.place_choices(ui, view).or(asked.take());
            if free {
                asked = self.view_choices(ui, view).or(asked.take());
                ui_kit::menu_line(ui);
                asked = self.delete_choice(ui, view).or(asked.take());
            }
            if asked.is_some() {
                ui.close();
            }
        });
        asked
    }

    /// The layouts the view can be placed on, the open one first.
    fn place_choices(&self, ui: &mut egui::Ui, view: &SavedView) -> Option<Asked> {
        let mut layouts: Vec<_> = self.doc.layouts().iter().enumerate().collect();
        if layouts.is_empty() {
            return None;
        }
        let open = self.open_layout();
        layouts.sort_by_key(|(_, layout)| Some(layout.id) != open);
        let mut asked = None;
        let words = self.text.render(&Message::new("ui.views.place"));
        ui_kit::submenu(ui, words, |ui| {
            for (index, layout) in layouts {
                let title = sheets::layout_title(&self.text, layout, index);
                let title = match layout.number() {
                    Some(number) => format!("{number}  {title}"),
                    None => title,
                };
                if ui_kit::menu_item(ui, true, title, None).clicked() {
                    asked = Some(Asked::Place(view.name.clone(), layout.name.clone()));
                }
            }
        });
        asked
    }

    /// Delete. For a view on layouts it opens first, to say which.
    fn delete_choice(&self, ui: &mut egui::Ui, view: &SavedView) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let sheets = self.sheets_of_view(view.id);
        let delete = |ui: &mut egui::Ui| {
            let pressed = ui_kit::menu_danger(ui, say("ui.views.delete")).clicked();
            pressed.then(|| Asked::Delete(view.name.clone()))
        };
        if sheets.is_empty() {
            return delete(ui);
        }
        ui_kit::submenu(ui, say("ui.views.delete"), |ui| {
            let on = Message::with("ui.views.on_layouts", vec![sheets.join(", ")]);
            ui_kit::menu_heading(ui, &self.text.render(&on));
            delete(ui)
        })
        .flatten()
    }

    /// A view's scale and folder, each a menu of its own.
    fn view_choices(&self, ui: &mut egui::Ui, view: &SavedView) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut asked = None;
        let kind = default_view_folder(&view.kind);
        if kind != "3D" {
            ui_kit::submenu(ui, say("ui.views.scale"), |ui| {
                let none = say("ui.views.no_scale");
                if ui_kit::menu_choice(ui, view.scale.is_none(), &none).clicked() {
                    asked = Some(Asked::Scale(view.id, None));
                }
                for to in SCALES {
                    let on = view
                        .scale
                        .is_some_and(|held| (held * to - 1.0).abs() < 1e-9);
                    if ui_kit::menu_choice(ui, on, &scale_text(1.0 / to)).clicked() {
                        asked = Some(Asked::Scale(view.id, Some(1.0 / to)));
                    }
                }
            });
        }
        ui_kit::submenu(ui, say("ui.layouts.folder"), |ui| {
            let listed = view.listed_folder();
            // Of the standard ones, only that of its kind and the one it is in.
            let offered = |folder: &String| {
                !is_standard(folder) || folder == kind || folder.eq_ignore_ascii_case(&listed)
            };
            for folder in self.doc.view_folders().into_iter().filter(offered) {
                let on = folder.eq_ignore_ascii_case(&listed);
                if ui_kit::menu_choice(ui, on, &self.view_folder_title(&folder)).clicked() {
                    asked = Some(Asked::MoveTo(view.name.clone(), folder));
                }
            }
        });
        asked
    }
}
