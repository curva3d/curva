//! The Views panel: the saved views in their folders. Each view has its name to change in place, a
//! handle to drag it into another folder, and buttons to place, update, copy and delete it. Each
//! change is one undo step.

use crate::*;
use curva_document::Grouping;
use eframe::egui;

/// The Views panel's own state: what the search box holds.
#[derive(Default)]
pub(crate) struct ViewsUi {
    pub(crate) search: String,
    /// The view whose delete is waiting for an answer, as it is on a sheet.
    pub(crate) asked_delete: Option<String>,
    /// How the list is grouped: by folder, kind or level.
    pub(crate) grouping: Grouping,
    /// The New plan question, while it is open: each level's name, its height and whether it is ticked.
    pub(crate) asked_plan: Option<Vec<(String, f64, bool)>>,
    /// The view a clone folder copies, by its name.
    pub(crate) template: String,
    /// The folder the copies go in.
    pub(crate) folder: String,
}

/// The frame a placed view gets, in sheet units, at the sheet's top left. The person can move or
/// size it afterwards.
/// A view dragged by its handle, to a folder's header or to the "No folder" header.
pub(crate) struct DraggedView(pub(crate) u64);

/// The scales a 2D view can be shown at, as the ratios the detail scale list offers.
const VIEW_SCALES: [f64; 6] = [2.0, 5.0, 10.0, 20.0, 50.0, 100.0];

impl Curva {
    /// The Views panel: a button for a new folder, the views in no folder, then each folder with its
    /// own views. A view can be placed only while a sheet is open.
    pub(crate) fn views_list_panel(&mut self, ui: &mut egui::Ui) {
        self.frames.view_pictures.update(ui.ctx(), &self.doc);
        let hint = self.text.render(&Message::new("ui.views.search"));
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.views_ui.search)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        let search = self.frames.views_ui.search.trim().to_owned();
        self.grouping_control(ui);
        let new_view = self.text.render(&Message::new("ui.views.new_view"));
        if ui.button(new_view).clicked() {
            self.new_view();
        }
        let new_plan = self.text.render(&Message::new("ui.views.new_plan"));
        if ui.button(new_plan).clicked() {
            self.ask_new_plan();
        }
        if self
            .processor
            .completions("SectionLine")
            .contains(&"SectionLine")
        {
            let label = self.text.render(&Message::new("ui.views.new_section"));
            if ui.button(label).clicked() {
                self.processor.submit(&mut self.doc, "SectionLine");
            }
        }
        let elevation = self.text.render(&Message::new("ui.views.new_elevation"));
        ui.menu_button(elevation, |ui| {
            let all = self.text.render(&Message::new("ui.views.elevations_all"));
            if ui.button(all).clicked() {
                self.new_elevations(&[0, 1, 2, 3]);
                ui.close_menu();
            }
            for side in 0..4 {
                let key = [
                    "ui.views.side.north",
                    "ui.views.side.east",
                    "ui.views.side.south",
                    "ui.views.side.west",
                ][side];
                let text = self.text.render(&Message::new(key));
                if ui.button(text).clicked() {
                    self.new_elevations(&[side]);
                    ui.close_menu();
                }
            }
        });
        let new_folder = self.text.render(&Message::new("ui.views.new_folder"));
        if ui.button(new_folder).clicked() {
            self.create_folder();
        }
        if self.doc.views().is_empty() {
            let text = self.text.render(&Message::new("ui.views.none"));
            ui.label(text);
            self.clone_controls(ui);
            return;
        }
        let sheet = self.doc.space();
        if self.frames.views_ui.grouping != Grouping::Folder {
            self.grouped_rows(ui, sheet, &search);
        } else {
            self.folder_rows(ui, sheet, &search);
        }
        self.ask_delete(ui);
        self.plan_question(ui);
        self.clone_controls(ui);
        if !search.is_empty()
            && self
                .doc
                .views()
                .iter()
                .all(|view| !view_matches(view, &search))
        {
            ui.label(self.text.render(&Message::new("ui.views.no_match")));
        }
        if sheet.is_none() {
            let text = self.text.render(&Message::new("ui.views.no_sheet"));
            ui.label(text);
        }
    }

    /// The views in their folders, the views in no folder first, then each folder with its own.
    fn folder_rows(&mut self, ui: &mut egui::Ui, sheet: Option<u64>, search: &str) {
        self.no_folder_group(ui, sheet, search);
        for folder in self.doc.view_folders() {
            // While searching, a folder with no match is left out, as the Layers panel leaves out its layers.
            if !search.is_empty() && self.matching_views(Some(&folder), &search).is_empty() {
                continue;
            }
            self.folder_header(ui, &folder);
            self.group_rows(ui, Some(&folder), sheet, search);
        }
    }

    /// The Level, Kind or Folder grouping's headings, each with its views that the search matches.
    fn grouped_rows(&mut self, ui: &mut egui::Ui, sheet: Option<u64>, search: &str) {
        let grouping = self.frames.views_ui.grouping;
        let groups: Vec<(String, Vec<(u64, String)>)> = self
            .doc
            .grouped_views(grouping)
            .into_iter()
            .map(|(heading, views)| {
                let rows = views
                    .into_iter()
                    .filter(|view| view_matches(view, search))
                    .map(|view| (view.id, view.name.clone()))
                    .collect();
                (heading, rows)
            })
            .filter(|(_, rows): &(String, Vec<(u64, String)>)| !rows.is_empty())
            .collect();
        for (heading, rows) in groups {
            ui.strong(heading);
            for (id, name) in rows {
                self.view_row(ui, id, name, sheet);
            }
        }
    }

    /// The Folder, Kind and Level choice above the list.
    fn grouping_control(&mut self, ui: &mut egui::Ui) {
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
    }

    /// The views in no folder, under a header that takes a view dragged out of a folder.
    fn no_folder_group(&mut self, ui: &mut egui::Ui, sheet: Option<u64>, search: &str) {
        let label = self.text.render(&Message::new("ui.views.no_folder"));
        let header = ui_kit::list_row(ui, false, true, |ui| {
            ui_kit::row_words(ui, ui_kit::quiet(label));
        });
        self.accept_drop(ui, &header, None);
        self.group_rows(ui, None, sheet, search);
    }

    /// The views in a folder (or in none) that the search matches: a view's name, kind or folder.
    fn matching_views(&self, folder: Option<&str>, search: &str) -> Vec<(u64, String)> {
        self.doc
            .views_in_folder(folder)
            .into_iter()
            .filter(|view| view_matches(view, search))
            .map(|view| (view.id, view.name.clone()))
            .collect()
    }

    /// The views in one folder (or in none), one row each.
    fn group_rows(
        &mut self,
        ui: &mut egui::Ui,
        folder: Option<&str>,
        sheet: Option<u64>,
        search: &str,
    ) {
        let rows = self.matching_views(folder, search);
        for (id, name) in rows {
            self.view_row(ui, id, name, sheet);
        }
    }

    /// A folder's header: its name, changed when the field loses focus, a delete button, and a
    /// target for views dragged onto it.
    fn folder_header(&mut self, ui: &mut egui::Ui, folder: &str) {
        let mut renamed_to: Option<String> = None;
        let mut delete = false;
        // The text being typed is kept by the folder's name, until it is renamed.
        let key = ui.id().with(("folder_name", folder));
        let label = self.text.render(&Message::new("ui.views.delete_folder"));
        let header = ui_kit::list_row(ui, false, true, |ui| {
            let mut text: String = ui
                .data(|data| data.get_temp(key))
                .unwrap_or_else(|| folder.to_owned());
            let field = ui.add(egui::TextEdit::singleline(&mut text).desired_width(180.0));
            if field.lost_focus() && text.trim() != folder {
                renamed_to = Some(text.trim().to_owned());
            }
            ui.data_mut(|data| data.insert_temp(key, text));
            delete = ui.button(label).clicked();
        });
        self.accept_drop(ui, &header, Some(folder));
        if let Some(new) = renamed_to {
            // A refused name is shown back as it was; an accepted one is the folder's name from now on.
            if !self.rename_folder_to(folder, &new) {
                ui.data_mut(|data| data.insert_temp(key, folder.to_owned()));
            }
        }
        if delete {
            self.delete_folder_named(folder);
        }
    }

    /// Moves a view dragged onto `header` into `folder` (None: out of every folder).
    fn accept_drop(&mut self, ui: &mut egui::Ui, header: &egui::Response, folder: Option<&str>) {
        ui_kit::drop_outline::<DraggedView>(ui, header, header.rect);
        if let Some(dragged) = header.dnd_release_payload::<DraggedView>() {
            self.move_view_to(dragged.0, folder);
        }
    }

    /// One view: a handle to drag it, its name (changed when the field loses focus), and its buttons.
    fn view_row(&mut self, ui: &mut egui::Ui, id: u64, name: String, sheet: Option<u64>) {
        let picked = self.selected_view(ui) == Some(id);
        let row = ui.horizontal(|ui| {
            let grip = ui.scope_id().with(("view grip", id));
            ui.dnd_drag_source(grip, DraggedView(id), |ui| {
                ui_kit::drag_grip(ui, ui_kit::SHEET_GRIP, ui_kit::ROW)
            })
            .inner
            .on_hover_cursor(egui::CursorIcon::Grab);
            self.frames.view_pictures.paint(ui, id);
            let edit_id = ui.id().with(("view_name_edit", id));
            let editing_key = ui.id().with(("view_renaming", id));
            if ui
                .data(|data| data.get_temp::<bool>(editing_key))
                .unwrap_or(false)
            {
                self.name_being_typed(ui, id, &name, edit_id);
            } else {
                // A click shows the view; a slow second click on the shown view, or F2 with it picked, renames it in place.
                let label = ui.add(egui::Label::new(name.clone()).sense(egui::Sense::click()));
                let now = ui.input(|input| input.time);
                let last_key = ui.id().with(("view_last_click", id));
                let last: f64 = ui
                    .data(|data| data.get_temp(last_key))
                    .unwrap_or(f64::NEG_INFINITY);
                let f2 = picked
                    && !ui.ctx().wants_keyboard_input()
                    && ui.input(|input| input.key_pressed(egui::Key::F2));
                if label.clicked() {
                    ui.data_mut(|data| data.insert_temp(last_key, now));
                    if picked && (0.35..=1.5).contains(&(now - last)) {
                        self.start_rename(ui, id, &name, edit_id);
                    } else {
                        self.select_view(ui, Some(id));
                        self.restore_view(&name);
                    }
                }
                if label.double_clicked() {
                    self.maximised = Some(self.active);
                }
                if f2 {
                    self.start_rename(ui, id, &name, edit_id);
                }
            }
            self.view_scale_choice(ui, id);
            self.sheet_mark(ui, id);
            let label = self.text.render(&Message::new("ui.views.place"));
            let place = ui.add_enabled(sheet.is_some(), egui::Button::new(label));
            if place.clicked() {
                if let Some(sheet) = sheet {
                    self.place_view(id, &name, sheet, None);
                }
            }
            self.view_actions(ui, id, &name);
        });
        if picked {
            ui_kit::chosen_wash(ui.painter(), row.response.rect);
        }
    }

    /// The row's actions: Update, Duplicate, Duplicate with annotation, Delete and Lock, on the view's current name.
    fn view_actions(&mut self, ui: &mut egui::Ui, id: u64, name: &str) {
        // The row's actions take the view's current name, which a rename this frame may have changed.
        let current = self
            .doc
            .view_by_id(id)
            .map_or_else(|| name.to_owned(), |view| view.name.clone());
        if ui
            .button(self.text.render(&Message::new("ui.views.update")))
            .clicked()
        {
            self.update_view(&current);
        }
        if ui
            .button(self.text.render(&Message::new("ui.views.duplicate")))
            .clicked()
        {
            self.duplicate_view_named(&current);
        }
        if ui
            .button(
                self.text
                    .render(&Message::new("ui.views.duplicate_annotation")),
            )
            .clicked()
        {
            self.duplicate_view_with_annotation_named(&current);
        }
        if ui
            .button(self.text.render(&Message::new("ui.views.match_settings")))
            .clicked()
        {
            self.match_settings_to(&current);
        }
        if ui
            .button(self.text.render(&Message::new("ui.views.delete")))
            .clicked()
        {
            self.request_delete(&current);
        }
        self.lock_button(ui, id, &current);
    }

    /// A 2D view's scale, chosen from the usual scales.
    fn view_scale_choice(&mut self, ui: &mut egui::Ui, id: u64) {
        // A 2D view shows its scale; a 3D one has none.
        // Its scale is chosen here, as a 2D view's sheets show it at.
        if let Some(scale) = self.doc.view_by_id(id).and_then(|view| view.scale) {
            let mut picked = None;
            ui_kit::dropdown(
                ui,
                format!("view scale {id}"),
                curva_document::layouts::scale_text(scale),
                |ui| {
                    for n in VIEW_SCALES {
                        let text = curva_document::layouts::scale_text(n);
                        if ui_kit::choice(ui, (scale - n).abs() < 1e-12, text).clicked() {
                            picked = Some(n);
                        }
                    }
                },
            );
            if let Some(n) = picked {
                self.undoable(|doc| {
                    doc.set_view_scale(id, Some(n));
                });
            }
        }
    }
    /// The view the person last clicked in the panel, kept for the frame by the panel's id.
    fn selected_view(&self, ui: &egui::Ui) -> Option<u64> {
        ui.data(|data| data.get_temp(ui.id().with("views selected")))
            .flatten()
    }

    /// Starts renaming a view in place: its name becomes a field with the focus, until Enter, leaving it or Escape.
    fn start_rename(&self, ui: &egui::Ui, id: u64, name: &str, edit_id: egui::Id) {
        ui.data_mut(|data| {
            data.insert_temp(ui.id().with(("view_renaming", id)), true);
            data.insert_temp(ui.id().with(("view_name", id)), name.to_owned());
        });
        ui.memory_mut(|memory| memory.request_focus(edit_id));
    }

    /// The name field of a view being renamed: Enter or leaving it renames the view, Escape keeps the name.
    fn name_being_typed(&mut self, ui: &mut egui::Ui, id: u64, name: &str, edit_id: egui::Id) {
        let key = ui.id().with(("view_name", id));
        let renaming = ui.id().with(("view_renaming", id));
        let mut text: String = ui
            .data(|data| data.get_temp(key))
            .unwrap_or_else(|| name.to_owned());
        let field = ui.add(
            egui::TextEdit::singleline(&mut text)
                .id(edit_id)
                .desired_width(180.0),
        );
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            ui.memory_mut(|memory| memory.surrender_focus(edit_id));
            ui.data_mut(|data| data.insert_temp(renaming, false));
        } else if field.lost_focus() {
            ui.data_mut(|data| data.insert_temp(renaming, false));
            if text.trim() != name {
                self.rename_view_to(name, text.trim());
            }
        } else {
            ui.data_mut(|data| data.insert_temp(key, text));
        }
    }

    fn select_view(&self, ui: &egui::Ui, view: Option<u64>) {
        ui.data_mut(|data| data.insert_temp(ui.id().with("views selected"), view));
    }

    /// The first sheet that shows the view, by its number or name, with how many more show it, and all of them in its
    /// hover text; a click goes to the first. A hollow
    /// dot when no sheet shows it yet.
    fn sheet_mark(&mut self, ui: &mut egui::Ui, view: u64) {
        let sheets = self.doc.sheet_ids_showing_view(view);
        match sheets.first().copied() {
            Some(first) => {
                let names: Vec<String> = sheets
                    .iter()
                    .filter_map(|&sheet| self.doc.layout(sheet))
                    .map(sheet_label)
                    .collect();
                let mut label = names.first().cloned().unwrap_or_default();
                if sheets.len() > 1 {
                    label = format!("{label} +{}", sheets.len() - 1);
                }
                let response = ui.button(label).on_hover_text(names.join(", "));
                if response.clicked() {
                    self.go_to_space(Some(first));
                }
            }
            None => {
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                let stroke = ui.visuals().widgets.noninteractive.fg_stroke;
                ui.painter().circle_stroke(rect.center(), 4.5, stroke);
                let hint = self.text.render(&Message::new("ui.views.not_placed"));
                response.on_hover_text(hint);
            }
        }
    }

    /// Locks or unlocks a view, as one undo step. A locked view is marked; the viewport does not hold it still yet.
    fn lock_button(&mut self, ui: &mut egui::Ui, id: u64, current: &str) {
        let locked = self.doc.view_by_id(id).is_some_and(|view| view.locked);
        let key = if locked {
            "ui.views.unlock"
        } else {
            "ui.views.lock"
        };
        if ui.button(self.text.render(&Message::new(key))).clicked() {
            self.undoable(|doc| {
                doc.set_view_locked(current, !locked);
            });
        }
    }

    /// Deletes a view at once, unless it is on a sheet: then the question names the sheets first.
    fn request_delete(&mut self, name: &str) {
        let placed = self
            .doc
            .saved_view(name)
            .is_some_and(|view| !self.doc.sheets_showing_view(view.id).is_empty());
        if placed {
            self.frames.views_ui.asked_delete = Some(name.to_owned());
        } else {
            self.delete_view_named(name);
        }
    }

    /// The question for a placed view: its sheets are named, and Delete takes it off them too.
    fn ask_delete(&mut self, ui: &mut egui::Ui) {
        let Some(name) = self.frames.views_ui.asked_delete.clone() else {
            return;
        };
        let sheets = self
            .doc
            .saved_view(&name)
            .map(|view| self.doc.sheets_showing_view(view.id))
            .unwrap_or_default()
            .join(", ");
        let text = self.text.render(&Message::with(
            "ui.views.delete_placed",
            vec![name.clone(), sheets],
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
                self.delete_view_named(&name);
            }
            Some(_) => self.frames.views_ui.asked_delete = None,
            None => {}
        }
    }

    /// Renames a view as one undo step. An empty name, or one another view has, is refused with a
    /// line on the command line. Returns whether the view was renamed.
    fn rename_view_to(&mut self, old: &str, new: &str) -> bool {
        if new.is_empty() || (new != old && self.doc.saved_view(new).is_some()) {
            self.view_note("error.view_rename", Vec::new());
            return false;
        }
        let mut renamed = false;
        self.undoable(|doc| renamed = doc.rename_view(old, new));
        if !renamed {
            self.view_note("error.view_rename", Vec::new());
        }
        renamed
    }

    /// The model's shown width and height for a view, in model units; None when there is no model to show.
    pub(crate) fn shown_size(&self, view: u64) -> Option<[f64; 2]> {
        let saved = self.doc.view_by_id(view)?;
        model_bounds(&self.doc, saved).map(|bounds| model_shown_by(bounds, saved))
    }

    /// Places a view on `sheet`, at `middle` (a point of the paper, in its units) when that spot is free, else in the
    /// first free space, as one undo step. The model's shown size sizes its frame. If there is no room, the command
    /// line says so.
    pub(crate) fn place_view(
        &mut self,
        view: u64,
        name: &str,
        sheet: u64,
        middle: Option<[f64; 2]>,
    ) {
        let shows = self.shown_size(view);
        let mut placed = false;
        self.undoable(|doc| {
            placed = doc
                .place_view_in_free_space(view, sheet, middle, shows)
                .is_ok();
        });
        if placed {
            self.view_note("done.view_placed", vec![name.to_owned()]);
        } else {
            self.view_note("error.view_place", vec![name.to_owned()]);
        }
    }

    /// Copies a view under a new name, as one undo step, and says the copy's name.
    /// Starts MatchViewSettings with this view as the one to match from, its name typed in.
    fn match_settings_to(&mut self, name: &str) {
        self.processor.submit(&mut self.doc, "MatchViewSettings");
        self.processor.submit(&mut self.doc, name);
    }

    fn duplicate_view_named(&mut self, name: &str) {
        let mut copy = None;
        self.undoable(|doc| copy = doc.duplicate_view(name));
        match copy {
            Some(copy) => self.view_note("done.view_copied", vec![copy]),
            None => self.view_note("error.view_copy", vec![name.to_owned()]),
        }
    }

    /// Copies a view with the annotation drawn in it, as one undo step, and says the copy's name.
    fn duplicate_view_with_annotation_named(&mut self, name: &str) {
        let mut copy = None;
        self.undoable(|doc| copy = doc.duplicate_view_with_annotation(name));
        match copy {
            Some(copy) => self.view_note("done.view_copied", vec![copy]),
            None => self.view_note("error.view_copy", vec![name.to_owned()]),
        }
    }

    /// Deletes a view, as one undo step. The line on the command line names the sheets it was on: their
    /// details keep their picture but show no view.
    fn delete_view_named(&mut self, name: &str) {
        let sheets = self
            .doc
            .saved_view(name)
            .map(|view| self.doc.sheets_showing_view(view.id))
            .unwrap_or_default();
        let mut deleted = false;
        self.undoable(|doc| deleted = doc.delete_view(name));
        if !deleted {
            self.view_note("error.view_delete", vec![name.to_owned()]);
        } else if sheets.is_empty() {
            self.view_note("done.view_deleted", vec![name.to_owned()]);
        } else {
            self.view_note(
                "done.view_deleted_on",
                vec![name.to_owned(), sheets.join(", ")],
            );
        }
    }

    /// Moves a view into a folder, or out of every folder (None), as one undo step.
    fn move_view_to(&mut self, view: u64, folder: Option<&str>) {
        let Some(name) = self.doc.view_by_id(view).map(|saved| saved.name.clone()) else {
            return;
        };
        let mut moved = false;
        self.undoable(|doc| moved = doc.move_view(&name, folder));
        if !moved {
            let target = match folder {
                Some(folder) => folder.to_owned(),
                None => self.text.render(&Message::new("ui.views.no_folder")),
            };
            self.view_note("error.view_move", vec![name, target]);
        }
    }

    /// A new folder, named in turn "New folder", "New folder 2", and so on, as one undo step.
    /// The clone folder controls: a set-up view and a folder, then Make one view per level. The folder takes a view
    /// for each level, and follows the levels from then on.
    fn clone_controls(&mut self, ui: &mut egui::Ui) {
        let heading = self.text.render(&Message::new("ui.views.clone"));
        let template_hint = self.text.render(&Message::new("ui.views.clone_template"));
        let folder_hint = self.text.render(&Message::new("ui.views.clone_folder"));
        let make = self.text.render(&Message::new("ui.views.make_clones"));
        // Every level, by id: the clone folder follows the levels on its own from here.
        let levels: Vec<u64> = self
            .doc
            .state()
            .levels
            .highest_first()
            .iter()
            .map(|level| level.id)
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
        // The copies of levels that are gone stay until asked to go, and say so here.
        let folders: Vec<String> = self
            .doc
            .clone_folders()
            .iter()
            .map(|c| c.folder.clone())
            .collect();
        for folder in folders {
            let gone = self.doc.gone_copies(&folder).len();
            if gone == 0 {
                continue;
            }
            let words = self.text.render(&Message::with(
                "ui.views.gone_copies",
                vec![gone.to_string(), folder.clone()],
            ));
            ui.label(words);
            let delete = self.text.render(&Message::new("ui.views.delete_gone"));
            if ui.button(delete).clicked() {
                self.undoable(|doc| {
                    doc.delete_gone_copies(&folder);
                });
            }
        }
        if ui.add_enabled(ready, egui::Button::new(make)).clicked() {
            // The set-up view is named in the template field; the folder is made from it.
            if let Some(from) = self.doc.saved_view(&template).map(|saved| saved.id) {
                let before = self.doc.state().clone();
                if self.doc.add_clone_folder(&folder, from, &levels).is_ok() {
                    self.doc.record_change(before);
                }
            }
        }
    }

    /// A new view from the active viewport as it is now, named "View" or, when that is taken, "View 2" and so on.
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

    /// Makes the elevations of the model from the chosen sides (0 North, 1 East, 2 South, 3 West), each looking in
    /// from its side with the project north turned in, framed on the whole model, as one undo step.
    fn new_elevations(&mut self, sides: &[usize]) {
        let words = [
            "ui.views.side.north",
            "ui.views.side.east",
            "ui.views.side.south",
            "ui.views.side.west",
        ];
        let turn = curva_document::sheet::north_angle(self.doc.state()).to_radians();
        let north = [turn.sin(), turn.cos(), 0.0];
        let east = [north[1], -north[0], 0.0];
        let from = [north, east, north.map(|v| -v), east.map(|v| -v)];
        let (centre, distance) = model_frame(&self.doc);
        let before = self.doc.state().clone();
        for &side in sides {
            let Some(key) = words.get(side) else {
                continue;
            };
            let side_name = self.text.render(&Message::new(*key));
            let base = self
                .text
                .render(&Message::with("ui.views.elevation_name", vec![side_name]));
            let name = unique_elevation_name(&self.doc, &base);
            // The view looks the way the side faces away from: its forward is inward, its right is forward turned.
            let forward = from[side].map(|v| -v);
            let right = [forward[1], -forward[0], 0.0];
            let mut view = curva_viewport::StandardView::Front
                .camera()
                .saved(name.clone(), curva_viewport::StandardView::Front);
            view.name = name;
            view.kind = "Elevation".to_owned();
            view.folder = Some("Elevations".to_owned());
            view.axes = Some([forward, right, [0.0, 0.0, 1.0]]);
            view.parallel = true;
            view.target = centre;
            view.distance = distance;
            self.doc.save_view(view);
        }
        self.doc.record_change(before);
    }

    fn create_folder(&mut self) {
        let base = self.text.render(&Message::new("ui.views.new_folder"));
        let mut created = None;
        self.undoable(|doc| {
            for number in 1..=99 {
                let name = if number == 1 {
                    base.clone()
                } else {
                    format!("{base} {number}")
                };
                if doc.create_view_folder(&name) {
                    created = Some(name);
                    break;
                }
            }
        });
        if let Some(name) = created {
            self.view_note("done.folder_created", vec![name]);
        }
    }

    /// Renames a folder with its views, as one undo step. An empty name, or one another folder has,
    /// is refused on the command line. Returns whether the folder was renamed.
    fn rename_folder_to(&mut self, old: &str, new: &str) -> bool {
        let taken = self
            .doc
            .view_folders()
            .iter()
            .any(|held| held.eq_ignore_ascii_case(new) && !held.eq_ignore_ascii_case(old));
        if new.is_empty() || taken {
            self.view_note("error.view_folder_rename", Vec::new());
            return false;
        }
        let mut renamed = false;
        self.undoable(|doc| renamed = doc.rename_view_folder(old, new));
        if !renamed {
            self.view_note("error.view_folder_rename", Vec::new());
        }
        renamed
    }

    /// Deletes a folder as one undo step. Its views stay and move out of every folder; none is lost.
    fn delete_folder_named(&mut self, folder: &str) {
        let mut moved = 0;
        self.undoable(|doc| moved = doc.delete_view_folder(folder));
        self.view_note(
            "done.folder_deleted",
            vec![folder.to_owned(), moved.to_string()],
        );
    }

    /// Says a line on the command line, in the words of its key.
    fn view_note(&mut self, key: &'static str, args: Vec<String>) {
        let line = self.text.render(&Message::with(key, args));
        self.processor.note(line);
    }
}

/// The lowest and highest corners of the model the view shows: the objects on no sheet whose layer is visible and not
/// hidden in the view, or None when there are none.
/// The middle of the whole model and the distance an elevation stands back from it: the model's diagonal, and at
/// least the standard flat view's distance.
fn model_frame(doc: &curva_document::Document) -> (curva_kernel::Point, f64) {
    let mut found: Option<(curva_kernel::Point, curva_kernel::Point)> = None;
    for (low, high) in doc
        .state()
        .objects
        .iter()
        .filter(|object| object.space.is_none())
        .filter_map(|object| object.shape.bounds())
    {
        found = Some(match found {
            None => (low, high),
            Some((a, b)) => (
                std::array::from_fn(|k| a[k].min(low[k])),
                std::array::from_fn(|k| b[k].max(high[k])),
            ),
        });
    }
    let standing_back = curva_viewport::StandardView::Front.camera().distance;
    match found {
        None => ([0.0; 3], standing_back),
        Some((low, high)) => {
            let centre = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
            let diagonal = (0..3)
                .map(|k| (high[k] - low[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            (centre, standing_back.max(diagonal))
        }
    }
}

/// An elevation's name, `base` or `base 2` and on, as no view has it.
fn unique_elevation_name(doc: &curva_document::Document, base: &str) -> String {
    (1u32..)
        .map(|number| {
            if number == 1 {
                base.to_owned()
            } else {
                format!("{base} {number}")
            }
        })
        .find(|name| doc.saved_view(name).is_none())
        .unwrap_or_default()
}

fn model_bounds(
    doc: &curva_document::Document,
    view: &curva_document::SavedView,
) -> Option<(curva_kernel::Point, curva_kernel::Point)> {
    let hidden = view.hidden_layers.clone().unwrap_or_default();
    let layers = &doc.state().layers;
    let shown = |layer: u64| {
        !hidden.contains(&layer)
            && layers
                .iter()
                .find(|l| l.id == layer)
                .is_none_or(|l| l.visible)
    };
    let mut found: Option<(curva_kernel::Point, curva_kernel::Point)> = None;
    for (low, high) in doc
        .state()
        .objects
        .iter()
        .filter(|object| object.space.is_none() && shown(object.layer))
        .filter_map(|object| object.shape.bounds())
    {
        found = Some(match found {
            None => (low, high),
            Some((a, b)) => (
                std::array::from_fn(|k| a[k].min(low[k])),
                std::array::from_fn(|k| b[k].max(high[k])),
            ),
        });
    }
    found
}

/// How much of the model between `bounds` a flat view shows about its middle, in model units, across and up the
/// paper. The view's own middle is its target.
fn model_shown_by(
    bounds: (curva_kernel::Point, curva_kernel::Point),
    view: &curva_document::SavedView,
) -> [f64; 2] {
    let camera = curva_viewport::Camera::from_saved(view);
    let [right, up] = camera.across();
    let (low, high) = bounds;
    let mut half = [0.0f64; 2];
    for corner in 0..8 {
        let from: curva_kernel::Point = std::array::from_fn(|k| {
            let side = if corner >> k & 1 == 0 { low } else { high };
            side[k] - camera.target[k]
        });
        for (reach, along) in half.iter_mut().zip([right, up]) {
            let across: f64 = (0..3).map(|k| from[k] * along[k]).sum();
            *reach = reach.max(across.abs());
        }
    }
    half.map(|reach| 2.0 * reach)
}

/// A sheet by its number, or its name when it has none.
fn sheet_label(layout: &curva_document::layouts::Layout) -> String {
    layout
        .number()
        .filter(|number| !number.is_empty())
        .map_or_else(|| layout.name.clone(), str::to_owned)
}

/// Whether a view's name, kind or folder matches the search, as the Layers panel's search does.
fn view_matches(view: &curva_document::SavedView, search: &str) -> bool {
    search.is_empty()
        || super::layer_tools::name_matches(&view.name, search)
        || super::layer_tools::name_matches(&view.kind, search)
        || view
            .folder
            .as_deref()
            .is_some_and(|folder| super::layer_tools::name_matches(folder, search))
}
