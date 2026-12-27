//! The Layouts panel (spec `layouts-and-views-panels.md` §3, #874): one list of the model's
//! layouts, in the user's folders, each with its sheet number, name and paper. A click picks one, a
//! double-click opens it, dragging puts it elsewhere in the order (which the sheet index and Print
//! use) or in a folder, and a right-click has the rest.

use super::layer_tools::name_matches;
use crate::*;
use curva_document::layout_folders::NUMBER;
use curva_document::layouts::{Layout, NameProblem, PAPER_SIZES, PaperUnit};
use std::collections::BTreeSet;

/// A row of the list.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Row {
    Layout(u64),
    Folder(String),
}

/// What the Layouts panel remembers between frames.
#[derive(Default)]
pub(crate) struct LayoutsUi {
    /// The New layout window and its choices.
    pub(crate) new_sheet: super::new_sheet::NewSheet,
    /// The last frame in which F2 would have renamed the row picked.
    takes_f2: u64,
    /// What the search box holds.
    search: String,
    /// The row picked, which the toolbar acts on.
    picked: Option<Row>,
    /// The row being renamed.
    renaming: Option<Renaming>,
    /// A layout clicked while it was picked, and when: it is renamed once that can no longer be
    /// the start of a double-click.
    clicked_again: Option<(u64, f64)>,
    /// The folders folded shut.
    shut: BTreeSet<String>,
    /// The small pictures of the sheets.
    thumbs: crate::sheet_thumbs::Thumbnails,
    /// The sheet last copied with Copy sheet, kept for Paste sheet. Not part of the document and not saved.
    sheet_clip: Option<SheetClip>,
    /// Whether the last press was in the panel, so that it has the keyboard for Copy and Paste sheet.
    keys_focus: bool,
    /// The frame the panel was last drawn in.
    keys_frame: u64,
}

/// A sheet copied for Paste sheet: a snapshot of its document at Copy (its sheet, objects, layers and linetypes), and
/// the sheet's number in that snapshot. Paste always builds the new sheet from the snapshot, in this file or another.
struct SheetClip {
    sheet: Document,
    layout: u64,
}

/// The sheet keys the Layouts panel takes when it has the keyboard: Ctrl+C copies the selected sheet, and
/// Ctrl+V pastes the kept sheet after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SheetKey {
    Copy,
    Paste,
}

/// The sheet action a key press makes, given whether the Layouts panel has the keyboard, whether a
/// sheet is selected in it and whether a sheet is kept for Paste sheet. `None` leaves the key to the
/// rest of the app, the objects' copy and paste included.
pub(crate) fn sheet_key_action(
    panel_focused: bool,
    sheet_selected: bool,
    sheet_kept: bool,
    key: SheetKey,
) -> Option<SheetKey> {
    if !panel_focused || !sheet_selected {
        return None;
    }
    match key {
        SheetKey::Copy => Some(SheetKey::Copy),
        SheetKey::Paste => sheet_kept.then_some(SheetKey::Paste),
    }
}

/// The window's Copy and Paste events of the mark, taken out of `events` for the panel when it takes
/// them. Anything else stays for the rest of the app.
fn take_sheet_events(events: &mut Vec<egui::Event>, copy: bool, paste: bool) -> (bool, bool) {
    let (mut took_copy, mut took_paste) = (false, false);
    events.retain(|event| match event {
        egui::Event::Copy if copy => {
            took_copy = true;
            false
        }
        egui::Event::Paste(text) if paste && text == CLIPBOARD_MARK => {
            took_paste = true;
            false
        }
        _ => true,
    });
    (took_copy, took_paste)
}

/// A row being renamed: its number and name so far, and whether its name was given the keyboard
/// and Enter was pressed.
struct Renaming {
    row: Row,
    number: String,
    name: String,
    /// The sheet's title, as the title block and the sheet index show it.
    title: String,
    begun: bool,
    entered: bool,
}

/// A layout dragged by its row.
struct Dragged(u64);

/// What a row asks for, done after the list is drawn.
enum Asked {
    Open(Option<u64>),
    Copy(u64),
    Duplicate(u64),
    /// Kept on the sheet clipboard, for Paste sheet.
    CopySheet(u64),
    /// A copy of the sheet clipboard, put right after this sheet.
    PasteSheet(u64),
    UseAsTemplate(u64),
    NewSheet(String),
    Delete(Row),
    /// The row's layouts, ticked in the Print panel.
    Print(Row),
    Rename(Row),
    Renamed,
    /// A layout moved one place up (false) or down (true) among its folder's sheets.
    Move(u64, bool),
    /// The sheets numbered again in the panel's order, as the NumberSheets command does.
    Renumber,
    /// Into a folder or none, before another layout or last.
    Place(u64, Option<String>, Option<u64>),
    Resize(u64, [f64; 2], PaperUnit),
    Fold(String),
    NewFolder,
}

impl LayoutsUi {
    /// Whether F2 renames the row picked, the pointer being over the panel: then it leaves the
    /// command line's past as it is.
    pub(crate) fn takes_f2(&self, ctx: &egui::Context) -> bool {
        self.takes_f2 > 0 && self.takes_f2 + 1 >= ctx.cumulative_frame_nr()
    }

    /// The sheet picked, if the picked row is a sheet.
    fn picked_sheet(&self) -> Option<u64> {
        match self.picked {
            Some(Row::Layout(id)) => Some(id),
            _ => None,
        }
    }

    /// Whether the panel takes Copy and Paste sheet this frame, as (copy, paste): it had the keyboard
    /// when last drawn (drawn in the last frame, its last press in it), a sheet is picked, and no text
    /// field has the keyboard. Read before the other keys, as the panel is drawn after them.
    pub(crate) fn sheet_keys_taken(&self, ctx: &egui::Context) -> (bool, bool) {
        let focused = self.keys_focus
            && self.keys_frame + 1 >= ctx.cumulative_frame_nr()
            && !ctx.egui_wants_keyboard_input();
        let selected = self.picked_sheet().is_some();
        let kept = self.sheet_clip.is_some();
        (
            sheet_key_action(focused, selected, kept, SheetKey::Copy).is_some(),
            sheet_key_action(focused, selected, kept, SheetKey::Paste).is_some(),
        )
    }
}

impl Curva {
    /// The Layouts panel's contents.
    pub(crate) fn layouts_panel(&mut self, ui: &mut egui::Ui) {
        self.frames.layouts_ui.thumbs.update(ui.ctx(), &self.doc);
        self.new_sheet_window(ui.ctx());
        self.sheet_keys(ui);
        let mut asked = self.layouts_toolbar(ui);
        asked = asked.or_else(|| self.rename_asked(ui));
        ui_kit::with_gap(ui, 0.0, |ui| {
            if let Some(a) = self.model_row(ui) {
                asked = Some(a);
            }
            if let Some(a) = self.layout_rows(ui) {
                asked = Some(a);
            }
        });
        if self.doc.layouts().is_empty() {
            ui.label(self.text.render(&Message::new("ui.layouts.none")));
        }
        if let Some(asked) = asked {
            self.layouts_asked(asked);
        }
    }

    /// Copy sheet and Paste sheet from the keys, when the panel has the keyboard (see
    /// `sheet_keys_taken`), as the sheet's menu does. Then the panel's focus is set for the next frame:
    /// a press inside it gives it, a press anywhere else takes it.
    fn sheet_keys(&mut self, ui: &egui::Ui) {
        let (copy, paste) = self.frames.layouts_ui.sheet_keys_taken(ui.ctx());
        if let Some(id) = self
            .frames
            .layouts_ui
            .picked_sheet()
            .filter(|_| copy || paste)
        {
            let keys = &self.settings.keys;
            let copy_keys = keymap::shortcuts_for(keys, Action::Copy);
            let paste_keys = keymap::shortcuts_for(keys, Action::Paste);
            let (copy_asked, paste_asked) = ui.ctx().input_mut(|input| {
                let copy_key = copy && keymap::consume(input, &copy_keys);
                let paste_key = paste && keymap::consume(input, &paste_keys);
                let (copy_event, paste_event) = take_sheet_events(&mut input.events, copy, paste);
                (copy_key || copy_event, paste_key || paste_event)
            });
            if copy_asked {
                self.layouts_asked(Asked::CopySheet(id));
            }
            if paste_asked {
                self.layouts_asked(Asked::PasteSheet(id));
            }
        }
        let pressed = ui.input(|input| input.pointer.primary_pressed());
        let state = &mut self.frames.layouts_ui;
        if pressed {
            state.keys_focus = ui.rect_contains_pointer(ui.max_rect());
        }
        state.keys_frame = ui.ctx().cumulative_frame_nr();
    }

    /// New layout, New folder, Copy, Print and Delete, then the search box.
    fn layouts_toolbar(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let picked = self.frames.layouts_ui.picked.clone();
        let (mut asked, mut new_layout) = (None, false);
        let templates: Vec<String> = self
            .doc
            .templates()
            .iter()
            .map(|l| l.name.clone())
            .collect();
        ui.horizontal(|ui| {
            ui_kit::with_gap(ui, ui_kit::TIGHT_GAP, |ui| {
                ui.menu_button(say("ui.layouts.from_template"), |ui| {
                    for name in &templates {
                        if ui_kit::menu_item(ui, true, name.clone(), None).clicked() {
                            asked = Some(Asked::NewSheet(name.clone()));
                            ui.close();
                        }
                    }
                    if !templates.is_empty() {
                        ui.separator();
                    }
                    for paper in ["A4", "A3", "A2", "A1", "A0"] {
                        if ui_kit::menu_item(ui, true, paper.to_owned(), None).clicked() {
                            asked = Some(Asked::NewSheet(paper.to_owned()));
                            ui.close();
                        }
                    }
                });
                ui.menu_button(say("ui.layouts.pictures"), |ui| {
                    let shown = self.frames.layouts_ui.thumbs.shows(&self.doc);
                    if ui_kit::menu_choice(ui, shown, &say("ui.layouts.pictures_show")).clicked() {
                        self.frames.layouts_ui.thumbs.set_shown(!shown);
                        ui.close();
                    }
                });
                let mut tool = |icon: &str, hint: String| {
                    ui_kit::icon_button(ui, icon, ui_kit::TOOL_BUTTON, &hint).clicked()
                };
                new_layout = tool("layer.new", say("ui.layout.new"));
                if tool("layouts.new_folder", say("ui.layouts.new_folder")) {
                    asked = Some(Asked::NewFolder);
                }
                let copy = tool("layouts.copy", say("ui.layouts.copy"));
                let print = tool("print", say("ui.layouts.print"));
                let delete = tool("layer.delete", say("ui.layer.delete"));
                match picked {
                    Some(Row::Layout(id)) if copy => asked = Some(Asked::Copy(id)),
                    Some(row) if print => asked = Some(Asked::Print(row)),
                    Some(row) if delete => asked = Some(Asked::Delete(row)),
                    _ => {}
                }
            });
        });
        let hint = say("ui.layer.search");
        ui.add(
            ui_kit::field(&mut self.frames.layouts_ui.search)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        if new_layout {
            self.frames.layouts_ui.new_sheet.open = true;
        }
        asked
    }

    /// The model, first, so the panel opens it as it opens a layout. A layout dropped on it
    /// leaves its folder.
    fn model_row(&self, ui: &mut egui::Ui) -> Option<Asked> {
        let model = self.text.render(&Message::new("ui.layout.model"));
        let row = ui_kit::list_row(ui, false, self.open_layout().is_none(), |ui| {
            ui.add_space(ui_kit::ITEM_GAP);
            ui_kit::row_words(ui, ui_kit::strong(model));
        });
        ui_kit::drop_outline::<Dragged>(ui, &row, row.rect);
        if let Some(dragged) = row.dnd_release_payload::<Dragged>() {
            return Some(Asked::Place(dragged.0, None, None));
        }
        row.double_clicked().then_some(Asked::Open(None))
    }

    /// Layouts in no folder, then each folder with its own. While searching, only the layouts
    /// that match, with every folder open.
    fn layout_rows(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let layouts = self.doc.layouts().to_vec();
        let search = self.frames.layouts_ui.search.trim().to_owned();
        let found = |index: usize, layout: &Layout, text: &Translations| {
            search.is_empty()
                || name_matches(&sheets::layout_title(text, layout, index), &search)
                || layout.number().is_some_and(|n| name_matches(n, &search))
        };
        let mut asked = None;
        let folders = self.doc.layout_folders().into_iter().map(Some);
        for folder in std::iter::once(None).chain(folders) {
            let inside: Vec<(usize, &Layout)> = layouts
                .iter()
                .enumerate()
                .filter(|(index, l)| {
                    l.folder() == folder.as_deref() && found(*index, l, &self.text)
                })
                .collect();
            if let Some(name) = &folder {
                if !search.is_empty() && inside.is_empty() {
                    continue;
                }
                asked = self.folder_row(ui, name, inside.len()).or(asked);
                if search.is_empty() && self.frames.layouts_ui.shut.contains(name) {
                    continue;
                }
            }
            for (index, layout) in inside {
                asked = self.layout_row(ui, layout, index).or(asked);
            }
        }
        asked
    }

    /// A folder's row: its arrow, name and how many layouts it lists.
    fn folder_row(&mut self, ui: &mut egui::Ui, name: &str, count: usize) -> Option<Asked> {
        let row = Row::Folder(name.to_owned());
        let shut = self.frames.layouts_ui.shut.contains(name);
        let mut asked = None;
        let picked = self.frames.layouts_ui.picked.as_ref() == Some(&row);
        let response = ui_kit::list_row(ui, picked, false, |ui| {
            ui_kit::tight(ui);
            if ui_kit::tree_arrow(ui, ui_kit::SHEET_ARROW, ui_kit::ROW, shut, true).clicked() {
                asked = Some(Asked::Fold(name.to_owned()));
            }
            if let Some(done) = self.rename_fields(ui, &row) {
                asked = done.then_some(Asked::Renamed);
            } else {
                ui_kit::row_words(ui, ui_kit::strong(name));
                ui_kit::row_words(ui, ui_kit::quiet(count.to_string()));
            }
        });
        ui_kit::drop_outline::<Dragged>(ui, &response, response.rect);
        if let Some(dragged) = response.dnd_release_payload::<Dragged>() {
            asked = Some(Asked::Place(dragged.0, Some(name.to_owned()), None));
        }
        if response.clicked() {
            self.frames.layouts_ui.picked = Some(row.clone());
        }
        if response.double_clicked() {
            asked = Some(Asked::Fold(name.to_owned()));
        }
        let say = |key: &'static str| self.text.render(&Message::new(key));
        response.context_menu(|ui| {
            if ui.button(say("ui.layouts.rename")).clicked() {
                asked = Some(Asked::Rename(row.clone()));
                ui.close();
            }
            ui.separator();
            let delete = ui_kit::danger_button(ui, say("ui.layouts.delete_folder"));
            if ui_kit::described(delete, || say("ui.layouts.folder_keeps").into()).clicked() {
                asked = Some(Asked::Delete(row.clone()));
                ui.close();
            }
        });
        asked
    }

    /// A layout's row: its grip, number, name and paper. Another layout dropped on it goes before
    /// it.
    fn layout_row(&mut self, ui: &mut egui::Ui, layout: &Layout, index: usize) -> Option<Asked> {
        let row = Row::Layout(layout.id);
        let title = sheets::layout_title(&self.text, layout, index);
        let title = if layout.is_template() {
            format!(
                "{title} · {}",
                self.text.render(&Message::new("ui.layouts.template_mark"))
            )
        } else {
            title
        };
        let number = layout
            .number()
            .map_or_else(|| (index + 1).to_string(), str::to_owned);
        let indent = if layout.folder().is_some() {
            ui_kit::SHEET_ARROW
        } else {
            0.0
        };
        let mut asked = None;
        let picked = self.frames.layouts_ui.picked.as_ref() == Some(&row);
        let open = self.open_layout() == Some(layout.id);
        let response = ui_kit::list_row(ui, picked, open, |ui| {
            ui_kit::tight(ui);
            ui.add_space(indent);
            self.frames.layouts_ui.thumbs.paint(ui, &self.doc, layout);
            let grip = ui.scope_id().with(("layout grip", layout.id));
            ui.dnd_drag_source(grip, Dragged(layout.id), |ui| {
                ui_kit::drag_grip(ui, ui_kit::SHEET_GRIP, ui_kit::ROW)
            })
            .inner
            .on_hover_cursor(egui::CursorIcon::Grab);
            if let Some(done) = self.rename_fields(ui, &row) {
                asked = done.then_some(Asked::Renamed);
                return;
            }
            ui_kit::row_words(ui, ui_kit::quiet(number));
            ui.add_space(ui_kit::TIGHT_GAP);
            ui_kit::row_words(ui, title);
            ui_kit::row_end(ui, ui_kit::quiet(paper_words(layout)));
        });
        if let Some(place) = ["0", "1", "2"].get(index) {
            ui_checks::note_spot(ui.ctx(), ("layout", place), response.rect);
        }
        ui_kit::drop_outline::<Dragged>(ui, &response, response.rect);
        if let Some(dragged) = response.dnd_release_payload::<Dragged>() {
            let folder = layout.folder().map(str::to_owned);
            asked = Some(Asked::Place(dragged.0, folder, Some(layout.id)));
        }
        if response.clicked() {
            self.frames.layouts_ui.picked = Some(row);
        }
        if response.double_clicked() {
            self.frames.layouts_ui.clicked_again = None;
            asked = Some(Asked::Open(Some(layout.id)));
        } else if response.clicked() && picked {
            let now = ui.input(|input| input.time);
            self.frames.layouts_ui.clicked_again = Some((layout.id, now));
        }
        self.layout_menu(&response, layout).or(asked)
    }

    /// The picked row to rename, when F2 is pressed over the panel or a moment has passed since a
    /// second click on it that did not turn into a double-click.
    fn rename_asked(&mut self, ui: &egui::Ui) -> Option<Asked> {
        let state = &mut self.frames.layouts_ui;
        if state.renaming.is_some() {
            return None;
        }
        if let Some((id, at)) = state.clicked_again {
            let now = ui.input(|input| input.time);
            let pause = ui
                .ctx()
                .options(|options| options.input_options.max_double_click_delay);
            if now - at > pause {
                state.clicked_again = None;
                return Some(Asked::Rename(Row::Layout(id)));
            }
            let left = std::time::Duration::from_secs_f64(pause - (now - at));
            ui.ctx().request_repaint_after(left);
        }
        let over = ui.rect_contains_pointer(ui.max_rect());
        let picked = state.picked.clone().filter(|_| over)?;
        state.takes_f2 = ui.ctx().cumulative_frame_nr();
        let pressed =
            |input: &mut egui::InputState| input.consume_key(egui::Modifiers::NONE, egui::Key::F2);
        ui.input_mut(pressed).then_some(Asked::Rename(picked))
    }

    /// The fields of the row being renamed: a layout's number and name, or a folder's name.
    /// `None` for any other row; else whether the typing is done.
    fn rename_fields(&mut self, ui: &mut egui::Ui, row: &Row) -> Option<bool> {
        let renaming = self.frames.layouts_ui.renaming.as_mut();
        let renaming = renaming.filter(|renaming| renaming.row == *row)?;
        let hint = self.text.render(&Message::new("ui.layouts.number"));
        let mut fields = Vec::new();
        if matches!(row, Row::Layout(_)) {
            let field = ui_kit::field(&mut renaming.number).hint_text(hint);
            fields.push(ui.add(field.desired_width(ui_kit::SHEET_NUMBER_WIDTH)));
        }
        let room = ui.available_width();
        let field = ui_kit::field(&mut renaming.name).desired_width(room);
        let field = ui.add(field);
        if matches!(row, Row::Layout(_)) {
            let hint = self.text.render(&Message::new("ui.layouts.title"));
            let title = ui_kit::field(&mut renaming.title)
                .hint_text(hint)
                .desired_width(room);
            fields.push(ui.add(title));
        }
        if !std::mem::replace(&mut renaming.begun, true) {
            field.request_focus();
            return Some(false);
        }
        fields.push(field);
        let left = fields.iter().any(egui::Response::lost_focus);
        // Escape takes the keyboard from the field, and leaves the row as it was.
        if left && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            self.frames.layouts_ui.renaming = None;
            return Some(false);
        }
        renaming.entered = ui.input(|input| input.key_pressed(egui::Key::Enter));
        Some(left && !fields.iter().any(egui::Response::has_focus))
    }

    /// The menu on a layout's row: open, rename, copy, paper, turn, folder, delete.
    fn layout_menu(&self, response: &egui::Response, layout: &Layout) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let id = layout.id;
        let mut asked = None;
        response.context_menu(|ui| {
            if ui_kit::menu_choice(ui, layout.is_template(), &say("ui.layouts.use_as_template"))
                .clicked()
            {
                asked = Some(Asked::UseAsTemplate(layout.id));
                ui.close();
            }
            let plain = [
                ("ui.layouts.open", Asked::Open(Some(id))),
                ("ui.layouts.rename", Asked::Rename(Row::Layout(id))),
                ("ui.layouts.copy", Asked::Copy(id)),
                ("ui.layouts.duplicate", Asked::Duplicate(id)),
                ("ui.layouts.print", Asked::Print(Row::Layout(id))),
            ];
            for (key, does) in plain {
                if ui.button(say(key)).clicked() {
                    asked = Some(does);
                }
            }
            if ui.button(say("ui.layouts.copy_sheet")).clicked() {
                asked = Some(Asked::CopySheet(id));
            }
            let held = self.frames.layouts_ui.sheet_clip.is_some();
            let paste = egui::Button::new(say("ui.layouts.paste_sheet"));
            if ui.add_enabled(held, paste).clicked() {
                asked = Some(Asked::PasteSheet(id));
            }
            for (key, down) in [
                ("ui.layouts.move_up", false),
                ("ui.layouts.move_down", true),
            ] {
                let can = self.doc.can_move_layout(id, down);
                if ui.add_enabled(can, egui::Button::new(say(key))).clicked() {
                    asked = Some(Asked::Move(id, down));
                }
            }
            if !self.doc.numbers_follow_order() && ui.button(say("ui.layouts.renumber")).clicked() {
                asked = Some(Asked::Renumber);
            }
            ui.separator();
            ui.menu_button(say("ui.layouts.paper"), |ui| {
                asked = paper_choices(ui, layout).or(asked.take());
            });
            let [w, h] = layout.size;
            if ui.button(say("ui.layouts.turn")).clicked() {
                asked = Some(Asked::Resize(id, [h, w], layout.unit));
            }
            ui.menu_button(say("ui.layouts.folder"), |ui| {
                if ui_kit::choice(ui, layout.folder().is_none(), say("ui.layouts.no_folder"))
                    .clicked()
                {
                    asked = Some(Asked::Place(id, None, None));
                }
                for folder in self.doc.layout_folders() {
                    if ui_kit::choice(ui, layout.folder() == Some(&folder), folder.as_str())
                        .clicked()
                    {
                        asked = Some(Asked::Place(id, Some(folder), None));
                    }
                }
            });
            ui.separator();
            if ui_kit::danger_button(ui, say("ui.layer.delete")).clicked() {
                asked = Some(Asked::Delete(Row::Layout(id)));
            }
            if asked.is_some() {
                ui.close();
            }
        });
        asked
    }

    /// Carries out what a row or the toolbar asked for.
    fn layouts_asked(&mut self, asked: Asked) {
        match asked {
            Asked::Open(space) if self.open_layout() != space => {
                self.stop_command();
                self.go_to_space(space);
            }
            Asked::Open(_) => {}
            Asked::Copy(id) => {
                self.stop_command();
                self.go_to_space(Some(id));
                self.processor.submit(&mut self.doc, "CopyLayout");
            }
            Asked::NewSheet(name) => {
                self.stop_command();
                self.processor
                    .submit(&mut self.doc, "NewLayoutFromTemplate");
                self.processor.submit(&mut self.doc, &name);
            }
            Asked::UseAsTemplate(id) => {
                self.stop_command();
                self.go_to_space(Some(id));
                self.processor.submit(&mut self.doc, "UseAsTemplate");
            }
            Asked::Duplicate(id) => {
                self.stop_command();
                self.go_to_space(Some(id));
                self.processor.submit(&mut self.doc, "DuplicateLayout");
            }
            Asked::CopySheet(id) => {
                if let Some(sheet) = self.doc.sheet_copy(id) {
                    self.frames.layouts_ui.sheet_clip = Some(SheetClip { sheet, layout: id });
                }
            }
            Asked::PasteSheet(after) => self.paste_sheet_after(after),
            Asked::Delete(Row::Layout(id)) => {
                if self.open_layout() == Some(id) {
                    self.go_to_space(None);
                }
                self.undoable(|doc| doc.delete_layout(id));
            }
            Asked::Delete(Row::Folder(name)) => {
                self.undoable(|doc| doc.delete_layout_folder(&name));
            }
            Asked::Print(row) => {
                // Opening resets the ticks, so the choice is made after it.
                self.open_piece(crate::layout::Piece::Print);
                self.print_panel.choose(layouts_of(&self.doc, &row));
            }
            Asked::Move(id, down) => {
                let mut moved = false;
                self.undoable(|doc| moved = doc.step_layout(id, down));
                if moved && !self.doc.numbers_follow_order() {
                    self.say_note("done.moved_renumber", Vec::new());
                }
            }
            Asked::Renumber => {
                self.stop_command();
                self.processor.submit(&mut self.doc, "NumberSheets");
            }
            Asked::Rename(row) => self.rename_row(row),
            Asked::Renamed => self.renamed_row(),
            Asked::Place(id, folder, before) => {
                self.undoable(|doc| doc.place_layout(id, folder.as_deref(), before));
            }
            Asked::Resize(id, size, unit) => {
                self.undoable(|doc| doc.resize_layout(id, size, unit));
                // The open sheet is framed again at its new size.
                if self.open_layout() == Some(id) {
                    self.go_to_space(None);
                    self.follow_space();
                    self.doc.set_space(Some(id));
                }
            }
            Asked::Fold(name) => {
                if !self.frames.layouts_ui.shut.remove(&name) {
                    self.frames.layouts_ui.shut.insert(name);
                }
            }
            Asked::NewFolder => {
                let word = self.text.render(&Message::new("ui.layouts.folder"));
                let mut name = String::new();
                self.undoable(|doc| name = doc.add_layout_folder(&word));
                self.rename_row(Row::Folder(name));
            }
        }
    }

    pub(crate) fn stop_command(&mut self) {
        if self.processor.is_running() {
            self.processor.cancel(&mut self.doc);
        }
    }

    /// Starts renaming `row` in place.
    fn rename_row(&mut self, row: Row) {
        let (number, name, title) = match &row {
            Row::Layout(id) => self.doc.layout(*id).map_or_else(Default::default, |l| {
                (
                    l.number().unwrap_or_default().to_owned(),
                    l.name.clone(),
                    l.user_text.get("Title").cloned().unwrap_or_default(),
                )
            }),
            Row::Folder(name) => (String::new(), name.clone(), String::new()),
        };
        self.frames.layouts_ui.picked = Some(row.clone());
        self.frames.layouts_ui.renaming = Some(Renaming {
            row,
            number,
            name,
            title,
            begun: false,
            entered: false,
        });
    }

    /// Pastes the sheet clipboard as a new sheet right after sheet `after`, built from the state the sheet had at Copy,
    /// in this file or another. The command line says the new name.
    fn paste_sheet_after(&mut self, after: u64) {
        let Some(clip) = self.frames.layouts_ui.sheet_clip.take() else {
            return;
        };
        let mut made = None;
        self.undoable(|doc| {
            made = doc.paste_sheet_after(&clip.sheet, clip.layout, after);
        });
        self.frames.layouts_ui.sheet_clip = Some(clip);
        let name = made
            .and_then(|id| self.doc.layout(id))
            .map(|l| l.name.clone());
        if let Some(name) = name {
            self.say_note("done.sheet_pasted", vec![name]);
        }
    }

    /// Puts a note on the command line for something a row could not do.
    fn say_note(&mut self, key: &'static str, args: Vec<String>) {
        let line = self.text.render(&Message::with(key, args));
        self.processor.note(line);
    }

    /// Gives the row being renamed what was typed. A layout's name must be its own and not empty:
    /// one that is refused is said in the command line, and stays to be changed after Enter.
    fn renamed_row(&mut self) {
        let Some(mut done) = self.frames.layouts_ui.renaming.take() else {
            return;
        };
        match &done.row {
            Row::Layout(id) => {
                if let Some(problem) = self.doc.layout_name_problem(*id, &done.name) {
                    let key = match problem {
                        NameProblem::Empty => "ui.layouts.name_empty",
                        NameProblem::Used => "ui.layouts.name_used",
                    };
                    self.processor.note(self.text.render(&Message::new(key)));
                    if done.entered {
                        done.begun = false;
                        self.frames.layouts_ui.renaming = Some(done);
                    }
                    return;
                }
                let number = done.number.trim().to_owned();
                self.undoable(|doc| {
                    doc.rename_layout(*id, done.name.trim().to_owned());
                    doc.set_layout_text(*id, NUMBER, &number);
                    doc.set_layout_text(*id, "Title", done.title.trim());
                });
                if self.doc.number_taken(*id) {
                    self.say_note("error.layout_number_taken", vec![number]);
                }
            }
            Row::Folder(old) => {
                let mut renamed = false;
                self.undoable(|doc| renamed = doc.rename_layout_folder(old, &done.name));
                if !renamed && done.name.trim() != old.as_str() {
                    self.say_note("error.layout_folder_name", Vec::new());
                }
                if renamed {
                    let name = done.name.trim().to_owned();
                    if self.frames.layouts_ui.shut.remove(old) {
                        self.frames.layouts_ui.shut.insert(name.clone());
                    }
                    self.frames.layouts_ui.picked = Some(Row::Folder(name));
                }
            }
        }
    }
}

/// A layout's paper in short: `A3`, or its size.
/// The layouts a row stands for: itself, or a folder's, in the panel's order.
fn layouts_of(doc: &Document, row: &Row) -> Vec<u64> {
    let in_row = |layout: &&Layout| match row {
        Row::Layout(id) => layout.id == *id,
        Row::Folder(name) => layout.folder() == Some(name),
    };
    doc.layouts()
        .iter()
        .filter(in_row)
        .map(|layout| layout.id)
        .collect()
}

fn paper_words(layout: &Layout) -> String {
    let [w, h] = layout.size;
    layout.paper_name().map_or_else(
        || format!("{w} × {h} {}", layout.unit.symbol()),
        str::to_owned,
    )
}

/// Paper sizes to choose from, keeping the way the sheet lies.
fn paper_choices(ui: &mut egui::Ui, layout: &Layout) -> Option<Asked> {
    let landscape = layout.size[0] > layout.size[1];
    let mut asked = None;
    for paper in PAPER_SIZES {
        if ui_kit::choice(ui, layout.paper_name() == Some(paper.name), paper.name).clicked() {
            let [w, h] = paper.size;
            let size = if landscape {
                [w.max(h), w.min(h)]
            } else {
                [w.min(h), w.max(h)]
            };
            asked = Some(Asked::Resize(layout.id, size, paper.unit));
        }
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::layouts::PaperUnit;

    #[test]
    fn print_takes_a_layout_or_a_folders_layouts() {
        let mut doc = Document::default();
        let [a, b, c] = ["A", "B", "C"].map(|name| {
            doc.add_layout_sized(name.to_owned(), [297.0, 210.0], PaperUnit::Millimetres)
        });
        let folder = doc.add_layout_folder("Set");
        doc.place_layout(a, Some(&folder), None);
        doc.place_layout(c, Some(&folder), None);
        assert_eq!(layouts_of(&doc, &Row::Layout(b)), [b]);
        let mut in_folder = layouts_of(&doc, &Row::Folder(folder));
        in_folder.sort_unstable();
        assert_eq!(in_folder, [a, c]);
    }

    #[test]
    fn ctrl_c_copies_the_selected_sheet_only_with_the_panel_focused() {
        assert_eq!(
            sheet_key_action(true, true, false, SheetKey::Copy),
            Some(SheetKey::Copy)
        );
        assert_eq!(sheet_key_action(true, false, false, SheetKey::Copy), None);
        assert_eq!(sheet_key_action(false, true, false, SheetKey::Copy), None);
    }

    #[test]
    fn ctrl_v_pastes_the_kept_sheet_only_with_the_panel_focused_and_a_sheet_selected() {
        assert_eq!(
            sheet_key_action(true, true, true, SheetKey::Paste),
            Some(SheetKey::Paste)
        );
        assert_eq!(sheet_key_action(true, true, false, SheetKey::Paste), None);
        assert_eq!(sheet_key_action(true, false, true, SheetKey::Paste), None);
        assert_eq!(sheet_key_action(false, true, true, SheetKey::Paste), None);
    }
}
