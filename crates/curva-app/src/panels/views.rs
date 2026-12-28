//! The Views panel (plan `ui-frame.md` §7e, spec `layouts-and-views-panels.md` §2.2): one list of
//! every saved view in its folder or under its level, with its scale and the layouts it is on. A
//! click opens the view, a right-click has the rest (`menus`), and a row is dragged onto a folder,
//! onto a layout's row or onto the open layout. What the rows and menus ask for is done in `asked`.

mod asked;
mod menus;

use super::layer_tools::name_matches;
use crate::icons::panels::{self as icon, PanelIcon};
use crate::*;
use asked::Asked;
use curva_document::layouts::scale_text;
use curva_document::{DEFAULT_VIEW_FOLDERS, SavedView, default_view_folder};
use std::collections::BTreeSet;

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
    /// Whether the views are listed under their levels instead of in their folders.
    by_level: bool,
    /// The row being renamed, its name so far, and whether it was given the keyboard.
    renaming: Option<(Row, String, bool)>,
}

/// A view dragged by its row, by its name.
pub(crate) struct DraggedView(pub(crate) String);

/// A part of the list: a folder's views, or a level's.
struct Group {
    /// What folds it, no other group's: its folder, or its level's name.
    key: String,
    title: String,
    /// The folder it is, when it is one.
    folder: Option<String>,
    views: Vec<SavedView>,
}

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
pub(crate) fn kind_icon(folder: &str) -> PanelIcon {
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
        let levels = !self.doc.state().levels.is_empty() && !self.doc.views().is_empty();
        let plans = levels && self.doc.views().iter().any(|view| view.kind == "Top");
        let viewpoints: Vec<String> = self.doc.viewpoints().into_iter().map(|p| p.name).collect();
        let by_level = self.frames.views_ui.by_level;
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
            if !viewpoints.is_empty() {
                ui_kit::submenu(ui, say("ui.views.from_viewpoint"), |ui| {
                    for (index, name) in viewpoints.iter().enumerate() {
                        if ui_kit::menu_item(ui, true, name, None).clicked() {
                            asked = Some(Asked::FromViewpoint(index + 1));
                        }
                    }
                });
            }
            ui_kit::menu_line(ui);
            if ui_kit::menu_item(ui, true, say("ui.layouts.new_folder"), None).clicked() {
                asked = Some(Asked::NewFolder);
            }
            let clones = ui_kit::menu_item(ui, levels, say("ui.views.new_clone"), None);
            if ui_kit::described(clones, || say("ui.views.new_clone_about").into()).clicked() {
                asked = Some(Asked::NewCloneFolder);
            }
            ui_kit::menu_line(ui);
            if ui_kit::menu_choice(ui, by_level, &say("ui.views.by_level")).clicked() {
                asked = Some(Asked::ByLevel(!by_level));
            }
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

    /// Every folder with its views, or every level with those of its plans.
    fn view_folder_rows(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let own = self.doc.view_folders();
        if self.doc.views().is_empty() && own.iter().all(|folder| is_standard(folder)) {
            return self.standard_view_rows(ui);
        }
        let search = self.frames.views_ui.search.trim().to_owned();
        let (mut asked, mut any) = (None, false);
        let groups = if self.frames.views_ui.by_level {
            self.level_groups()
        } else {
            self.folder_groups()
        };
        for mut group in groups {
            let found = |view: &SavedView| search.is_empty() || name_matches(&view.name, &search);
            group.views.retain(found);
            let own = group
                .folder
                .as_ref()
                .is_some_and(|folder| !is_standard(folder));
            if group.views.is_empty() && !(own && search.is_empty()) {
                continue;
            }
            any = true;
            asked = self.view_folder_row(ui, &group).or(asked);
            if search.is_empty() && self.frames.views_ui.shut.contains(&group.key) {
                continue;
            }
            for view in &group.views {
                asked = self.view_row(ui, view).or(asked);
            }
            if group.views.is_empty() {
                self.empty_folder(ui);
            }
        }
        if !any {
            ui.label(self.text.render(&Message::new("ui.views.no_match")));
        }
        asked
    }

    /// The folders. As drawn: the 3D views first, then the flat ones, then the user's own.
    fn folder_groups(&self) -> Vec<Group> {
        let mut folders = self.doc.view_folders();
        folders.sort_by_key(|folder| folder != "3D");
        let group = |folder: String| Group {
            key: folder.clone(),
            title: self.view_folder_title(&folder),
            views: self
                .doc
                .views_in_folder(&folder)
                .into_iter()
                .cloned()
                .collect(),
            folder: Some(folder),
        };
        folders.into_iter().map(group).collect()
    }

    /// The levels from the lowest up, each with the views of its plan, then the other views.
    fn level_groups(&self) -> Vec<Group> {
        let levels = &self.doc.state().levels;
        let group = |(level, views): (Option<u64>, Vec<u64>)| {
            let title = level.and_then(|id| levels.get(id)).map_or_else(
                || self.text.render(&Message::new("ui.views.no_level")),
                |level| level.name.clone(),
            );
            let views = views.into_iter().filter_map(|id| self.doc.view_by_id(id));
            Group {
                key: format!("level {level:?}"),
                title,
                folder: None,
                views: views.cloned().collect(),
            }
        };
        self.doc.views_by_level().into_iter().map(group).collect()
    }

    /// Before any view is saved: the two a new model opens with, so the list says what it is for.
    fn standard_view_rows(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let mut asked = None;
        for view in [StandardView::Perspective, StandardView::Top] {
            let folder = default_view_folder(view.key());
            let group = Group {
                key: folder.to_owned(),
                title: self.view_folder_title(folder),
                folder: Some(folder.to_owned()),
                views: Vec::new(),
            };
            asked = self.view_folder_row(ui, &group).or(asked);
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

    /// A folder's row, or a level's. A view dropped on a folder goes in it.
    fn view_folder_row(&mut self, ui: &mut egui::Ui, group: &Group) -> Option<Asked> {
        let own = group
            .folder
            .clone()
            .filter(|folder| !is_standard(folder))
            .map(Row::Folder);
        let shut = self.frames.views_ui.shut.contains(&group.key);
        // A folder that keeps a view for each level says how many it has.
        let clones = group.folder.as_deref();
        let clones = clones.and_then(|folder| self.doc.clone_view_folder(folder));
        let count = clones.map_or_else(String::new, |folder| folder.levels.len().to_string());
        let icon: PanelIcon = match (&group.folder, clones) {
            (None, _) => icon::levels,
            (Some(_), None) => icon::folder,
            (Some(_), Some(_)) => icon::clone_folder,
        };
        let mut asked = None;
        let shown = ui_kit::folder_row(ui, (icon, &group.title, &count), shut, |ui| {
            let typing = own.as_ref().and_then(|row| self.rename_view_field(ui, row));
            if typing == Some(true) {
                asked = Some(Asked::Renamed);
            }
            typing.is_some()
        });
        if shown.turned || shown.row.clicked() {
            asked = Some(Asked::Fold(group.key.clone()));
        }
        let Some(folder) = &group.folder else {
            return asked;
        };
        ui_kit::drop_outline::<DraggedView>(ui, &shown.row, shown.row.rect);
        if let Some(dragged) = ui_kit::dropped::<DraggedView>(&shown.row) {
            asked = Some(Asked::MoveTo(dragged.0.clone(), folder.clone()));
        }
        self.view_folder_menu(&shown.row, own).or(asked)
    }

    /// A view's row: its kind, its name, its scale, and the layouts it is on or a ring.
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
                let say = |key: &'static str| self.text.render(&Message::new(key));
                if sheets.is_empty() {
                    ui_kit::whole_text(ui_kit::unplaced_ring(ui), say("ui.views.on_none"));
                } else {
                    ui_kit::row_words(ui, sheets.join(", "));
                }
                ui.add_space(ui_kit::TIGHT_GAP);
                if let Some(scale) = view.scale {
                    ui_kit::row_words(ui, ui_kit::quiet(scale_text(scale)));
                }
                if view.locked {
                    ui_kit::whole_text(ui_kit::row_sign(ui, "lock"), say("ui.views.locked"));
                }
            };
            ui_kit::row_marks(ui, marks, |ui| ui_kit::row_words(ui, &view.name));
        });
        ui_checks::note_spot(ui.ctx(), ("view", &view.name), response.rect);
        let response = response.interact(egui::Sense::click_and_drag());
        response.dnd_set_drag_payload(DraggedView(view.name.clone()));
        if response.clicked() && asked.is_none() {
            asked = Some(Asked::Open(view.name.clone()));
        }
        self.view_row_menu(&response, view, on).or(asked)
    }

    /// The numbers of the layouts this view is on, or their names where they have none.
    fn sheets_of_view(&self, view: u64) -> Vec<String> {
        let layouts = self.doc.layouts();
        let placed = self.doc.view_placement(view).into_iter();
        let named = |(sheet, number): (u64, String)| {
            let index = layouts.iter().position(|held| held.id == sheet)?;
            Some(if number.is_empty() {
                sheets::layout_title(&self.text, &layouts[index], index)
            } else {
                number
            })
        };
        placed.filter_map(named).collect()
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
