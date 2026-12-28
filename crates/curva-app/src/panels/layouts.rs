//! The Layouts panel (spec `layouts-and-views-panels.md` §3, #874): one list of the model's
//! layouts, in the user's folders, each with its sheet number, name and paper, and the views on it
//! folded under it (`placed`). A click opens one, dragging puts it elsewhere in the order (which
//! the sheet index and Print use) or in a folder, and a right-click has the rest. A view dragged
//! from the Views panel onto a layout is placed on it. As drawn in `ui-frame.md` §7e.

mod placed;

use super::layer_tools::name_matches;
use super::views::DraggedView;
use crate::icons::panels as icon;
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
    /// The row picked, which F2 renames.
    picked: Option<Row>,
    /// The row being renamed.
    renaming: Option<Renaming>,
    /// A layout clicked while it was picked, and when: it is renamed once that can no longer be
    /// the start of a double-click.
    clicked_again: Option<(u64, f64)>,
    /// The folders folded shut.
    shut: BTreeSet<String>,
    /// The layouts whose views are shown under them.
    unfolded: BTreeSet<u64>,
    /// The small pictures of the sheets.
    thumbs: crate::sheet_thumbs::Thumbnails,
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
    UseAsTemplate(u64),
    NewSheet(String),
    Delete(Row),
    /// The row's layouts, ticked in the Print panel.
    Print(Row),
    Rename(Row),
    Renamed,
    /// A layout moved one place up (false) or down (true) among its folder's sheets.
    Move(u64, bool),
    /// Into a folder or none, before another layout or last.
    Place(u64, Option<String>, Option<u64>),
    Resize(u64, [f64; 2], PaperUnit),
    Fold(String),
    /// Shows or hides the views on a layout.
    Unfold(u64),
    /// Opens a layout with one of its details chosen, by its frame.
    Detail(u64, u64),
    /// A view placed on a layout, by their names.
    PlaceView(String, String),
    New,
    NewFolder,
    /// Small pictures of the sheets in the list, or none.
    Pictures(bool),
}

impl LayoutsUi {
    /// Whether F2 renames the row picked, the pointer being over the panel: then it leaves the
    /// command line's past as it is.
    pub(crate) fn takes_f2(&self, ctx: &egui::Context) -> bool {
        self.takes_f2 > 0 && self.takes_f2 + 1 >= ctx.cumulative_frame_nr()
    }
}

impl Curva {
    /// The Layouts panel's contents.
    pub(crate) fn layouts_panel(&mut self, ui: &mut egui::Ui) {
        self.frames.layouts_ui.thumbs.update(ui.ctx(), &self.doc);
        self.new_sheet_window(ui.ctx());
        let mut asked = self.layouts_head(ui);
        asked = asked.or_else(|| self.rename_asked(ui));
        ui_kit::scroll(ui, ui_kit::Scroll::Down, |ui| {
            ui_kit::with_gap(ui, 0.0, |ui| {
                asked = self.layout_rows(ui).or(asked.take());
                asked = self.no_folder_row(ui).or(asked.take());
            });
            if self.doc.layouts().is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(ui_kit::ITEM_GAP);
                    ui.label(self.text.render(&Message::new("ui.layouts.none")));
                });
            }
        });
        if let Some(asked) = asked {
            self.layouts_asked(asked);
        }
    }

    /// The search field, and the plus with what can be made.
    fn layouts_head(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let (hint, name) = (say("ui.layouts.search"), say("ui.layouts.add"));
        let about = self.about("ui.layouts.add");
        let templates = self.doc.templates();
        let templates: Vec<String> = templates.iter().map(|l| l.name.clone()).collect();
        let pictured = self.frames.layouts_ui.thumbs.shows();
        let mut asked = None;
        let mut search = std::mem::take(&mut self.frames.layouts_ui.search);
        let add = |ui: &mut egui::Ui| {
            if ui_kit::menu_item(ui, true, say("ui.layout.new"), None).clicked() {
                asked = Some(Asked::New);
            }
            ui_kit::submenu(ui, say("ui.layouts.from_template"), |ui| {
                let papers = ["A4", "A3", "A2", "A1", "A0"];
                let names = templates.iter().map(String::as_str);
                for (index, name) in names.chain(papers).enumerate() {
                    if index == templates.len() && index > 0 {
                        ui_kit::menu_line(ui);
                    }
                    if ui_kit::menu_item(ui, true, name, None).clicked() {
                        asked = Some(Asked::NewSheet(name.to_owned()));
                    }
                }
            });
            if ui_kit::menu_item(ui, true, say("ui.layouts.new_folder"), None).clicked() {
                asked = Some(Asked::NewFolder);
            }
            ui_kit::menu_line(ui);
            let pictures = say("ui.layouts.pictures_show");
            if ui_kit::menu_choice(ui, pictured, &pictures).clicked() {
                asked = Some(Asked::Pictures(!pictured));
            }
        };
        ui_kit::search_with_plus(ui, &mut search, &hint, &name, || about, add);
        self.frames.layouts_ui.search = search;
        asked
    }

    /// While a layout is dragged and there are folders, a last row that takes it out of its own.
    fn no_folder_row(&self, ui: &mut egui::Ui) -> Option<Asked> {
        let dragging = egui::DragAndDrop::has_payload_of_type::<Dragged>(ui.ctx());
        if !dragging || self.doc.layout_folders().is_empty() {
            return None;
        }
        let words = self.text.render(&Message::new("ui.layouts.no_folder"));
        let row = ui_kit::list_row(ui, false, false, |ui| {
            ui_kit::tight(ui);
            ui_kit::tree_indent(ui, 1.0);
            ui_kit::row_words(ui, ui_kit::quiet(words));
        });
        ui_kit::drop_outline::<Dragged>(ui, &row, row.rect);
        let dragged = row.dnd_release_payload::<Dragged>()?;
        Some(Asked::Place(dragged.0, None, None))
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
                asked = self.folder_row(ui, name).or(asked);
                if search.is_empty() && self.frames.layouts_ui.shut.contains(name) {
                    continue;
                }
            }
            for (index, layout) in inside {
                asked = self.layout_row(ui, layout, index).or(asked);
                if self.frames.layouts_ui.unfolded.contains(&layout.id) {
                    asked = self.placed_rows(ui, layout).or(asked);
                }
            }
        }
        asked
    }

    /// A folder's row. A layout dropped on it goes in it.
    fn folder_row(&mut self, ui: &mut egui::Ui, name: &str) -> Option<Asked> {
        let row = Row::Folder(name.to_owned());
        let shut = self.frames.layouts_ui.shut.contains(name);
        let mut asked = None;
        let shown = ui_kit::folder_row(ui, (icon::folder, name, ""), shut, |ui| {
            let typing = self.rename_fields(ui, &row);
            if typing == Some(true) {
                asked = Some(Asked::Renamed);
            }
            typing.is_some()
        });
        let response = shown.row;
        if shown.turned || response.clicked() {
            asked = Some(Asked::Fold(name.to_owned()));
        }
        ui_kit::drop_outline::<Dragged>(ui, &response, response.rect);
        if let Some(dragged) = response.dnd_release_payload::<Dragged>() {
            asked = Some(Asked::Place(dragged.0, Some(name.to_owned()), None));
        }
        if response.clicked() {
            self.frames.layouts_ui.picked = Some(row.clone());
        }
        let say = |key: &'static str| self.text.render(&Message::new(key));
        response.context_menu(|ui| {
            if ui_kit::menu_item(ui, true, say("ui.layouts.rename"), None).clicked() {
                asked = Some(Asked::Rename(row.clone()));
                ui.close();
            }
            if ui_kit::menu_item(ui, true, say("ui.layouts.print"), None).clicked() {
                asked = Some(Asked::Print(row.clone()));
                ui.close();
            }
            ui_kit::menu_line(ui);
            let delete = ui_kit::menu_danger(ui, say("ui.layouts.delete_folder"));
            if ui_kit::described(delete, || say("ui.layouts.folder_keeps").into()).clicked() {
                asked = Some(Asked::Delete(row.clone()));
                ui.close();
            }
        });
        asked
    }

    /// A layout's row: the arrow that shows its views, its number, name and paper. Another layout
    /// dropped on it goes before it; a view is placed on it.
    fn layout_row(&mut self, ui: &mut egui::Ui, layout: &Layout, index: usize) -> Option<Asked> {
        let row = Row::Layout(layout.id);
        let mut title = sheets::layout_title(&self.text, layout, index);
        if layout.is_template() {
            let mark = self.text.render(&Message::new("ui.layouts.template_mark"));
            title = format!("{title} · {mark}");
        }
        // A sheet with no number of its own shows its place in the order, quieter.
        let number = layout.number().map_or_else(
            || ui_kit::quiet((index + 1).to_string()),
            egui::RichText::new,
        );
        let mut asked = None;
        let picked = self.frames.layouts_ui.picked.as_ref() == Some(&row);
        let open = self.open_layout() == Some(layout.id);
        let height = if self.frames.layouts_ui.thumbs.shows() {
            ui_kit::PICTURE_ROW
        } else {
            ui_kit::ROW
        };
        let shut = !self.frames.layouts_ui.unfolded.contains(&layout.id);
        let holds = !layout.details.is_empty();
        let response = ui_kit::tall_row(ui, height, picked, open, |ui| {
            ui_kit::tight(ui);
            if ui_kit::tree_arrow(ui, ui_kit::SHEET_ARROW, height, shut, holds).clicked() && holds {
                asked = Some(Asked::Unfold(layout.id));
            }
            self.frames.layouts_ui.thumbs.paint(ui, &self.doc, layout);
            if let Some(done) = self.rename_fields(ui, &row) {
                asked = done.then_some(Asked::Renamed);
                return;
            }
            let paper = ui_kit::quiet(paper_words(layout));
            let end = |ui: &mut egui::Ui| ui_kit::row_words(ui, paper);
            ui_kit::row_marks(ui, end, |ui| {
                ui_kit::row_words(ui, number);
                ui.add_space(ui_kit::ITEM_GAP);
                ui_kit::row_words(ui, title);
            });
        });
        if let Some(place) = ["0", "1", "2"].get(index) {
            ui_checks::note_spot(ui.ctx(), ("layout", place), response.rect);
        }
        let response = response.interact(egui::Sense::click_and_drag());
        response.dnd_set_drag_payload(Dragged(layout.id));
        ui_kit::drop_outline::<Dragged>(ui, &response, response.rect);
        ui_kit::drop_outline::<DraggedView>(ui, &response, response.rect);
        if let Some(view) = ui_kit::dropped::<DraggedView>(&response) {
            asked = Some(Asked::PlaceView(view.0.clone(), layout.name.clone()));
        }
        if let Some(dragged) = ui_kit::dropped::<Dragged>(&response)
            && dragged.0 != layout.id
        {
            let folder = layout.folder().map(str::to_owned);
            asked = Some(Asked::Place(dragged.0, folder, Some(layout.id)));
        }
        if response.double_clicked() {
            self.frames.layouts_ui.clicked_again = None;
        } else if response.clicked() && picked && open {
            let now = ui.input(|input| input.time);
            self.frames.layouts_ui.clicked_again = Some((layout.id, now));
        } else if response.clicked() && asked.is_none() {
            self.frames.layouts_ui.picked = Some(row);
            asked = Some(Asked::Open(Some(layout.id)));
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
                if ui_kit::menu_item(ui, true, say(key), None).clicked() {
                    asked = Some(does);
                }
            }
            for (key, down) in [
                ("ui.layouts.move_up", false),
                ("ui.layouts.move_down", true),
            ] {
                let can = self.doc.can_move_layout(id, down);
                if ui_kit::menu_item(ui, can, say(key), None).clicked() {
                    asked = Some(Asked::Move(id, down));
                }
            }
            ui_kit::menu_line(ui);
            ui_kit::submenu(ui, say("ui.layouts.paper"), |ui| {
                asked = paper_choices(ui, layout).or(asked.take());
            });
            let [w, h] = layout.size;
            if ui_kit::menu_item(ui, true, say("ui.layouts.turn"), None).clicked() {
                asked = Some(Asked::Resize(id, [h, w], layout.unit));
            }
            ui_kit::submenu(ui, say("ui.layouts.folder"), |ui| {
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
            ui_kit::menu_line(ui);
            if ui_kit::menu_danger(ui, say("ui.layer.delete")).clicked() {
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
                self.print_panel.choose(layouts_of(&self.doc, &row));
                self.open_piece(crate::layout::Piece::Print);
            }
            Asked::Move(id, down) => self.undoable(|doc| {
                doc.step_layout(id, down);
            }),
            Asked::Rename(row) => self.rename_row(row),
            Asked::Renamed => self.renamed_row(),
            Asked::Place(id, folder, before) => {
                self.undoable(|doc| doc.place_layout(id, folder.as_deref(), before));
            }
            Asked::Resize(id, size, unit) => {
                // The paper sizes offered are within the limits; a refused size changes nothing and is not framed.
                let mut refused = None;
                self.undoable(|doc| refused = doc.resize_layout(id, size, unit).err());
                // The open sheet is framed again at its new size.
                if refused.is_none() && self.open_layout() == Some(id) {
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
            Asked::Unfold(id) => {
                if !self.frames.layouts_ui.unfolded.remove(&id) {
                    self.frames.layouts_ui.unfolded.insert(id);
                }
            }
            Asked::Detail(layout, frame) => {
                self.stop_command();
                self.go_to_space(Some(layout));
                self.select_nothing();
                self.doc.select(&[frame]);
            }
            Asked::PlaceView(view, layout) => {
                self.run_lines(&["PlaceView", &view, &layout]);
                if let Some(layout) = self.doc.layouts().iter().find(|l| l.name == layout) {
                    self.frames.layouts_ui.unfolded.insert(layout.id);
                }
            }
            Asked::New => self.frames.layouts_ui.new_sheet.open = true,
            Asked::Pictures(shown) => self.frames.layouts_ui.thumbs.set_shown(shown),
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
}
