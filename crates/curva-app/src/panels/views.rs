//! The Views panel (spec `layouts-and-views-panels.md` §2.2): every saved view in its folder, with
//! its scale, whether it is locked and the layouts it is on. A click shows the view in the active
//! viewport, as the view command's Restore does. The rows come from `Document::view_rows`, so this
//! file only draws them.

use crate::*;
use curva_document::view_rows::ViewRow;
use curva_document::{Grouping, PlaceError};

impl Curva {
    /// The Views panel's contents: each folder's heading, then its views.
    pub(crate) fn views_panel(&mut self, ui: &mut egui::Ui) {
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
            ui.strong(if heading.is_empty() {
                no_folder.clone()
            } else {
                heading
            });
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
            let id = ui.scope_id().with(("view row", row.name.clone()));
            let placed = !row.placed_on.is_empty();
            ui.dnd_drag_source(id, ViewDrag(row.name.clone()), |ui| {
                ui_kit::list_row(ui, false, false, |ui| {
                    ui_kit::placed_mark(ui, placed);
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

    /// A row's text: its name, its scale, whether it is locked, and where it is placed.
    fn view_line(&self, row: &ViewRow) -> String {
        let mut parts = vec![row.name.clone()];
        if let Some(scale) = row.scale {
            parts.push(curva_document::layouts::scale_text(scale));
        }
        if row.locked {
            parts.push(self.text.render(&Message::new("ui.views.locked")));
        }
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

/// A view dragged from its row in the panel, by its name, to a sheet.
#[derive(Clone)]
pub(crate) struct ViewDrag(pub(super) String);

/// The sheet point under a screen position, given where the sheet's origin and its unit steps along
/// x and y fall on screen, in pixels. `None` when the steps are parallel (the sheet seen edge on).
pub(crate) fn sheet_point(
    origin: [f64; 2],
    step_x: [f64; 2],
    step_y: [f64; 2],
    at: [f64; 2],
) -> Option<[f64; 2]> {
    let (dx, dy) = (at[0] - origin[0], at[1] - origin[1]);
    let det = step_x[0] * step_y[1] - step_y[0] * step_x[1];
    if det.abs() < 1e-12 {
        return None;
    }
    let x = (dx * step_y[1] - step_y[0] * dy) / det;
    let y = (step_x[0] * dy - dx * step_x[1]) / det;
    Some([x, y])
}

impl Curva {
    /// A view dropped on the open sheet is placed as a detail at the pointer, showing the view
    /// (spec §4: a view dragged from the panel onto a layout). Nothing happens unless a sheet is
    /// open and the drop is on `pane`'s area.
    pub(crate) fn drop_view_on_sheet(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
        response: &egui::Response,
    ) {
        // The outline shows while a view is dragged over the sheet, where it would go.
        ui_kit::drop_outline::<ViewDrag>(ui, response, rect);
        let Some(drag) = response.dnd_release_payload::<ViewDrag>() else {
            return;
        };
        let (Some(layout), Some(at)) = (self.open_layout(), response.hover_pos()) else {
            return;
        };
        let Some(view) = self.doc.saved_view(&drag.0).map(|saved| saved.id) else {
            return;
        };
        let camera = self.panes[pane].camera;
        let (Some(origin), Some(x), Some(y)) = (
            camera.project([0.0, 0.0, 0.0], size),
            camera.project([1.0, 0.0, 0.0], size),
            camera.project([0.0, 1.0, 0.0], size),
        ) else {
            return;
        };
        let step = |to: [f64; 2]| [to[0] - origin[0], to[1] - origin[1]];
        let local = [f64::from(at.x - rect.min.x), f64::from(at.y - rect.min.y)];
        let Some(corner) = sheet_point(origin, step(x), step(y), local) else {
            return;
        };
        self.place_view_at(layout, view, Some(corner));
    }

    /// Places `view` on `layout` as a detail, at `near` when that spot is clear, else in the first
    /// clear space. One undo step, taken only when it is placed.
    fn place_view_at(&mut self, layout: u64, view: u64, near: Option<[f64; 2]>) -> bool {
        let before = self.doc.state().clone();
        let name = self
            .doc
            .view_by_id(view)
            .map(|v| v.name.clone())
            .unwrap_or_default();
        let sheet = self
            .doc
            .layout(layout)
            .map(|l| l.name.clone())
            .unwrap_or_default();
        match self.doc.place_view_in_free_space(view, layout, near) {
            Ok(placed) => {
                self.doc.record_change(before);
                if placed.cropped {
                    let line = self
                        .text
                        .render(&Message::with("ui.views.placed_cropped", vec![name, sheet]));
                    self.notices.push(crate::notices::Notice::new(
                        line,
                        crate::notices::NoticeAction::None,
                    ));
                }
                true
            }
            Err(PlaceError::NoSpace) => {
                let line = self
                    .text
                    .render(&Message::with("ui.views.no_space", vec![name, sheet]));
                self.notices.push(crate::notices::Notice::new(
                    line,
                    crate::notices::NoticeAction::None,
                ));
                false
            }
            Err(_) => false,
        }
    }

    /// A view dropped on a layout's row is placed in the sheet's first clear space.
    pub(crate) fn place_view_on_row(&mut self, layout: u64, name: &str) {
        let Some(view) = self.doc.saved_view(name).map(|saved| saved.id) else {
            return;
        };
        self.place_view_at(layout, view, None);
    }

    /// The clone folder controls (spec `layouts-and-views-panels.md` §2.4): a view copied once per
    /// level into a folder, and the copies of levels that are gone. Those are listed first and
    /// removed only when asked.
    fn clone_controls(&mut self, ui: &mut egui::Ui) {
        let heading = self.text.render(&Message::new("ui.views.clone"));
        let template_hint = self.text.render(&Message::new("ui.views.clone_template"));
        let folder_hint = self.text.render(&Message::new("ui.views.clone_folder"));
        let make = self.text.render(&Message::new("ui.views.make_clones"));
        let find = self.text.render(&Message::new("ui.views.find_stale"));
        let remove = self.text.render(&Message::new("ui.views.remove_stale"));
        let hint = self.text.render(&Message::new("ui.views.stale_hint"));
        let levels: Vec<(String, f64)> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.name.clone(), level.elevation))
            .collect();
        ui.separator();
        ui.strong(heading);
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.template)
                .hint_text(template_hint)
                .desired_width(f32::INFINITY),
        );
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.folder)
                .hint_text(folder_hint)
                .desired_width(f32::INFINITY),
        );
        let template = self.frames.views_ui.template.trim().to_owned();
        let folder = self.frames.views_ui.folder.trim().to_owned();
        let ready = !template.is_empty() && !folder.is_empty();
        let (mut make_now, mut find_now) = (false, false);
        ui.horizontal(|ui| {
            make_now = ui.add_enabled(ready, egui::Button::new(make)).clicked();
            find_now = ui.add_enabled(ready, egui::Button::new(find)).clicked();
        });
        if make_now {
            let before = self.doc.state().clone();
            if !self
                .doc
                .add_clone_views(&template, &folder, &levels)
                .is_empty()
            {
                self.doc.record_change(before);
            }
        }
        if find_now {
            self.frames.views_ui.stale = self.doc.stale_clone_views(&template, &folder, &levels);
        }
        let stale = self.frames.views_ui.stale.clone();
        if stale.is_empty() {
            return;
        }
        ui.label(hint);
        for name in &stale {
            ui.label(name.as_str());
        }
        if ui.button(remove).clicked() {
            let before = self.doc.state().clone();
            let removed = stale
                .iter()
                .filter(|name| self.doc.delete_view(name.as_str()))
                .count();
            if removed > 0 {
                self.doc.record_change(before);
            }
            self.frames.views_ui.stale.clear();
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
pub(crate) struct ViewsUi {
    /// The view to copy, one for each level.
    template: String,
    /// The folder the copies go in.
    folder: String,
    /// The copies of levels that are gone, once looked for; removed only when asked.
    stale: Vec<String>,
    /// What the search box holds: the views whose name, kind or folder contain it.
    search: String,
    /// How the list is grouped: by folder, kind or level.
    grouping: Grouping,
    /// The row being renamed, with the name as it is typed so far.
    renaming: Option<(String, String)>,
    /// The placed view whose delete is waiting for an answer.
    asked_delete: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::sheet_point;

    #[test]
    fn a_screen_point_is_its_place_on_the_sheet() {
        // The sheet's origin at (10, 20) on screen, one unit two pixels along x and down 2 pixels per
        // unit along y: a point three units along and four down is at (16, 12).
        let got = sheet_point([10.0, 20.0], [2.0, 0.0], [0.0, -2.0], [16.0, 12.0]).unwrap();
        assert!((got[0] - 3.0).abs() < 1e-9 && (got[1] - 4.0).abs() < 1e-9);
        // Parallel steps have no inverse: the sheet seen edge on.
        assert!(sheet_point([0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [1.0, 1.0]).is_none());
    }
}
