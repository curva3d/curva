//! The Layouts panel (spec `layouts-and-views-panels.md` §3, #874): one list of the model's
//! layouts, in the user's folders, each with its sheet number, name and paper. A click picks one, a
//! double-click opens it, dragging puts it elsewhere in the order (which the sheet index and Print
//! use) or in a folder, and a right-click has the rest.

use super::layer_tools::name_matches;
use crate::*;
use curva_document::LayoutClip;
use curva_document::layout_folders::NUMBER;
use curva_document::layouts::{Layout, PAPER_SIZES, PaperUnit};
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
    /// What the search box holds.
    search: String,
    /// The row picked, which the toolbar acts on.
    picked: Option<Row>,
    /// The row being renamed.
    renaming: Option<Renaming>,
    /// The folders folded shut.
    shut: BTreeSet<String>,
    /// The layout whose delete is waiting for an answer (spec §3: Delete asks once).
    asked_delete: Option<u64>,
    /// Whether a new sheet from a standard size leaves its title block out: the last choice made.
    pub(crate) no_title_block: bool,
    /// The New layout window: open, and its last choices, the paper (an index into the papers)
    /// and whether landscape.
    new_sheet_open: bool,
    new_paper: Option<usize>,
    new_landscape: bool,
    /// The sheet on the clipboard, copied out of the model so it outlives the sheet.
    clip: Option<LayoutClip>,
}

/// A row being renamed: its number and name so far, and whether its name was given the keyboard.
struct Renaming {
    row: Row,
    number: String,
    name: String,
    begun: bool,
}

/// A layout dragged by its row.
struct Dragged(u64);

/// What a row asks for, done after the list is drawn.
enum Asked {
    Open(Option<u64>),
    Copy(u64),
    Delete(Row),
    /// The row's layouts, ticked in the Print panel.
    Print(Row),
    Rename(Row),
    Renamed,
    /// Into a folder or none, before another layout or last.
    Place(u64, Option<String>, Option<u64>),
    Resize(u64, [f64; 2], PaperUnit),
    Fold(String),
    /// A copy of a layout: its details left out, or with their views copied too.
    Duplicate(u64, bool),
    /// A layout copied to the clipboard.
    CopyToClip(u64),
    /// The clipboard's layout pasted in as a new sheet.
    Paste,
    NewFolder,
}

impl Curva {
    /// The Layouts panel's contents.
    pub(crate) fn layouts_panel(&mut self, ui: &mut egui::Ui) {
        self.update_thumbnails(ui);
        let mut asked = self.layouts_toolbar(ui);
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
        self.ask_delete_layout(ui);
        if let Some(asked) = asked {
            self.layouts_asked(asked);
        }
    }

    /// New layout, New folder, Copy, Print and Delete, then the search box.
    fn layouts_toolbar(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        self.new_sheet_window(ui.ctx());
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let picked = self.frames.layouts_ui.picked.clone();
        let (mut asked, mut new_layout) = (None, false);
        let mut from_template: Option<u64> = None;
        let mut place_index = false;
        ui.horizontal(|ui| {
            ui_kit::with_gap(ui, ui_kit::TIGHT_GAP, |ui| {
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
                let template = self.template_menu(ui);
                if template.is_some() {
                    from_template = template;
                }
                let clip_held = self.frames.layouts_ui.clip.is_some();
                if clip_held && ui.button(say("ui.layouts.paste")).clicked() {
                    asked = Some(Asked::Paste);
                }
                let on_sheet = self.open_layout().is_some();
                let index = egui::Button::new(say("ui.layouts.sheet_index"));
                if ui.add_enabled(on_sheet, index).clicked() {
                    place_index = true;
                }
            });
        });
        let hint = say("ui.layer.search");
        ui.add(
            egui::TextEdit::singleline(&mut self.frames.layouts_ui.search)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );
        if new_layout {
            self.frames.layouts_ui.new_sheet_open = true;
        }
        if let Some(template) = from_template {
            self.new_sheet_from_template(template);
        }
        if place_index {
            self.undoable(|doc| {
                curva_commands::commands::place_sheet_index(doc);
            });
        }
        asked
    }

    /// A new sheet from a title block template, named after it ("A1 template 2" and so on when
    /// the name is taken), as one undo step.
    fn new_sheet_from_template(&mut self, template: u64) {
        let Some(base) = self.doc.layout(template).map(|t| t.name.clone()) else {
            return;
        };
        let name = (1..=1000)
            .map(|number| {
                if number == 1 {
                    base.clone()
                } else {
                    format!("{base} {number}")
                }
            })
            .find(|name| !self.doc.layouts().iter().any(|l| &l.name == name))
            .unwrap_or(base);
        self.undoable(|doc| {
            doc.new_layout_from_template(template, name);
        });
    }

    /// The New layout menu: the model's templates, the title block choice, and the standard sizes.
    /// Returns the template and the standard size picked, if any.
    fn template_menu(&self, ui: &mut egui::Ui) -> Option<u64> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let templates: Vec<(u64, String)> = self
            .doc
            .templates()
            .iter()
            .map(|template| (template.id, template.name.clone()))
            .collect();
        let mut picked = None;
        ui.menu_button(say("ui.layout.from_template"), |ui| {
            for (id, name) in &templates {
                if ui.button(name.as_str()).clicked() {
                    picked = Some(*id);
                    ui.close();
                }
            }
        });
        picked
    }

    /// The New layout window: a paper, its orientation and the title block together. Enter or
    /// Create makes the sheet; the choices stay for the next one.
    fn new_sheet_window(&mut self, ctx: &egui::Context) {
        if !self.frames.layouts_ui.new_sheet_open {
            return;
        }
        const PAPERS: [&str; 5] = ["A0", "A1", "A2", "A3", "A4"];
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let (title, portrait, landscape, block, create, cancel) = (
            say("ui.layout.new"),
            say("ui.layout.portrait"),
            say("ui.layout.landscape"),
            say("ui.layout.title_block"),
            say("ui.layout.create"),
            say("ui.layout.cancel"),
        );
        let mut with_block = !self.frames.layouts_ui.no_title_block;
        let mut open = true;
        let (mut make, mut close) = (false, false);
        let ui_state = &mut self.frames.layouts_ui;
        let paper = ui_state.new_paper.unwrap_or(3).min(PAPERS.len() - 1);
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ComboBox::from_id_salt("new sheet paper")
                    .selected_text(PAPERS[paper])
                    .show_ui(ui, |ui| {
                        for (index, name) in PAPERS.iter().enumerate() {
                            if ui.selectable_label(index == paper, *name).clicked() {
                                ui_state.new_paper = Some(index);
                            }
                        }
                    });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut ui_state.new_landscape, false, portrait);
                    ui.radio_value(&mut ui_state.new_landscape, true, landscape);
                });
                ui.checkbox(&mut with_block, block);
                ui.horizontal(|ui| {
                    make = ui.button(create).clicked();
                    close = ui.button(cancel).clicked();
                });
                if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    make = true;
                }
            });
        ui_state.no_title_block = !with_block;
        if !open || close {
            ui_state.new_sheet_open = false;
        }
        if make {
            ui_state.new_sheet_open = false;
            let landscape = ui_state.new_landscape;
            let base = curva_document::templates::standard_templates()
                .into_iter()
                .find(|t| t.paper == PAPERS[paper] && !t.landscape);
            if let Some(base) = base {
                let template = curva_document::templates::StandardTemplate { landscape, ..base };
                self.new_sheet_from_standard(template, with_block);
            }
        }
    }

    /// A new sheet of one of Curva's standard sizes, named after its paper ("A1", then "A1 2" and so
    /// on while taken), as one undo step.
    fn new_sheet_from_standard(
        &mut self,
        template: curva_document::templates::StandardTemplate,
        with_block: bool,
    ) {
        let paper = template.paper;
        let name = (1..=1000)
            .map(|number| {
                if number == 1 {
                    paper.to_owned()
                } else {
                    format!("{paper} {number}")
                }
            })
            .find(|name| !self.doc.layouts().iter().any(|l| &l.name == name))
            .unwrap_or_else(|| paper.to_owned());
        self.undoable(|doc| {
            curva_commands::commands::new_standard_sheet(doc, template, name, with_block);
        });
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
        if let Some(dragged) = ui_kit::dropped::<Dragged>(&row) {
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
            if ui_kit::tree_arrow(ui, ARROW, ui_kit::ROW, shut, true).clicked() {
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
        if let Some(dragged) = ui_kit::dropped::<Dragged>(&response) {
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
                .unwrap_or_else(|| {
                    self.doc
                        .folder_start(name)
                        .map_or_else(|| self.doc.suggested_folder_start(), str::to_owned)
                });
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
            if delete
                .on_hover_text(say("ui.layouts.folder_keeps"))
                .clicked()
            {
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
        let number = layout
            .number()
            .map_or_else(|| (index + 1).to_string(), str::to_owned);
        let indent = if layout.folder().is_some() {
            ARROW
        } else {
            0.0
        };
        let mut asked = None;
        let picked = self.frames.layouts_ui.picked.as_ref() == Some(&row);
        let open = self.open_layout() == Some(layout.id);
        let response = ui_kit::list_row(ui, picked, open, |ui| {
            ui_kit::tight(ui);
            ui.add_space(indent);
            let grip = ui.scope_id().with(("layout grip", layout.id));
            ui.dnd_drag_source(grip, Dragged(layout.id), |ui| {
                ui_kit::drag_grip(ui, GRIP, ui_kit::ROW)
            })
            .inner
            .on_hover_cursor(egui::CursorIcon::Grab);
            if let Some(done) = self.rename_fields(ui, &row) {
                asked = done.then_some(Asked::Renamed);
                return;
            }
            self.frames
                .thumbnails
                .show(ui, crate::thumbnails::Thumb::Sheet(layout.id));
            ui_kit::row_words(ui, ui_kit::quiet(number));
            ui.add_space(ui_kit::TIGHT_GAP);
            ui_kit::row_words(ui, title);
            ui_kit::row_end(ui, ui_kit::quiet(paper_words(layout)));
        });
        ui_kit::drop_outline::<Dragged>(ui, &response, response.rect);
        if let Some(dragged) = ui_kit::dropped::<Dragged>(&response) {
            let folder = layout.folder().map(str::to_owned);
            asked = Some(Asked::Place(dragged.0, folder, Some(layout.id)));
        }
        // A view dragged from the Views panel onto this sheet's row is placed on it.
        ui_kit::drop_outline::<crate::panels::views::ViewDrag>(ui, &response, response.rect);
        if let Some(drag) = ui_kit::dropped::<crate::panels::views::ViewDrag>(&response) {
            self.place_view_on_row(layout.id, drag.name());
        }
        if response.clicked() {
            self.frames.layouts_ui.picked = Some(row);
        }
        if response.double_clicked() {
            asked = Some(Asked::Open(Some(layout.id)));
        }
        self.layout_menu(&response, layout).or(asked)
    }

    /// The fields of the row being renamed: a layout's number and name, or a folder's name.
    /// `None` for any other row; else whether the typing is done.
    fn rename_fields(&mut self, ui: &mut egui::Ui, row: &Row) -> Option<bool> {
        let renaming = self.frames.layouts_ui.renaming.as_mut();
        let renaming = renaming.filter(|renaming| renaming.row == *row)?;
        let hint = self.text.render(&Message::new("ui.layouts.number"));
        let mut fields = Vec::new();
        if matches!(row, Row::Layout(_)) {
            let field = egui::TextEdit::singleline(&mut renaming.number).hint_text(hint);
            fields.push(ui.add(field.desired_width(NUMBER_WIDTH)));
        }
        let room = ui.available_width();
        let field = egui::TextEdit::singleline(&mut renaming.name).desired_width(room);
        let field = ui.add(field);
        if !std::mem::replace(&mut renaming.begun, true) {
            field.request_focus();
            return Some(false);
        }
        fields.push(field);
        let left = fields.iter().any(egui::Response::lost_focus);
        Some(left && !fields.iter().any(egui::Response::has_focus))
    }

    /// The question a layout's delete asks once, naming the views it held (spec §3). Delete is the
    /// first choice; Keep is the last, so Escape or a click outside keeps the layout.
    fn ask_delete_layout(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.frames.layouts_ui.asked_delete else {
            return;
        };
        let Some(sheet) = self.doc.layout(id) else {
            self.frames.layouts_ui.asked_delete = None;
            return;
        };
        let name = sheet.name.clone();
        let views: Vec<String> = sheet
            .details
            .iter()
            .filter_map(|detail| self.doc.detail_view(detail.frame))
            .map(|view| view.name.clone())
            .collect();
        let text = if views.is_empty() {
            self.text
                .render(&Message::with("ui.layouts.delete_ask", vec![name]))
        } else {
            self.text.render(&Message::with(
                "ui.layouts.delete_views",
                vec![name, views.join(", ")],
            ))
        };
        let title = self.text.render(&Message::new("ui.layouts.delete_title"));
        let delete = self.text.render(&Message::new("ui.layouts.delete_yes"));
        let keep = self.text.render(&Message::new("ui.layouts.keep"));
        let choices = [ui_kit::other_choice(delete), ui_kit::main_choice(keep)];
        let ctx = ui.ctx().clone();
        match ui_kit::dialog(&ctx, "layout delete", &title, &choices, |ui| {
            ui.label(text);
        }) {
            Some(0) => {
                self.frames.layouts_ui.asked_delete = None;
                if self.open_layout() == Some(id) {
                    self.go_to_space(None);
                }
                self.undoable(|doc| doc.delete_layout(id));
            }
            Some(_) => self.frames.layouts_ui.asked_delete = None,
            None => {}
        }
    }

    /// The menu on a layout's row: open, rename, copy, paper, turn, folder, delete.
    fn layout_menu(&self, response: &egui::Response, layout: &Layout) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let id = layout.id;
        let mut asked = None;
        response.context_menu(|ui| {
            let plain = [
                ("ui.layouts.open", Asked::Open(Some(id))),
                ("ui.layouts.rename", Asked::Rename(Row::Layout(id))),
                ("ui.layouts.copy", Asked::Copy(id)),
                ("ui.layouts.copy_to_clip", Asked::CopyToClip(id)),
                ("ui.layouts.duplicate", Asked::Duplicate(id, false)),
                ("ui.layouts.duplicate_views", Asked::Duplicate(id, true)),
                ("ui.layouts.print", Asked::Print(Row::Layout(id))),
            ];
            for (key, does) in plain {
                if ui.button(say(key)).clicked() {
                    asked = Some(does);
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
            Asked::Delete(Row::Layout(id)) => self.frames.layouts_ui.asked_delete = Some(id),
            Asked::CopyToClip(id) => self.frames.layouts_ui.clip = self.doc.clip_layout(id),
            Asked::Paste => {
                if let Some(clip) = self.frames.layouts_ui.clip.clone() {
                    self.undoable(|doc| {
                        doc.paste_layout(&clip);
                    });
                }
            }
            Asked::Duplicate(id, with_views) => {
                let name = self
                    .doc
                    .layout(id)
                    .map_or_else(|| "Copy".to_owned(), |sheet| format!("{} copy", sheet.name));
                self.undoable(|doc| {
                    if with_views {
                        doc.duplicate_sheet_with_views(id, name);
                    } else {
                        doc.duplicate_sheet(id, name);
                    }
                });
            }
            Asked::Delete(Row::Folder(name)) => {
                self.undoable(|doc| doc.delete_layout_folder(&name));
            }
            Asked::Print(row) => {
                self.print_panel.choose(layouts_of(&self.doc, &row));
                self.open_piece(crate::layout::Piece::Print);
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

    fn stop_command(&mut self) {
        if self.processor.is_running() {
            self.processor.cancel(&mut self.doc);
        }
    }

    /// Starts renaming `row` in place.
    fn rename_row(&mut self, row: Row) {
        let (number, name) = match &row {
            Row::Layout(id) => self.doc.layout(*id).map_or_else(Default::default, |l| {
                (l.number().unwrap_or_default().to_owned(), l.name.clone())
            }),
            Row::Folder(name) => (String::new(), name.clone()),
        };
        self.frames.layouts_ui.picked = Some(row.clone());
        self.frames.layouts_ui.renaming = Some(Renaming {
            row,
            number,
            name,
            begun: false,
        });
    }

    /// Gives the row being renamed what was typed.
    fn renamed_row(&mut self) {
        let Some(done) = self.frames.layouts_ui.renaming.take() else {
            return;
        };
        match done.row {
            Row::Layout(id) => {
                let number = done.number.trim().to_owned();
                if let Some(other) = self
                    .doc
                    .layout_with_number(&number, id)
                    .map(|l| l.name.clone())
                {
                    let said = self.text.render(&Message::with(
                        "error.layout.number_taken",
                        vec![number, other],
                    ));
                    self.processor.note(said);
                    return;
                }
                self.undoable(|doc| {
                    // A sheet needs a name: a blank one keeps the old name.
                    if !done.name.trim().is_empty() {
                        doc.rename_layout(id, done.name.trim().to_owned());
                    }
                    doc.set_layout_text(id, NUMBER, &number);
                });
            }
            Row::Folder(old) => {
                let mut renamed = false;
                self.undoable(|doc| renamed = doc.rename_layout_folder(&old, &done.name));
                if renamed {
                    let name = done.name.trim().to_owned();
                    if self.frames.layouts_ui.shut.remove(&old) {
                        self.frames.layouts_ui.shut.insert(name.clone());
                    }
                    self.frames.layouts_ui.picked = Some(Row::Folder(name));
                }
            }
        }
    }
}

/// Room for a row's arrow, its drag grip, and the number being typed.
const ARROW: f32 = 14.0;
const GRIP: f32 = 12.0;
const NUMBER_WIDTH: f32 = 52.0;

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
