//! The Layouts panel (spec `layouts-and-views-panels.md` §3, #874): one list of the model's
//! layouts, in the user's folders, each with its sheet number, name and paper, and the views on it
//! folded under it (plan `ui-frame.md` §7e). A click opens one, dragging puts it elsewhere in the
//! order (which the sheet index and Print use) or in a folder, and a right-click has the rest. A
//! view dropped on one from the Views panel goes in its first free space. Copies, templates and the
//! question before one is deleted are in `making`.

mod making;

use super::layer_tools::name_matches;
use super::views::{Kind, ViewDrag};
use crate::icons::panels as icon;
use crate::*;
use curva_document::LayoutClip;
use curva_document::layout_folders::NUMBER;
use curva_document::layouts::{Detail, Layout, PAPER_SIZES, PaperUnit};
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
    /// The row being renamed.
    renaming: Option<Renaming>,
    /// The folders folded shut, and the layouts whose views show.
    shut: BTreeSet<String>,
    unfolded: BTreeSet<u64>,
    /// The layout on the clipboard, copied out of the model so that it outlives the layout.
    clip: Option<LayoutClip>,
    /// The layout asked about before it is deleted.
    deleting: Option<u64>,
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
    New,
    /// A new one made from a template.
    FromTemplate(u64),
    /// Onto the clipboard, and from there as a new layout.
    Copy(u64),
    Paste,
    Open(u64),
    /// The sheet with the detail in this frame chosen.
    OpenDetail(u64, u64),
    /// The view a detail shows, by its name.
    OpenView(String),
    /// The detail in this frame, off its sheet. Its view stays.
    TakeOff(u64),
    /// A copy without its views, or with a copy of each.
    Duplicate(u64, bool),
    /// A view dropped on a layout's row.
    PlaceView(String, u64),
    Delete(Row),
    /// The row's layouts, ticked in the Print panel.
    Print(Row),
    Rename(Row),
    Renamed,
    /// Into a folder or none, before another layout or last.
    Place(u64, Option<String>, Option<u64>),
    Resize(u64, [f64; 2], PaperUnit),
    Fold(String),
    Unfold(u64),
    NewFolder,
}

impl Curva {
    /// Gives a layout another size of paper; the open sheet is framed again at it.
    pub(super) fn resize_sheet(&mut self, id: u64, size: [f64; 2], unit: PaperUnit) {
        self.undoable(|doc| doc.resize_layout(id, size, unit));
        if self.open_layout() == Some(id) {
            self.go_to_space(None);
            self.follow_space();
            self.doc.set_space(Some(id));
        }
    }

    /// The Layouts panel's contents.
    pub(crate) fn layouts_panel(&mut self, ui: &mut egui::Ui) {
        let mut asked = self.layouts_head(ui);
        ui_kit::scroll(ui, ui_kit::Scroll::Down, |ui| {
            ui_kit::with_gap(ui, 0.0, |ui| {
                asked = self.layout_rows(ui).or(asked.take());
            });
            if self.doc.layouts().is_empty() {
                ui.label(self.text.render(&Message::new("ui.layouts.none")));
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
        let mut asked = None;
        let mut search = std::mem::take(&mut self.frames.layouts_ui.search);
        ui_kit::search_with_plus(
            ui,
            &mut search,
            &hint,
            &name,
            || about,
            |ui| {
                for (key, does) in [
                    ("ui.layout.new", Asked::New),
                    ("ui.layouts.new_folder", Asked::NewFolder),
                ] {
                    if ui_kit::menu_item(ui, true, say(key), None).clicked() {
                        asked = Some(does);
                    }
                }
                asked = self.templates_and_paste(ui).or(asked.take());
            },
        );
        self.frames.layouts_ui.search = search;
        asked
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
        let drawn = (icon::folder as icon::PanelIcon, name, &*count.to_string());
        let shown = ui_kit::folder_row(ui, drawn, (false, shut), |ui| {
            let typing = self.rename_fields(ui, &row);
            if typing == Some(true) {
                asked = Some(Asked::Renamed);
            }
            typing.is_some()
        });
        let response = shown.row;
        ui_kit::drop_outline::<Dragged>(ui, &response, response.rect);
        if let Some(dragged) = ui_kit::dropped::<Dragged>(&response) {
            asked = Some(Asked::Place(dragged.0, Some(name.to_owned()), None));
        }
        if shown.turned || response.clicked() {
            asked = Some(Asked::Fold(name.to_owned()));
        }
        let say = |key: &'static str| self.text.render(&Message::new(key));
        response.context_menu(|ui| {
            for (key, does) in [
                ("ui.layouts.rename", Asked::Rename(row.clone())),
                ("ui.layouts.print", Asked::Print(row.clone())),
                ("ui.layouts.new_folder", Asked::NewFolder),
            ] {
                if ui_kit::menu_item(ui, true, say(key), None).clicked() {
                    asked = Some(does);
                }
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

    /// A layout's row: its arrow, number, name and paper, then the views on it when they are
    /// unfolded. Another layout dropped on it goes before it, and a view goes on it.
    fn layout_row(&mut self, ui: &mut egui::Ui, layout: &Layout, index: usize) -> Option<Asked> {
        let row = Row::Layout(layout.id);
        let title = sheets::layout_title(&self.text, layout, index);
        // A template is no sheet, so it has no number and does not count.
        let template = layout.is_template();
        let number = match layout.number() {
            _ if template => String::new(),
            Some(number) => number.to_owned(),
            None => {
                let before = self.doc.layouts().iter().take(index + 1);
                before.filter(|l| !l.is_template()).count().to_string()
            }
        };
        let depth = f32::from(u8::from(layout.folder().is_some()));
        let details = self.doc.details_on(layout.id);
        let shut = !self.frames.layouts_ui.unfolded.contains(&layout.id);
        let mut asked = None;
        let chosen = matches!(self.doc.selection()[..], [frame]
            if details.iter().any(|(detail, _)| detail.frame == frame));
        let open = self.open_layout() == Some(layout.id) && !chosen;
        let response = ui_kit::list_row(ui, open, false, |ui| {
            ui_kit::tight(ui);
            ui_kit::tree_indent(ui, depth);
            let any = !details.is_empty();
            if ui_kit::tree_arrow(ui, ui_kit::SHEET_ARROW, ui_kit::ROW, shut, any).clicked() && any
            {
                asked = Some(Asked::Unfold(layout.id));
            }
            if let Some(done) = self.rename_fields(ui, &row) {
                asked = done.then_some(Asked::Renamed);
                return;
            }
            let paper = |ui: &mut egui::Ui| {
                if template {
                    let word = self.text.render(&Message::new("ui.layouts.template"));
                    ui_kit::row_words(ui, ui_kit::quiet(word));
                    ui.add_space(ui_kit::TIGHT_GAP);
                }
                ui_kit::row_words(ui, ui_kit::quiet(paper_words(layout)));
            };
            ui_kit::row_marks(ui, paper, |ui| {
                if !number.is_empty() {
                    ui_kit::row_words(ui, ui_kit::quiet(number));
                    ui.add_space(ui_kit::TIGHT_GAP);
                }
                ui_kit::row_words(ui, title.as_str());
            });
        });
        ui_checks::note_spot(ui.ctx(), ("layout", &title), response.rect);
        let response = response.interact(egui::Sense::click_and_drag());
        response.dnd_set_drag_payload(Dragged(layout.id));
        if response.dragged() {
            ui_kit::carried(ui.ctx(), &title);
        }
        ui_kit::drop_outline::<Dragged>(ui, &response, response.rect);
        ui_kit::drop_outline::<ViewDrag>(ui, &response, response.rect);
        if let Some(dragged) = ui_kit::dropped::<Dragged>(&response) {
            let folder = layout.folder().map(str::to_owned);
            asked = Some(Asked::Place(dragged.0, folder, Some(layout.id)));
        }
        if let Some(view) = ui_kit::dropped::<ViewDrag>(&response) {
            asked = Some(Asked::PlaceView(view.name().to_owned(), layout.id));
        }
        if response.clicked() && asked.is_none() {
            asked = Some(Asked::Open(layout.id));
        }
        asked = self.layout_menu(&response, layout).or(asked);
        if !shut {
            for (detail, _) in &details {
                asked = self
                    .detail_row(ui, layout.id, detail, depth + 1.0)
                    .or(asked);
            }
        }
        asked
    }

    /// The row of a view on a layout, by the detail that shows it, with its scale.
    fn detail_row(
        &self,
        ui: &mut egui::Ui,
        layout: u64,
        detail: &Detail,
        depth: f32,
    ) -> Option<Asked> {
        let view = self.doc.detail_view(detail.frame);
        // One that shows its own camera is called after the side it looks from.
        let side = || {
            let side = StandardView::from_key(&detail.projection);
            side.map_or_else(
                || detail.projection.clone(),
                |side| self.text.render(&Message::new(view_label(side))),
            )
        };
        let name = view.map_or_else(side, |view| view.name.clone());
        let kind = Kind::of(view.map_or(&detail.projection, |view| &view.kind));
        let on =
            self.doc.selection() == [detail.frame] || self.inside_detail() == Some(detail.frame);
        let response = ui_kit::list_row(ui, on, false, |ui| {
            ui_kit::tight(ui);
            ui_kit::tree_indent(ui, depth);
            ui_kit::tree_icon(ui, kind.icon());
            let scale = detail.scale.map(curva_document::layouts::scale_text);
            ui_kit::row_marks(
                ui,
                |ui| ui_kit::row_words(ui, ui_kit::quiet(scale.unwrap_or_default())),
                |ui| ui_kit::row_words(ui, name.as_str()),
            );
        });
        ui_checks::note_spot(ui.ctx(), ("detail", &name), response.rect);
        let mut asked = response
            .clicked()
            .then_some(Asked::OpenDetail(layout, detail.frame));
        response.context_menu(|ui| {
            let word = self.text.render(&Message::new("ui.layouts.open_view"));
            if ui_kit::menu_item(ui, view.is_some(), word, None).clicked() {
                asked = Some(Asked::OpenView(name.clone()));
            }
            let sheet = vec![self.sheet_number(layout)];
            let word = self
                .text
                .render(&Message::with("ui.layouts.take_off", sheet));
            if ui_kit::menu_item(ui, true, word, None).clicked() {
                asked = Some(Asked::TakeOff(detail.frame));
            }
        });
        asked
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
        let new = !renaming.begun;
        let room = ui.available_width();
        let typed = (&mut renaming.name, &mut renaming.begun);
        let field = ui_kit::rename_field(ui, typed, room);
        if new {
            return Some(false);
        }
        fields.push(field);
        let left = fields.iter().any(egui::Response::lost_focus);
        Some(left && !fields.iter().any(egui::Response::has_focus))
    }

    /// The menu on a layout's row.
    fn layout_menu(&self, response: &egui::Response, layout: &Layout) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let id = layout.id;
        let mut asked = None;
        response.context_menu(|ui| {
            let plain = [
                ("ui.layouts.open", Asked::Open(id)),
                ("ui.layouts.rename", Asked::Rename(Row::Layout(id))),
                ("ui.layouts.duplicate", Asked::Duplicate(id, false)),
                ("ui.layouts.duplicate_views", Asked::Duplicate(id, true)),
                ("ui.layouts.copy_to_clip", Asked::Copy(id)),
                ("ui.layouts.print", Asked::Print(Row::Layout(id))),
            ];
            for (key, does) in plain {
                if ui_kit::menu_item(ui, true, say(key), None).clicked() {
                    asked = Some(does);
                }
            }
            ui.separator();
            ui_kit::menu_more(ui, say("ui.layouts.paper"), |ui| {
                asked = paper_choices(ui, layout).or(asked.take());
            });
            let [w, h] = layout.size;
            if ui_kit::menu_item(ui, true, say("ui.layouts.turn"), None).clicked() {
                asked = Some(Asked::Resize(id, [h, w], layout.unit));
            }
            ui_kit::menu_more(ui, say("ui.layouts.folder"), |ui| {
                if ui_kit::menu_choice(ui, layout.folder().is_none(), &say("ui.layouts.no_folder"))
                    .clicked()
                {
                    asked = Some(Asked::Place(id, None, None));
                }
                for folder in self.doc.layout_folders() {
                    if ui_kit::menu_choice(ui, layout.folder() == Some(&folder), &folder).clicked()
                    {
                        asked = Some(Asked::Place(id, Some(folder), None));
                    }
                }
            });
            ui.separator();
            if ui_kit::menu_item(ui, true, say("ui.layer.delete"), None).clicked() {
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
            Asked::New => self.run_from_button("Layout"),
            Asked::FromTemplate(template) => self.new_from_template(template),
            Asked::Copy(id) => self.frames.layouts_ui.clip = self.doc.clip_layout(id),
            Asked::Paste => self.paste_layout(),
            Asked::Open(id) => self.open_view(open_views::Wanted::Sheet(id)),
            Asked::OpenDetail(id, frame) => {
                self.open_view(open_views::Wanted::Sheet(id));
                self.doc.select(&[frame]);
            }
            Asked::OpenView(name) => self.show_view_row(&name),
            Asked::TakeOff(frame) => self.undoable(|doc| doc.take_detail_off(frame)),
            Asked::PlaceView(name, id) => {
                self.place_view_on_row(id, &name);
                self.frames.layouts_ui.unfolded.insert(id);
            }
            Asked::Duplicate(id, views) => self.duplicate_layout(id, views),
            Asked::Delete(Row::Layout(id)) => self.frames.layouts_ui.deleting = Some(id),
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
            Asked::Resize(id, size, unit) => self.resize_sheet(id, size, unit),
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
        let (number, name) = match &row {
            Row::Layout(id) => self.doc.layout(*id).map_or_else(Default::default, |l| {
                (l.number().unwrap_or_default().to_owned(), l.name.clone())
            }),
            Row::Folder(name) => (String::new(), name.clone()),
        };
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
            Row::Layout(id) => self.undoable(|doc| {
                doc.rename_layout(id, done.name);
                doc.set_layout_text(id, NUMBER, done.number.trim());
            }),
            Row::Folder(old) => {
                let mut renamed = false;
                self.undoable(|doc| renamed = doc.rename_layout_folder(&old, &done.name));
                if renamed {
                    let name = done.name.trim().to_owned();
                    if self.frames.layouts_ui.shut.remove(&old) {
                        self.frames.layouts_ui.shut.insert(name);
                    }
                }
            }
        }
    }
}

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

/// A layout's paper in short: `A3`, or its size.
pub(super) fn paper_words(layout: &Layout) -> String {
    let [w, h] = layout.size;
    layout.paper_name().map_or_else(
        || format!("{w} × {h} {}", layout.unit.symbol()),
        str::to_owned,
    )
}

/// A sheet of `size` with its long side across, or up.
pub(super) fn lying([w, h]: [f64; 2], landscape: bool) -> [f64; 2] {
    if landscape {
        [w.max(h), w.min(h)]
    } else {
        [w.min(h), w.max(h)]
    }
}

/// Paper sizes to choose from, keeping the way the sheet lies.
fn paper_choices(ui: &mut egui::Ui, layout: &Layout) -> Option<Asked> {
    let landscape = layout.size[0] > layout.size[1];
    let mut asked = None;
    for paper in PAPER_SIZES {
        if ui_kit::menu_choice(ui, layout.paper_name() == Some(paper.name), paper.name).clicked() {
            let size = lying(paper.size, landscape);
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
