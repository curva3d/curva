//! The Layouts panel (spec `layouts-and-views-panels.md` §3, #874): one list of the model's
//! layouts, in the user's folders, each with its sheet number, name and paper. A click picks one, a
//! double-click opens it, dragging puts it elsewhere in the order (which the sheet index and Print
//! use) or in a folder, and a right-click has the rest.

use super::layer_tools::name_matches;
use super::views::DraggedView;
use crate::*;
use curva_document::LayoutClip;
use curva_document::layout_folders::NUMBER;
use curva_document::layouts::{Layout, NameProblem, PAPER_SIZES, PaperUnit};
use std::collections::BTreeSet;

mod delete;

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
    /// The sheets chosen with Ctrl and Shift clicks, and the sheet a Shift click runs from.
    pub(crate) chosen: Vec<u64>,
    pub(crate) anchor: Option<u64>,
    /// The row picked, which the toolbar acts on.
    picked: Option<Row>,
    /// The row being renamed.
    renaming: Option<Renaming>,
    /// A layout clicked while it was picked, and when: it is renamed once that can no longer be
    /// the start of a double-click.
    clicked_again: Option<(u64, f64)>,
    /// The folders folded shut.
    shut: BTreeSet<String>,
    /// What the shared-field boxes hold while they are typed in, by field name.
    drafts: std::collections::BTreeMap<String, String>,
    /// The small pictures of the sheets.
    thumbs: crate::sheet_thumbs::Thumbnails,
    /// The layout whose delete waits for an answer about the views it holds.
    asked_delete: Option<u64>,
    /// The sheet on the clipboard, copied out of the model so it outlives the sheet.
    clip: Option<LayoutClip>,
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
    /// A sheet's switch for hiding the clouds of its older revisions, set to this.
    HideOldClouds(u64, bool),
    Copy(u64),
    /// A layout copied to the clipboard.
    CopyToClip(u64),
    /// The clipboard's layout pasted in as a new sheet.
    Paste,
    Duplicate(u64),
    /// A copy of the sheet with copies of the views its details show.
    DuplicateWithViews(u64),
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
    /// A view dragged from the Views panel onto a layout's row: placed at its own scale in the paper's middle.
    PlaceView(u64, u64),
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
}

impl Curva {
    /// The Layouts panel's contents.
    pub(crate) fn layouts_panel(&mut self, ui: &mut egui::Ui) {
        let chosen = self.frames.layouts_ui.chosen.clone();
        self.doc.set_chosen_sheets(&chosen);
        self.frames.layouts_ui.thumbs.update(ui.ctx(), &self.doc);
        self.new_sheet_window(ui.ctx());
        // Escape clears the chosen sheets, unless a command is running or something is typed for it.
        if ui.input(|input| input.key_pressed(egui::Key::Escape))
            && !self.processor.is_running()
            && self.typed.is_empty()
        {
            self.frames.layouts_ui.chosen.clear();
            self.frames.layouts_ui.anchor = None;
        }
        self.ask_delete_layout(ui);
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
        self.shared_fields(ui);
        if self.doc.layouts().is_empty() {
            ui.label(self.text.render(&Message::new("ui.layouts.none")));
        }
        // A click on the empty space under the rows clears the chosen sheets.
        let rest = ui.allocate_response(
            egui::vec2(ui.available_width(), ui.available_height().max(0.0)),
            egui::Sense::click(),
        );
        if rest.clicked() {
            self.frames.layouts_ui.chosen.clear();
            self.frames.layouts_ui.anchor = None;
        }
        if let Some(asked) = asked {
            self.layouts_asked(asked);
        }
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
                        for orientation in ["Portrait", "Landscape"] {
                            let name = format!("{paper} {orientation}");
                            if ui_kit::menu_item(ui, true, name.clone(), None).clicked() {
                                asked = Some(Asked::NewSheet(name));
                                ui.close();
                            }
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
                let paste = self.frames.layouts_ui.clip.is_some()
                    && tool("layouts.paste", say("ui.layouts.paste"));
                if paste {
                    asked = Some(Asked::Paste);
                }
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
            // The folder's start number, for new layouts in it, and Renumber folder (spec §3).
            let draft_id = ui.scope_id().with(("folder start", name));
            let mut draft = ui
                .data(|d| d.get_temp::<String>(draft_id))
                .unwrap_or_else(|| self.doc.folder_start(name).unwrap_or_default().to_owned());
            ui.horizontal(|ui| {
                ui.label(say("ui.layouts.folder_start"));
                ui.add(egui::TextEdit::singleline(&mut draft).desired_width(80.0));
            });
            if ui.button(say("ui.layouts.set_start")).clicked() {
                let before = self.doc.state().clone();
                self.doc.set_folder_start(name, Some(&draft));
                self.doc.record_change(before);
                ui.close();
            }
            if ui.button(say("ui.layouts.renumber_folder")).clicked() {
                let before = self.doc.state().clone();
                if self.doc.renumber_folder(name) {
                    self.doc.record_change(before);
                }
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(draft_id, draft));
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
        let picked = self.frames.layouts_ui.picked.as_ref() == Some(&row)
            || self.frames.layouts_ui.chosen.contains(&layout.id);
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
        ui_kit::drop_outline::<DraggedView>(ui, &response, response.rect);
        if let Some(dragged) = response.dnd_release_payload::<DraggedView>() {
            asked = Some(Asked::PlaceView(dragged.0, layout.id));
        }
        if response.clicked() {
            // Ctrl toggles this sheet in the chosen set, Shift takes the run from the last one, a plain click picks it alone.
            let (ctrl, shift) = ui.input(|input| (input.modifiers.command, input.modifiers.shift));
            let order = self.doc.panel_order();
            let state = &mut self.frames.layouts_ui;
            let (chosen, anchor) = crate::panels::layout_select::after_click(
                &state.chosen,
                state.anchor,
                &order,
                layout.id,
                ctrl,
                shift,
            );
            state.chosen = chosen;
            state.anchor = anchor;
            state.picked = Some(row);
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
                ("ui.layouts.copy_to_clip", Asked::CopyToClip(id)),
                ("ui.layouts.duplicate", Asked::Duplicate(id)),
                ("ui.layouts.duplicate_views", Asked::DuplicateWithViews(id)),
                ("ui.layouts.print", Asked::Print(Row::Layout(id))),
            ];
            for (key, does) in plain {
                if ui.button(say(key)).clicked() {
                    asked = Some(does);
                }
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
            ui.separator();
            ui.menu_button(say("ui.layouts.paper"), |ui| {
                asked = paper_choices(ui, layout).or(asked.take());
            });
            let [w, h] = layout.size;
            if ui.button(say("ui.layouts.turn")).clicked() {
                asked = Some(Asked::Resize(id, [h, w], layout.unit));
            }
            let hides = self.doc.hides_old_clouds(id);
            if ui_kit::menu_choice(ui, hides, &say("ui.layouts.hide_old_clouds")).clicked() {
                asked = Some(Asked::HideOldClouds(id, !hides));
                ui.close();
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
            Asked::CopyToClip(id) => self.frames.layouts_ui.clip = self.doc.clip_layout(id),
            Asked::Paste => {
                if let Some(clip) = self.frames.layouts_ui.clip.clone() {
                    self.undoable(|doc| {
                        doc.paste_layout(&clip);
                    });
                }
            }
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
            Asked::DuplicateWithViews(id) => {
                self.stop_command();
                let name = match self.doc.layout(id) {
                    Some(layout) if !layout.name.is_empty() => {
                        self.doc.unused_layout_name(&layout.name)
                    }
                    _ => String::new(),
                };
                let mut copy = None;
                self.undoable(|doc| copy = doc.duplicate_sheet_with_views(id, name));
                if let Some(copy) = copy {
                    self.go_to_space(Some(copy));
                }
            }
            Asked::Duplicate(id) => {
                self.stop_command();
                self.go_to_space(Some(id));
                self.processor.submit(&mut self.doc, "DuplicateLayout");
            }
            Asked::Delete(Row::Layout(id)) => {
                if !self.doc.views_on_layout(id).is_empty() {
                    self.frames.layouts_ui.asked_delete = Some(id);
                } else {
                    self.delete_layout(id, false);
                }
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
                // A sheet dragged from the chosen set takes the whole set, in panel order, unless the target is in it.
                let chosen = self.frames.layouts_ui.chosen.clone();
                let moving: Vec<u64> =
                    if chosen.contains(&id) && !before.is_some_and(|b| chosen.contains(&b)) {
                        self.doc
                            .panel_order()
                            .into_iter()
                            .filter(|s| chosen.contains(s))
                            .collect()
                    } else {
                        vec![id]
                    };
                self.undoable(|doc| {
                    doc.place_layouts(&moving, folder.as_deref(), before);
                    // Dragged or inserted sheets take their place in the numbers; typed numbers stay.
                    for id in &moving {
                        doc.renumber_after(*id);
                    }
                });
            }
            asked @ (Asked::Resize(..)
            | Asked::PlaceView(..)
            | Asked::Fold(_)
            | Asked::NewFolder
            | Asked::HideOldClouds(..)) => {
                self.layouts_asked_rest(asked);
            }
        }
    }

    /// The sheet size, view and folder requests of the Layouts panel, from `layouts_asked`.
    fn layouts_asked_rest(&mut self, asked: Asked) {
        match asked {
            Asked::HideOldClouds(id, hide) => {
                self.undoable(|doc| {
                    doc.set_hide_old_clouds(id, hide);
                });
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
            Asked::PlaceView(view, layout) => {
                let name = self
                    .doc
                    .view_by_id(view)
                    .map(|v| v.name.clone())
                    .unwrap_or_default();
                let middle = self
                    .doc
                    .layout(layout)
                    .map(|l| [l.size[0] / 2.0, l.size[1] / 2.0]);
                self.place_view(view, &name, layout, middle);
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
            _ => {}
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
                // A number typed here is kept by renumbering; an empty one clears the number.
                let typed = !number.is_empty()
                    && self.doc.layout(*id).and_then(|l| l.number()).unwrap_or("") != number;
                self.undoable(|doc| {
                    doc.rename_layout(*id, done.name.trim().to_owned());
                    if typed {
                        doc.type_sheet_number(*id, &number);
                    } else {
                        doc.set_layout_text(*id, NUMBER, &number);
                    }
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

/// The sheet fields that can be set on several chosen sheets at once, by their key in the sheet's user text.
const SHARED_FIELDS: [(&str, &str); 3] = [
    ("DrawnBy", "ui.layouts.field.drawn_by"),
    ("CheckedBy", "ui.layouts.field.checked_by"),
    ("Status", "ui.layouts.field.status"),
];

impl Curva {
    /// The fields of the chosen sheets, shown under the rows, and typed in once for all of them. A value that differs
    /// between the chosen sheets shows as `Varies`. Typing is one undo step, made when the box is left.
    fn shared_fields(&mut self, ui: &mut egui::Ui) {
        let chosen = self.frames.layouts_ui.chosen.clone();
        if chosen.is_empty() {
            return;
        }
        ui_kit::section(ui, self.text.render(&Message::new("ui.layouts.shared")));
        // Revision: the command runs on one sheet, so the first chosen sheet is opened and the command asks for its mark and text there. It is not yet applied to every chosen sheet.
        if ui
            .button(self.text.render(&Message::new("ui.layouts.revision")))
            .clicked()
        {
            if let Some(first) = chosen.first().copied() {
                self.stop_command();
                self.go_to_space(Some(first));
                self.processor.submit(&mut self.doc, "Revision");
            }
        }
        for (key, label) in SHARED_FIELDS {
            let shown = self.doc.sheets_field(&chosen, key).unwrap_or_default();
            let mut draft = self
                .frames
                .layouts_ui
                .drafts
                .get(key)
                .cloned()
                .unwrap_or_else(|| shown.clone());
            let edit = ui
                .horizontal(|ui| {
                    ui.label(self.text.render(&Message::new(label)));
                    ui.add(egui::TextEdit::singleline(&mut draft))
                })
                .inner;
            if edit.lost_focus() {
                if draft != shown && draft != "Varies" {
                    let typed = draft.clone();
                    self.undoable(|doc| {
                        doc.set_field_on_sheets(&chosen, key, &typed);
                    });
                }
            } else if !edit.has_focus() {
                draft = shown;
            }
            self.frames.layouts_ui.drafts.insert(key.to_owned(), draft);
        }
    }
}
mod tests;
