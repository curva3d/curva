//! The Views panel (spec `layouts-and-views-panels.md` §2.2): every saved view in its folder, with
//! its scale, whether it is locked and the layouts it is on. A click shows the view in the active
//! viewport, as the view command's Restore does. The rows come from `Document::view_rows`, so this
//! file only draws them.

use crate::*;
use curva_document::Grouping;
use curva_document::view_rows::ViewRow;

mod placing;

pub(crate) use placing::ViewDrag;

impl Curva {
    /// The Views panel's contents: each folder's heading, then its views.
    pub(crate) fn views_panel(&mut self, ui: &mut egui::Ui) {
        self.update_thumbnails(ui);
        if self.doc.view_rows().is_empty() {
            ui.label(self.text.render(&Message::new("ui.views.none")));
            self.clone_controls(ui);
            return;
        }
        self.views_toolbar(ui);
        let search = self.frames.views_ui.search.clone();
        let groups = self
            .doc
            .view_rows_grouped(self.frames.views_ui.grouping, &search);
        if groups.is_empty() {
            ui.label(self.text.render(&Message::new("ui.views.no_match")));
        }
        let menu = RowMenu::new(self);
        let no_folder = self.text.render(&Message::new("ui.views.no_folder"));
        let mut shown: Option<(String, bool)> = None;
        let mut action: Option<RowAction> = None;
        for (heading, rows) in groups {
            let title = if heading.is_empty() {
                no_folder.clone()
            } else {
                heading.clone()
            };
            let response = ui.strong(title);
            if self.doc.clone_folder(&heading).is_some() {
                let change = self.text.render(&Message::new("ui.views.change_clone"));
                response.context_menu(|ui| {
                    if ui.button(change).clicked() {
                        self.start_clone_change(&heading);
                        ui.close();
                    }
                });
            }
            for row in &rows {
                if let Some(pick) = self.view_row(ui, row, &menu, &mut action) {
                    shown = Some(pick);
                }
            }
        }
        if let Some(row_action) = action {
            self.run_row_action(row_action);
        }
        self.ask_delete(ui);
        if let Some((name, maximise)) = shown {
            self.show_view_row(&name);
            if maximise {
                self.maximised = Some(self.active);
            }
        }
        self.clone_controls(ui);
        self.clone_change_form(ui);
        self.viewpoints_controls(ui);
    }

    /// The model's plan cuts, one row each, with Make a view (spec `layouts-and-views-panels.md`
    /// §2.2, Viewpoints): the view made from a cut looks from that level's plan, in the Plans
    /// folder, and stays linked to it.
    fn viewpoints_controls(&mut self, ui: &mut egui::Ui) {
        let levels: Vec<(u64, String)> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.id, level.name.clone()))
            .collect();
        // The plan cuts first, then the section lines, each as a viewpoint with its own row.
        let mut rows: Vec<(String, curva_document::viewpoints::Viewpoint)> = levels
            .into_iter()
            .map(|(level, name)| {
                (
                    format!("{name} plan"),
                    curva_document::viewpoints::Viewpoint::Level(level),
                )
            })
            .collect();
        rows.extend(
            self.doc
                .section_viewpoints()
                .into_iter()
                .map(|(object, reference)| {
                    (
                        format!("Section {reference}"),
                        curva_document::viewpoints::Viewpoint::Section(object),
                    )
                }),
        );
        if rows.is_empty() {
            return;
        }
        let heading = self.text.render(&Message::new("ui.views.viewpoints"));
        let make = self.text.render(&Message::new("ui.views.make_view"));
        ui.separator();
        ui.strong(heading);
        for (label, viewpoint) in rows {
            ui.horizontal(|ui| {
                ui.label(label);
                if ui.button(make.as_str()).clicked() {
                    let before = self.doc.state().clone();
                    let made = match viewpoint {
                        curva_document::viewpoints::Viewpoint::Level(level) => {
                            self.doc.make_view_from_level(level)
                        }
                        curva_document::viewpoints::Viewpoint::Section(object) => {
                            self.doc.make_view_from_section(object)
                        }
                        curva_document::viewpoints::Viewpoint::Elevation(_) => None,
                    };
                    if made.is_some() {
                        self.doc.record_change(before);
                    }
                }
            });
        }
    }

    /// The search box, the grouping control, and the buttons that make a view or a folder.
    fn views_toolbar(&mut self, ui: &mut egui::Ui) {
        let hint = self.text.render(&Message::new("ui.views.search"));
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.search)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        // The search narrows the list; the chosen grouping sets its headings (spec §2.2).
        let names = [
            "ui.views.by_folder",
            "ui.views.by_kind",
            "ui.views.by_level",
        ]
        .map(|key| self.text.render(&Message::new(key)));
        let by = [Grouping::Folder, Grouping::Kind, Grouping::Level];
        let chosen = by
            .iter()
            .position(|group| *group == self.frames.views_ui.grouping)
            .unwrap_or(0);
        if let Some(index) = ui_kit::segmented(ui, &names, chosen) {
            self.frames.views_ui.grouping = by[index];
        }
        let new_view = self.text.render(&Message::new("ui.views.new_view"));
        if ui.button(new_view).clicked() {
            self.new_view();
        }
        self.new_plan_controls(ui);
        let new_section = self.text.render(&Message::new("ui.views.new_section"));
        if ui.button(new_section).clicked() {
            self.start_section_line();
        }
        let new_elevation = self.text.render(&Message::new("ui.views.new_elevation"));
        if ui.button(new_elevation).clicked() {
            self.start_section_line();
        }
        let new_folder = self.text.render(&Message::new("ui.views.new_folder"));
        if ui.button(new_folder).clicked() {
            self.new_folder();
        }
    }

    /// One row of the list, or its name field while it is being renamed. Returns the row's name
    /// when it was clicked, and whether it was double-clicked (which fills the viewport with it).
    fn view_row(
        &mut self,
        ui: &mut egui::Ui,
        row: &ViewRow,
        menu: &RowMenu,
        action: &mut Option<RowAction>,
    ) -> Option<(String, bool)> {
        let renaming = self
            .frames
            .views_ui
            .renaming
            .as_ref()
            .is_some_and(|(old, _)| *old == row.name);
        let response = if renaming {
            self.rename_view_row(ui, &row.name)
        } else {
            // A row is dragged onto a sheet, and a click shows its view.
            let line = self.view_line(row);
            let (scale, lock) = self.view_columns(row);
            let id = ui.scope_id().with(("view row", row.name.clone()));
            let placed = !row.placed_on.is_empty();
            let thumb = self
                .doc
                .saved_view(&row.name)
                .map(|view| crate::thumbnails::Thumb::View(view.id));
            ui.dnd_drag_source(id, ViewDrag::new(&row.name), |ui| {
                ui_kit::list_row(ui, false, false, |ui| {
                    ui_kit::placed_mark(ui, placed);
                    if let Some(key) = thumb {
                        self.frames.thumbnails.show(ui, key);
                    }
                    let height = ui.spacing().interact_size.y;
                    ui.add_sized(
                        [SCALE_COLUMN, height],
                        egui::Label::new(scale).selectable(false),
                    );
                    ui.add_sized(
                        [LOCK_COLUMN, height],
                        egui::Label::new(lock).selectable(false),
                    );
                    ui_kit::row_words(ui, line)
                })
            })
            .inner
        };
        row_menu(&response, &row.name, row.locked, menu, action);
        if renaming {
            None
        } else if response.double_clicked() {
            // A double-click shows the view and fills the viewport with it (spec §2.2).
            Some((row.name.clone(), true))
        } else if response.clicked() {
            // A second click on the same row half a second to two seconds after the first renames it
            // in place, as files do. The view is shown either way.
            let now = ui.input(|input| input.time);
            let slow = self
                .frames
                .views_ui
                .last_click
                .as_ref()
                .is_some_and(|(name, at)| *name == row.name && (0.5..2.0).contains(&(now - at)));
            self.frames.views_ui.last_click = Some((row.name.clone(), now));
            if slow {
                self.frames.views_ui.renaming = Some((row.name.clone(), row.name.clone()));
            }
            Some((row.name.clone(), false))
        } else {
            None
        }
    }

    /// Carries out what a row's menu asked for.
    fn run_row_action(&mut self, action: RowAction) {
        match action {
            RowAction::Rename(name) => {
                self.frames.views_ui.renaming = Some((name.clone(), name));
            }
            RowAction::Delete(name) => self.ask_or_delete(name),
            RowAction::Duplicate(name) => self.duplicate_undoable(&name, false),
            RowAction::DuplicateWithAnnotation(name) => {
                self.duplicate_undoable(&name, true);
            }
            RowAction::ToggleLock(name) => self.toggle_lock(&name),
            RowAction::Move(name, folder) => {
                self.move_undoable(&name, folder.as_deref());
            }
            RowAction::Place(name, sheet) => self.place_view_on_row(sheet, &name),
        }
    }

    /// A row's text: its name and where it is placed. Scale and lock have their own columns.
    fn view_line(&self, row: &ViewRow) -> String {
        let mut parts = vec![row.name.clone()];
        // The number of each sheet the view is on (spec §2.2), or its name when it has none.
        let sheets: Vec<&str> = row
            .placed_on
            .iter()
            .filter_map(|id| self.doc.layout(*id))
            .map(|sheet| sheet.number().unwrap_or(sheet.name.as_str()))
            .collect();
        parts.push(if sheets.is_empty() {
            self.text.render(&Message::new("ui.views.not_placed"))
        } else {
            sheets.join(", ")
        });
        parts.join("  ·  ")
    }

    /// A click on a row shows its view in the active viewport: the view is restored to the pane,
    /// and the document is told it is the active view, so new annotation joins it.
    pub(crate) fn show_view_row(&mut self, name: &str) {
        self.restore_view(name);
        self.sync_active_view();
    }
}

impl Curva {
    /// The clone folder controls (spec `layouts-and-views-panels.md` §2.4): a view copied once per
    /// level into a folder, and the copies of levels that are gone. Those are listed first and
    /// removed only when asked.
    fn clone_controls(&mut self, ui: &mut egui::Ui) {
        let heading = self.text.render(&Message::new("ui.views.clone"));
        let template_hint = self.text.render(&Message::new("ui.views.clone_template"));
        let folder_hint = self.text.render(&Message::new("ui.views.clone_folder"));
        let make = self.text.render(&Message::new("ui.views.make_clones"));
        // Every level, by id, each ticked as the form has it: the clone folder follows the levels
        // on its own from here.
        let now: Vec<(u64, String)> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.id, level.name.clone()))
            .collect();
        let before = std::mem::take(&mut self.frames.views_ui.make_levels);
        self.frames.views_ui.make_levels = synced_levels(&before, now);
        ui.separator();
        ui.strong(heading);
        clone_fields(
            ui,
            &mut self.frames.views_ui.template,
            template_hint,
            &mut self.frames.views_ui.make_levels,
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.folder)
                .hint_text(folder_hint)
                .desired_width(f32::INFINITY),
        );
        let template = self.frames.views_ui.template.trim().to_owned();
        let folder = self.frames.views_ui.folder.trim().to_owned();
        let chosen = ticked(&self.frames.views_ui.make_levels);
        let ready = !template.is_empty() && !folder.is_empty();
        if ui.add_enabled(ready, egui::Button::new(make)).clicked() {
            // The set-up view is named in the template field; the folder is made from it.
            if let Some(from) = self.doc.saved_view(&template).map(|saved| saved.id) {
                let before = self.doc.state().clone();
                if self.doc.add_clone_folder(&folder, from, &chosen).is_ok() {
                    self.doc.record_change(before);
                }
            }
        }
        self.each_on_sheet_controls(ui, &folder);
    }

    /// Places each level of a clone folder on a sheet of its own. The
    /// title block is chosen from the model's templates; the folder keeps the choice.
    fn each_on_sheet_controls(&mut self, ui: &mut egui::Ui, folder: &str) {
        let each = self.text.render(&Message::new("ui.views.each_on_sheet"));
        let plain = self.text.render(&Message::new("ui.views.plain_sheet"));
        let id = ui.scope_id().with(("clone sheet template", folder));
        let stored: Option<Option<u64>> = ui.data(|d| d.get_temp(id));
        let mut choice = stored.unwrap_or_else(|| self.doc.sheet_template_for(folder));
        let shown = match choice {
            Some(sheet) => self
                .doc
                .layout(sheet)
                .map_or_else(|| plain.clone(), |found| found.name.clone()),
            None => plain.clone(),
        };
        let templates: Vec<(u64, String)> = self
            .doc
            .templates()
            .iter()
            .map(|sheet| (sheet.id, sheet.name.clone()))
            .collect();
        egui::ComboBox::from_id_salt(id)
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, None, plain.as_str());
                for (sheet, name) in &templates {
                    ui.selectable_value(&mut choice, Some(*sheet), name.as_str());
                }
            });
        ui.data_mut(|d| d.insert_temp(id, Some(choice)));
        let ready = self.doc.clone_folder(folder).is_some();
        if ui.add_enabled(ready, egui::Button::new(each)).clicked() {
            let before = self.doc.state().clone();
            if self.doc.place_each_on_sheet(folder, choice) {
                self.doc.record_change(before);
            }
        }
    }
}

/// What a row's menu asked for.
enum RowAction {
    Rename(String),
    Delete(String),
    Duplicate(String),
    DuplicateWithAnnotation(String),
    ToggleLock(String),
    /// Moves a view into a folder, or out of any (`None`).
    Move(String, Option<String>),
    /// Places a view on a sheet, at the first clear space on it.
    Place(String, u64),
}

/// What a row's menu offers: its words, the sheets a view can be placed on, and the folders it can
/// be moved to. Read once a frame.
struct RowMenu {
    words: MenuWords,
    sheets: Vec<(u64, String)>,
    folders: Vec<String>,
}

impl RowMenu {
    fn new(app: &Curva) -> Self {
        let sheets = app
            .doc
            .layouts()
            .iter()
            .map(|sheet| {
                let number = sheet.number().unwrap_or_default();
                (
                    sheet.id,
                    format!("{number} {}", sheet.name).trim().to_owned(),
                )
            })
            .collect();
        Self {
            words: MenuWords::new(app),
            sheets,
            folders: app.doc.view_folders(),
        }
    }
}

/// A row's menu, opened by a right click: rename, duplicate, lock, delete, place on a sheet, and
/// move to a folder. Each item records what it asked for in `action`.
fn row_menu(
    response: &egui::Response,
    name: &str,
    locked: bool,
    menu: &RowMenu,
    action: &mut Option<RowAction>,
) {
    let words = &menu.words;
    let lock = if locked {
        words.unlock.clone()
    } else {
        words.lock.clone()
    };
    response.context_menu(|ui| {
        if ui.button(words.rename.clone()).clicked() {
            *action = Some(RowAction::Rename(name.to_owned()));
            ui.close();
        }
        if ui.button(words.duplicate.clone()).clicked() {
            *action = Some(RowAction::Duplicate(name.to_owned()));
            ui.close();
        }
        if ui.button(words.duplicate_annotation.clone()).clicked() {
            *action = Some(RowAction::DuplicateWithAnnotation(name.to_owned()));
            ui.close();
        }
        if ui.button(lock).clicked() {
            *action = Some(RowAction::ToggleLock(name.to_owned()));
            ui.close();
        }
        if ui.button(words.delete.clone()).clicked() {
            *action = Some(RowAction::Delete(name.to_owned()));
            ui.close();
        }
        ui.menu_button(words.place_on.clone(), |ui| {
            if menu.sheets.is_empty() {
                ui.label(words.no_sheet.clone());
            }
            for (id, label) in &menu.sheets {
                if ui.button(label.as_str()).clicked() {
                    *action = Some(RowAction::Place(name.to_owned(), *id));
                    ui.close();
                }
            }
        });
        ui.menu_button(words.move_to.clone(), |ui| {
            if ui.button(words.no_folder.clone()).clicked() {
                *action = Some(RowAction::Move(name.to_owned(), None));
                ui.close();
            }
            for folder in &menu.folders {
                if ui.button(folder.as_str()).clicked() {
                    *action = Some(RowAction::Move(name.to_owned(), Some(folder.clone())));
                    ui.close();
                }
            }
        });
    });
}

/// The words of a row's menu, read once a frame.
struct MenuWords {
    rename: String,
    duplicate: String,
    duplicate_annotation: String,
    lock: String,
    unlock: String,
    delete: String,
    move_to: String,
    no_folder: String,
    place_on: String,
    no_sheet: String,
}

impl MenuWords {
    fn new(app: &Curva) -> Self {
        Self {
            place_on: app.text.render(&Message::new("ui.views.place_on")),
            no_sheet: app.text.render(&Message::new("ui.views.no_sheet")),
            move_to: app.text.render(&Message::new("ui.views.move_to")),
            no_folder: app.text.render(&Message::new("ui.views.no_folder")),
            rename: app.text.render(&Message::new("ui.views.rename")),
            duplicate: app.text.render(&Message::new("ui.views.duplicate")),
            duplicate_annotation: app
                .text
                .render(&Message::new("ui.views.duplicate_annotation")),
            lock: app.text.render(&Message::new("ui.views.lock")),
            unlock: app.text.render(&Message::new("ui.views.unlock")),
            delete: app.text.render(&Message::new("ui.views.delete")),
        }
    }
}

impl Curva {
    /// A row's name, drawn as a text field while it is being renamed: Enter or a click away
    /// renames it, Escape keeps the name.
    fn rename_view_row(&mut self, ui: &mut egui::Ui, old: &str) -> egui::Response {
        let mut text = self
            .frames
            .views_ui
            .renaming
            .as_ref()
            .map(|(_, text)| text.clone())
            .unwrap_or_default();
        let response = ui.add(egui::TextEdit::singleline(&mut text).desired_width(f32::INFINITY));
        response.request_focus();
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.frames.views_ui.renaming = None;
        } else if response.lost_focus() {
            self.frames.views_ui.renaming = None;
            let new = text.trim().to_owned();
            if !new.is_empty() && new != old {
                self.rename_undoable(old, &new);
            }
        } else if let Some((_, held)) = self.frames.views_ui.renaming.as_mut() {
            *held = text;
        }
        response
    }

    /// Renames a view, as one undo step when it is renamed.
    fn rename_undoable(&mut self, old: &str, new: &str) {
        let before = self.doc.state().clone();
        if self.doc.rename_view(old, new) {
            self.doc.record_change(before);
        }
    }

    /// A copy of a view, with its annotation too when asked, as one undo step.
    fn duplicate_undoable(&mut self, name: &str, annotation: bool) {
        let before = self.doc.state().clone();
        let copy = if annotation {
            self.doc.duplicate_view_with_annotation(name)
        } else {
            self.doc.duplicate_view(name)
        };
        if copy.is_some() {
            self.doc.record_change(before);
        }
    }

    /// Saves the active viewport's view under a new name, "View", "View 2" and so on, as one undo
    /// step (spec §2.2, New view from the panel).
    fn new_view(&mut self) {
        let base = self.text.render(&Message::new("ui.views.new_view_name"));
        let name = (1..=1000)
            .map(|number| {
                if number == 1 {
                    base.clone()
                } else {
                    format!("{base} {number}")
                }
            })
            .find(|name| self.doc.saved_view(name).is_none());
        let Some(name) = name else {
            return;
        };
        let before = self.doc.state().clone();
        self.save_view_as(name);
        self.doc.record_change(before);
    }

    /// Moves a view into a folder (or out of any), as one undo step when it moves.
    fn move_undoable(&mut self, name: &str, folder: Option<&str>) {
        let before = self.doc.state().clone();
        if self.doc.move_view(name, folder) {
            self.doc.record_change(before);
        }
    }

    /// A new folder, named "New folder" or, when that is taken, "New folder 2" and so on.
    fn new_folder(&mut self) {
        let base = self.text.render(&Message::new("ui.views.new_folder"));
        for number in 1..=1000 {
            let name = if number == 1 {
                base.clone()
            } else {
                format!("{base} {number}")
            };
            let before = self.doc.state().clone();
            if self.doc.create_view_folder(&name) {
                self.doc.record_change(before);
                return;
            }
        }
    }

    /// Turns a view's lock on or off, as one undo step.
    fn toggle_lock(&mut self, name: &str) {
        let Some(mut view) = self.doc.saved_view(name).cloned() else {
            return;
        };
        let before = self.doc.state().clone();
        view.locked = !view.locked;
        self.doc.save_view(view);
        self.doc.record_change(before);
    }

    /// Deletes a view at once when no sheet shows it; otherwise asks first, naming the sheets.
    fn ask_or_delete(&mut self, name: String) {
        let placed = self
            .doc
            .saved_view(&name)
            .map(|view| self.doc.sheets_using_view(view.id))
            .unwrap_or_default();
        if placed.is_empty() {
            self.delete_undoable(&name);
        } else {
            self.frames.views_ui.asked_delete = Some(name);
        }
    }

    /// Deletes a view, as one undo step when it is deleted.
    fn delete_undoable(&mut self, name: &str) {
        let before = self.doc.state().clone();
        if self.doc.delete_view(name) {
            self.doc.record_change(before);
        }
    }

    /// The question a delete of a placed view asks, naming the sheets it is on. Delete is the
    /// first choice; Keep is the last, so Escape or a click outside keeps the view.
    fn ask_delete(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.frames.views_ui.asked_delete.clone() else {
            return;
        };
        let sheets: Vec<String> = self
            .doc
            .saved_view(&name)
            .map(|view| self.doc.sheets_using_view(view.id))
            .unwrap_or_default()
            .iter()
            .filter_map(|id| self.doc.layout(*id))
            .map(|sheet| sheet.name.clone())
            .collect();
        let text = self.text.render(&Message::with(
            "ui.views.delete_placed",
            vec![name.clone(), sheets.join(", ")],
        ));
        let title = self.text.render(&Message::new("ui.views.delete_title"));
        let delete = self.text.render(&Message::new("ui.views.delete_yes"));
        let keep = self.text.render(&Message::new("ui.views.keep"));
        let choices = [ui_kit::other_choice(delete), ui_kit::main_choice(keep)];
        let ctx = ui.ctx().clone();
        match ui_kit::dialog(&ctx, "view delete", &title, &choices, |ui| {
            ui.label(text);
        }) {
            Some(0) => {
                self.frames.views_ui.asked_delete = None;
                self.delete_undoable(&name);
            }
            Some(_) => self.frames.views_ui.asked_delete = None,
            None => {}
        }
    }
}

/// The Views panel's own state: what the clone folder controls hold, and the copies found for
/// levels that are gone.
#[derive(Default)]
/// A clone folder being changed while its form is open.
#[derive(Default)]
pub(crate) struct CloneChange {
    folder: String,
    template: String,
    /// Each level, its name, and whether it stays in the folder.
    levels: Vec<(u64, String, bool)>,
    /// The views on sheets that the change would remove, while the user is asked.
    asking: Option<Vec<String>>,
    /// Why the last change failed, shown in the form.
    message: Option<String>,
}

pub(crate) struct ViewsUi {
    /// The clone folder being changed, while its form is open.
    change: Option<CloneChange>,
    /// The levels the make form offers, each with its tick.
    make_levels: Vec<(u64, String, bool)>,
    /// The view to copy, one for each level.
    template: String,
    /// The folder the copies go in.
    folder: String,
    /// What the search box holds: the views whose name, kind or folder contain it.
    search: String,
    /// How the list is grouped: by folder, kind or level.
    grouping: Grouping,
    /// The row being renamed, with the name as it is typed so far.
    renaming: Option<(String, String)>,
    /// The placed view whose delete is waiting for an answer.
    asked_delete: Option<String>,
    /// The level a new plan is made for, when one is picked; the first level otherwise.
    plan_level: Option<u64>,
    /// The row last clicked, and when, to tell a slow second click (which renames) from a double-click.
    last_click: Option<(String, f64)>,
}

impl Curva {
    /// The level picker and New plan: a plan of the picked level (the first one, by default), at
    /// the level's height, linked to its cut, as the Viewpoints rows make them (spec §2.2).
    fn new_plan_controls(&mut self, ui: &mut egui::Ui) {
        let levels: Vec<(u64, String)> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.id, level.name.clone()))
            .collect();
        let Some(first) = levels.first().map(|(id, _)| *id) else {
            return;
        };
        let chosen = self
            .frames
            .views_ui
            .plan_level
            .filter(|id| levels.iter().any(|(level, _)| level == id))
            .unwrap_or(first);
        let shown = levels
            .iter()
            .find(|(id, _)| *id == chosen)
            .map(|(_, name)| name.clone())
            .unwrap_or_default();
        egui::ComboBox::from_id_salt("new plan level")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (id, name) in &levels {
                    if ui.selectable_label(*id == chosen, name).clicked() {
                        self.frames.views_ui.plan_level = Some(*id);
                    }
                }
            });
        let label = self.text.render(&Message::new("ui.views.new_plan"));
        if ui.button(label).clicked() {
            let before = self.doc.state().clone();
            if self.doc.make_view_from_level(chosen).is_some() {
                self.doc.record_change(before);
            }
        }
    }

    /// Starts the SectionLine command in the pane the pointer is on: drawing the line makes its
    /// view and links it, as Viewpoints do for an existing line.
    fn start_section_line(&mut self) {
        self.processor
            .submit_at(&mut self.doc, "SectionLine", self.last_aim);
    }
}

/// The width of a row's scale column, and of its lock column, in points.
const SCALE_COLUMN: f32 = 84.0;
const LOCK_COLUMN: f32 = 56.0;

impl Curva {
    /// A row's scale and lock, each for its own column; empty where there is none.
    fn view_columns(&self, row: &ViewRow) -> (String, String) {
        let scale = row
            .scale
            .map(curva_document::layouts::scale_text)
            .unwrap_or_default();
        let lock = if row.locked {
            self.text.render(&Message::new("ui.views.locked"))
        } else {
            String::new()
        };
        (scale, lock)
    }
}

/// The clone form's fields, shared by making a folder and changing one: the set-up view's name and
/// each level with its tick.
fn clone_fields(
    ui: &mut egui::Ui,
    template: &mut String,
    hint: String,
    levels: &mut [(u64, String, bool)],
) {
    ui.add(
        egui::TextEdit::singleline(template)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
    for (_, name, included) in levels.iter_mut() {
        ui.checkbox(included, name.as_str());
    }
}

/// The levels of a clone form, each with its tick: a level the form did not have starts ticked.
fn synced_levels(
    before: &[(u64, String, bool)],
    now: Vec<(u64, String)>,
) -> Vec<(u64, String, bool)> {
    now.into_iter()
        .map(|(id, name)| {
            let on = before
                .iter()
                .find(|(old, _, _)| *old == id)
                .is_none_or(|(_, _, on)| *on);
            (id, name, on)
        })
        .collect()
}

/// The ids of the levels that are ticked.
fn ticked(levels: &[(u64, String, bool)]) -> Vec<u64> {
    levels
        .iter()
        .filter(|(_, _, on)| *on)
        .map(|(id, _, _)| *id)
        .collect()
}

impl Curva {
    /// Opens the change form of the clone folder `folder`: its set-up view and its levels, each
    /// ticked as the folder has them now.
    fn start_clone_change(&mut self, folder: &str) {
        let Some(clones) = self.doc.clone_folder(folder) else {
            return;
        };
        let template = self
            .doc
            .view_by_id(clones.from)
            .map(|view| view.name.clone())
            .unwrap_or_default();
        let levels = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| {
                (
                    level.id,
                    level.name.clone(),
                    !clones.left_out.contains(&level.id),
                )
            })
            .collect();
        self.frames.views_ui.change = Some(CloneChange {
            folder: folder.to_owned(),
            template,
            levels,
            asking: None,
            message: None,
        });
    }

    /// The change form of the clone folder being changed, when one is open. It asks first when the
    /// change would remove views that sit on sheets, and says why a change failed.
    fn clone_change_form(&mut self, ui: &mut egui::Ui) {
        let Some(mut change) = self.frames.views_ui.change.take() else {
            return;
        };
        let hint = self.text.render(&Message::new("ui.views.clone_template"));
        let apply_label = self
            .text
            .render(&Message::new("ui.views.change_clone_apply"));
        let cancel = self
            .text
            .render(&Message::new("ui.views.change_clone_cancel"));
        let ask = self.text.render(&Message::new("ui.views.change_clone_ask"));
        let remove = self
            .text
            .render(&Message::new("ui.views.change_clone_remove"));
        let keep = self
            .text
            .render(&Message::new("ui.views.change_clone_keep"));
        let (mut apply, mut close, mut answer) = (false, false, None);
        ui.separator();
        ui.strong(change.folder.clone());
        clone_fields(ui, &mut change.template, hint, &mut change.levels);
        if let Some(message) = change.message.clone() {
            ui.label(message);
        }
        if let Some(names) = change.asking.clone() {
            ui.label(format!("{} {}", ask, names.join(", ")));
            ui.horizontal(|ui| {
                if ui.button(remove).clicked() {
                    answer = Some(true);
                }
                if ui.button(keep).clicked() {
                    answer = Some(false);
                }
                if ui.button(cancel).clicked() {
                    close = true;
                }
            });
        } else {
            ui.horizontal(|ui| {
                if ui.button(apply_label).clicked() {
                    apply = true;
                }
                if ui.button(cancel).clicked() {
                    close = true;
                }
            });
        }
        let chosen = ticked(&change.levels);
        match answer {
            Some(remove_on_sheets) => {
                close |= self.finish_clone_change(&mut change, &chosen, remove_on_sheets);
            }
            None if apply => {
                let on_sheets = self.doc.clone_views_on_sheets(&change.folder, &chosen);
                if on_sheets.is_empty() {
                    close |= self.finish_clone_change(&mut change, &chosen, false);
                } else {
                    change.asking = Some(on_sheets);
                }
            }
            None => {}
        }
        if !close {
            self.frames.views_ui.change = Some(change);
        }
    }

    /// Makes the change; true when the form may close. On a failure the form keeps open and says why.
    fn finish_clone_change(
        &mut self,
        change: &mut CloneChange,
        chosen: &[u64],
        remove_on_sheets: bool,
    ) -> bool {
        match self.apply_clone_change(change, chosen, remove_on_sheets) {
            None => true,
            Some(key) => {
                change.message = Some(self.text.render(&Message::new(key)));
                false
            }
        }
    }

    /// Makes the change to the clone folder as one undo step. Returns the key of the message for a
    /// failure, or None when it was made.
    fn apply_clone_change(
        &mut self,
        change: &CloneChange,
        chosen: &[u64],
        remove_on_sheets: bool,
    ) -> Option<&'static str> {
        let Some(from) = self.doc.saved_view(&change.template).map(|view| view.id) else {
            return Some("ui.views.change_clone_no_view");
        };
        let before = self.doc.state().clone();
        match self
            .doc
            .change_clone_folder(&change.folder, from, chosen, remove_on_sheets)
        {
            Ok(()) => {
                self.doc.record_change(before);
                None
            }
            Err(_) if self.doc.clone_folder(&change.folder).is_none() => {
                Some("error.clone_no_folder")
            }
            Err(_) => Some("ui.views.change_clone_no_view"),
        }
    }
}
