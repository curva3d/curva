//! The Views panel (plan `ui-frame.md` §7e, spec `layouts-and-views-panels.md` §2.2): one list of
//! every saved view in its folder, with its scale and the sheets known to show it. A click opens
//! the view, a right-click has the rest, and a row is dragged onto a folder. What the rows and
//! menus ask for is done in `asked`.

mod asked;

use super::layer_tools::name_matches;
use crate::icons::panels::{self as icon, PanelIcon};
use crate::*;
use asked::Asked;
use curva_document::layouts::scale_text;
use curva_document::{DEFAULT_VIEW_FOLDERS, SavedView, default_view_folder};
use std::collections::BTreeSet;

/// The scales offered for a flat view, as model lengths to one on paper.
const SCALES: [f64; 9] = [5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0];

/// A row of the list, by its name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Row {
    View(String),
    /// A folder of the user's own.
    Folder(String),
}

/// What the Views panel remembers between frames.
#[derive(Default)]
pub(crate) struct ViewsUi {
    /// What the search box holds.
    search: String,
    /// The folders folded shut.
    shut: BTreeSet<String>,
    /// The row being renamed, its name so far, and whether it was given the keyboard.
    renaming: Option<(Row, String, bool)>,
}

/// A view dragged by its row.
struct Dragged(String);

/// Whether a folder is one every model has, named by Curva.
fn is_standard(folder: &str) -> bool {
    DEFAULT_VIEW_FOLDERS.contains(&folder)
}

/// The words for a standard folder; the user's own say their names.
fn title_key(folder: &str) -> Option<&'static str> {
    Some(match folder {
        "Plan" => "ui.views.plans",
        "Section" => "ui.views.sections",
        "Elevation" => "ui.views.elevations",
        "3D" => "ui.views.deep",
        _ => return None,
    })
}

/// The icon of a view in the standard folder `folder` of its kind.
fn kind_icon(folder: &str) -> PanelIcon {
    match folder {
        "Plan" => icon::flat_view,
        "Section" => icon::section_view,
        "Elevation" => icon::home,
        _ => icon::solid_view,
    }
}

impl Curva {
    /// The Views panel's contents.
    pub(crate) fn views_panel(&mut self, ui: &mut egui::Ui) {
        let mut asked = self.views_head(ui);
        ui_kit::scroll(ui, ui_kit::Scroll::Down, |ui| {
            ui_kit::with_gap(ui, 0.0, |ui| {
                asked = self.view_folder_rows(ui).or(asked.take());
            });
        });
        if let Some(asked) = asked {
            self.views_asked(asked);
        }
    }

    /// A folder's name as the panel shows it: the standard ones in the user's language.
    fn view_folder_title(&self, folder: &str) -> String {
        title_key(folder).map_or_else(
            || folder.to_owned(),
            |key| self.text.render(&Message::new(key)),
        )
    }

    /// The search field, and the plus with what can be made.
    fn views_head(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let (hint, name) = (say("ui.views.search"), say("ui.views.add"));
        let about = self.about("ui.views.add");
        let on_model = self.open_layout().is_none();
        let plans = self.doc.views().iter().any(|view| view.kind == "Top")
            && !self.doc.state().levels.is_empty();
        let mut asked = None;
        let mut search = std::mem::take(&mut self.frames.views_ui.search);
        let add = |ui: &mut egui::Ui| {
            let mut item = |ui: &mut egui::Ui, enabled, key, does| {
                if ui_kit::menu_item(ui, enabled, say(key), None).clicked() {
                    asked = Some(does);
                }
            };
            item(ui, on_model, "ui.views.save", Asked::Save);
            item(ui, plans, "ui.views.per_level", Asked::PlanPerLevel);
            ui_kit::menu_line(ui);
            item(ui, true, "ui.layouts.new_folder", Asked::NewFolder);
        };
        ui_kit::search_with_plus(ui, &mut search, &hint, &name, || about, add);
        self.frames.views_ui.search = search;
        asked
    }

    /// The saved view the viewport in use shows, while the model is on screen.
    fn shown_view(&self) -> Option<&SavedView> {
        let name = self.panes[self.active].named.as_deref()?;
        self.open_layout()
            .is_none()
            .then(|| self.doc.saved_view(name))?
    }

    /// Every folder with its views: the standard ones that hold any, and the user's.
    fn view_folder_rows(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let mut folders = self.doc.view_folders();
        // As drawn: the 3D views first, then the flat ones, then the user's own folders.
        folders.sort_by_key(|folder| folder != "3D");
        if self.doc.views().is_empty() && folders.iter().all(|folder| is_standard(folder)) {
            return self.standard_view_rows(ui);
        }
        let search = self.frames.views_ui.search.trim().to_owned();
        let (mut asked, mut any) = (None, false);
        for folder in folders {
            let inside: Vec<SavedView> = self
                .doc
                .views_in_folder(&folder)
                .into_iter()
                .filter(|view| search.is_empty() || name_matches(&view.name, &search))
                .cloned()
                .collect();
            if inside.is_empty() && (is_standard(&folder) || !search.is_empty()) {
                continue;
            }
            any = true;
            asked = self.view_folder_row(ui, &folder).or(asked);
            if search.is_empty() && self.frames.views_ui.shut.contains(&folder) {
                continue;
            }
            for view in &inside {
                asked = self.view_row(ui, view).or(asked);
            }
            if inside.is_empty() {
                self.empty_folder(ui);
            }
        }
        if !any {
            ui.label(self.text.render(&Message::new("ui.views.no_match")));
        }
        asked
    }

    /// Before any view is saved: the two a new model opens with, so the list says what it is for.
    fn standard_view_rows(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let mut asked = None;
        for view in [StandardView::Perspective, StandardView::Top] {
            let folder = default_view_folder(view.key());
            asked = self.view_folder_row(ui, folder).or(asked);
            if self.frames.views_ui.shut.contains(folder) {
                continue;
            }
            let pane = &self.panes[self.active];
            let on = self.open_layout().is_none() && pane.view == view && pane.named.is_none();
            let name = self.text.render(&Message::new(view_label(view)));
            let row = ui_kit::list_row(ui, false, on, |ui| {
                ui_kit::tight(ui);
                ui_kit::tree_indent(ui, 1.0);
                ui_kit::tree_icon(ui, kind_icon(folder));
                ui_kit::row_words(ui, name);
            });
            if row.clicked() {
                asked = Some(Asked::OpenStandard(view));
            }
        }
        asked
    }

    fn empty_folder(&self, ui: &mut egui::Ui) {
        let word = self.text.render(&Message::new("ui.views.empty"));
        ui_kit::list_row(ui, false, false, |ui| {
            ui_kit::tree_indent(ui, 1.5);
            ui_kit::row_words(ui, ui_kit::quiet(word));
        });
    }

    /// A folder's row. A view dropped on it goes in it.
    fn view_folder_row(&mut self, ui: &mut egui::Ui, folder: &str) -> Option<Asked> {
        let title = self.view_folder_title(folder);
        let own = (!is_standard(folder)).then(|| Row::Folder(folder.to_owned()));
        let shut = self.frames.views_ui.shut.contains(folder);
        let mut asked = None;
        let shown = ui_kit::folder_row(ui, (icon::folder, &title), shut, |ui| {
            let typing = own.as_ref().and_then(|row| self.rename_view_field(ui, row));
            if typing == Some(true) {
                asked = Some(Asked::Renamed);
            }
            typing.is_some()
        });
        if shown.turned || shown.row.clicked() {
            asked = Some(Asked::Fold(folder.to_owned()));
        }
        ui_kit::drop_outline::<Dragged>(ui, &shown.row, shown.row.rect);
        if let Some(dragged) = ui_kit::dropped::<Dragged>(&shown.row) {
            asked = Some(Asked::MoveTo(dragged.0.clone(), folder.to_owned()));
        }
        self.view_folder_menu(&shown.row, own).or(asked)
    }

    /// A view's row: its kind, its name, its scale and the sheets known to show it.
    fn view_row(&mut self, ui: &mut egui::Ui, view: &SavedView) -> Option<Asked> {
        let row = Row::View(view.name.clone());
        let on = self.shown_view().is_some_and(|shown| shown.id == view.id);
        let sheets = self.sheets_of_view(view.id);
        let mut asked = None;
        let response = ui_kit::list_row(ui, false, on, |ui| {
            ui_kit::tight(ui);
            ui_kit::tree_indent(ui, 1.0);
            ui_kit::tree_icon(ui, kind_icon(default_view_folder(&view.kind)));
            if let Some(done) = self.rename_view_field(ui, &row) {
                asked = done.then_some(Asked::Renamed);
                return;
            }
            let marks = |ui: &mut egui::Ui| {
                if !sheets.is_empty() {
                    ui_kit::row_words(ui, sheets.join(", "));
                    ui.add_space(ui_kit::TIGHT_GAP);
                }
                if let Some(scale) = view.scale {
                    ui_kit::row_words(ui, ui_kit::quiet(scale_text(scale)));
                }
            };
            ui_kit::row_marks(ui, marks, |ui| ui_kit::row_words(ui, &view.name));
        });
        ui_checks::note_spot(ui.ctx(), ("view", &view.name), response.rect);
        let response = response.interact(egui::Sense::click_and_drag());
        response.dnd_set_drag_payload(Dragged(view.name.clone()));
        if response.clicked() && asked.is_none() {
            asked = Some(Asked::Open(view.name.clone()));
        }
        self.view_row_menu(&response, view, on).or(asked)
    }

    /// The numbers of the sheets made from this view, or their names where they have none.
    fn sheets_of_view(&self, view: u64) -> Vec<String> {
        let made = self.doc.clone_sheet_folders().iter();
        made.flat_map(|folder| &folder.sheets)
            .filter(|sheet| sheet.view == view)
            .filter_map(|sheet| {
                let layouts = self.doc.layouts();
                let index = layouts.iter().position(|held| held.id == sheet.sheet)?;
                let named = || sheets::layout_title(&self.text, &layouts[index], index);
                Some(layouts[index].number().map_or_else(named, str::to_owned))
            })
            .collect()
    }

    /// The field of the row being renamed. `None` for any other row; else whether the typing is
    /// done.
    fn rename_view_field(&mut self, ui: &mut egui::Ui, row: &Row) -> Option<bool> {
        let renaming = self.frames.views_ui.renaming.as_mut();
        let (_, name, begun) = renaming.filter(|(renaming, ..)| renaming == row)?;
        let new = !*begun;
        let width = ui.available_width();
        let field = ui_kit::rename_field(ui, (name, begun), width);
        if field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            // Escape leaves the name as it was.
            name.clear();
        }
        Some(!new && field.lost_focus())
    }

    /// The menu on a folder's row: `own` is the row of a folder of the user's.
    fn view_folder_menu(&self, response: &egui::Response, own: Option<Row>) -> Option<Asked> {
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
    fn view_row_menu(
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
            item(ui, on, "ui.views.set_here", Asked::SetView(name()));
            ui_kit::menu_line(ui);
            let rename = Asked::Rename(Row::View(name()));
            item(ui, true, "ui.layouts.rename", rename);
            item(ui, true, "ui.views.duplicate", Asked::Duplicate(name()));
            asked = self.view_choices(ui, view).or(asked.take());
            ui_kit::menu_line(ui);
            if ui_kit::menu_danger(ui, say("ui.views.delete")).clicked() {
                asked = Some(Asked::Delete(name()));
            }
            if asked.is_some() {
                ui.close();
            }
        });
        asked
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_standard_folder_has_words_of_its_own() {
        let keys: BTreeSet<_> = DEFAULT_VIEW_FOLDERS
            .iter()
            .map(|folder| title_key(folder).expect("a standard folder has words"))
            .collect();
        assert_eq!(keys.len(), DEFAULT_VIEW_FOLDERS.len());
        assert_eq!(title_key("Competition"), None);
    }
}
