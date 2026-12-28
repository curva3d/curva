//! What a row or a menu of the Views panel asked for, done after the list is drawn.

use super::Row;
use crate::*;

pub(super) enum Asked {
    Open(String),
    OpenStandard(StandardView),
    /// The view on screen as a new view.
    Save,
    /// A plan for each level, from one of the plans there are.
    PlanPerLevel,
    /// The view takes what is on screen.
    SetView(String),
    Rename(Row),
    Renamed,
    Duplicate(String),
    DuplicateWithAnnotation(String),
    /// Locks a view, or unlocks a locked one.
    Lock(String),
    /// A view onto a layout, by their names.
    Place(String, String),
    /// A view from one of the model's viewpoints, by its number in their list.
    FromViewpoint(usize),
    NewCloneFolder,
    /// Listed under their levels, or in their folders.
    ByLevel(bool),
    /// By its id, to a scale or none.
    Scale(u64, Option<f64>),
    Delete(String),
    /// A view into a folder.
    MoveTo(String, String),
    Fold(String),
    NewFolder,
    DeleteFolder(String),
}

impl Curva {
    pub(super) fn views_asked(&mut self, asked: Asked) {
        match asked {
            Asked::Open(name) => self.show_view_row(&name),
            Asked::OpenStandard(view) => self.open_view(open_views::Wanted::View(view)),
            Asked::Save => self.save_new_view(),
            Asked::PlanPerLevel => self.processor.submit(&mut self.doc, "FloorPlanPerLevel"),
            Asked::SetView(name) => self.save_view_as(name),
            Asked::Rename(row) => self.rename_view_row(row),
            Asked::Renamed => self.renamed_view_row(),
            Asked::Duplicate(name) => self.duplicate_view_row(&name),
            Asked::DuplicateWithAnnotation(name) => {
                let copy = self.doc.unused_view_name(&name);
                self.run_lines(&["DuplicateViewWithAnnotation", &name, &copy]);
                self.rename_view_row(Row::View(copy));
            }
            Asked::Lock(name) => self.run_lines(&["ToggleViewLock", &name]),
            Asked::Place(view, layout) => self.run_lines(&["PlaceView", &view, &layout]),
            Asked::FromViewpoint(number) => {
                self.run_lines(&["ViewFromViewpoint", &number.to_string()]);
            }
            Asked::NewCloneFolder => self.run_lines(&["NewCloneViewFolder"]),
            Asked::ByLevel(on) => self.frames.views_ui.by_level = on,
            Asked::Scale(id, scale) => {
                self.doc.set_view_scale(id, scale);
            }
            Asked::Delete(name) => self.delete_view_row(&name),
            Asked::MoveTo(name, folder) => {
                if !self.doc.move_view_to_folder(&name, &folder) && self.doc.view_locked(&name) {
                    let locked = self.text.render(&Message::new("error.view_locked"));
                    self.processor.note(locked);
                }
            }
            Asked::Fold(folder) => {
                let shut = &mut self.frames.views_ui.shut;
                if !shut.remove(&folder) {
                    shut.insert(folder);
                }
            }
            Asked::NewFolder => self.new_view_folder(),
            Asked::DeleteFolder(name) => {
                self.doc.remove_view_folder(&name);
            }
        }
    }

    /// Places a view dropped on the open layout there, its middle where it was let go.
    pub(crate) fn view_dropped_on_sheet(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
    ) {
        let Some(sheet) = self.open_layout().filter(|_| self.shows_sheet(pane)) else {
            return;
        };
        ui_kit::drop_outline::<super::DraggedView>(ui, response, response.rect);
        let Some(dragged) = ui_kit::dropped::<super::DraggedView>(response) else {
            return;
        };
        let at = ui.input(|input| input.pointer.latest_pos());
        let layout = self.doc.layout(sheet).map(|layout| layout.name.clone());
        let (Some(at), Some(layout)) = (at, layout) else {
            return;
        };
        let local = at - response.rect.min;
        let screen = [f64::from(local.x), f64::from(local.y)];
        let size = viewports::pane_size(response.rect);
        let pane = &self.panes[pane];
        let point = pane.camera.plane_point(screen, size, &pane.plane);
        let before = self.doc.layout(sheet).map_or(0, |held| held.details.len());
        self.run_lines(&["PlaceView", &dragged.0, &layout]);
        let placed = self.doc.details_on(sheet);
        if let (Some(to), Some((detail, [low, high]))) = (point, placed.get(before)) {
            let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
            let by = [to[0] - middle[0], to[1] - middle[1], 0.0];
            let frame = detail.frame;
            self.undoable(|doc| doc.translate(&[frame], by));
        }
    }

    /// Runs a command with its answers, as if they were typed. What was running is stopped.
    pub(crate) fn run_lines(&mut self, lines: &[&str]) {
        self.stop_command();
        for line in lines {
            self.processor.submit(&mut self.doc, line);
        }
    }

    /// Saves what is on screen under a free name, ready to type over.
    fn save_new_view(&mut self) {
        let shown = open_views::pane_name(&self.text, &self.panes[self.active]);
        let name = self.doc.unused_view_name(&shown);
        self.save_view_as(name.clone());
        self.panes[self.active].named = Some(name.clone());
        self.rename_view_row(Row::View(name));
    }

    fn duplicate_view_row(&mut self, name: &str) {
        let Some(mut copy) = self.doc.saved_view(name).cloned() else {
            return;
        };
        // An id of 0 gives the copy one of its own.
        copy.id = 0;
        copy.locked = false;
        copy.name = self.doc.unused_view_name(name);
        let row = Row::View(copy.name.clone());
        self.doc.save_view(copy);
        self.rename_view_row(row);
    }

    /// Deletes a view; the viewports that showed it stay as they are, under their own names.
    fn delete_view_row(&mut self, name: &str) {
        self.doc.delete_view(name);
        for pane in self.every_pane() {
            if pane.named.as_deref() == Some(name) {
                pane.named = None;
            }
        }
    }

    /// A click on a row: goes to the tab that shows the view, or opens one on it.
    fn show_view_row(&mut self, name: &str) {
        let Some(view) = self.doc.saved_view(name) else {
            return;
        };
        let kind = StandardView::from_key(&view.kind).unwrap_or(StandardView::Perspective);
        if !self.go_to_named(name) {
            self.open_beside(kind);
            self.restore_view(name);
            self.panes[self.active].settled = self.panes[self.active].camera;
        }
    }

    fn new_view_folder(&mut self) {
        let word = self.text.render(&Message::new("ui.layouts.folder"));
        let names = std::iter::once(word.clone()).chain((2..).map(|n| format!("{word} {n}")));
        for name in names {
            if self.doc.add_view_folder(&name) {
                self.rename_view_row(Row::Folder(name));
                return;
            }
        }
    }

    /// Starts renaming `row` in place, with its folder open.
    fn rename_view_row(&mut self, row: Row) {
        let (Row::View(name) | Row::Folder(name)) = &row;
        let name = name.clone();
        if let (Row::View(_), Some(view)) = (&row, self.doc.saved_view(&name)) {
            self.frames.views_ui.shut.remove(&view.listed_folder());
        }
        self.frames.views_ui.renaming = Some((row, name, false));
    }

    /// Gives the row being renamed what was typed. A name that is taken or empty is left.
    fn renamed_view_row(&mut self) {
        let Some((row, name, _)) = self.frames.views_ui.renaming.take() else {
            return;
        };
        let name = name.trim();
        match row {
            Row::View(old) | Row::Folder(old) if name.is_empty() || name == old => {}
            Row::View(old) => {
                if self.doc.rename_view(&old, name) {
                    // The viewports that show it follow.
                    for pane in self.every_pane() {
                        if pane.named.as_deref() == Some(old.as_str()) {
                            pane.named = Some(name.to_owned());
                        }
                    }
                } else {
                    let taken = Message::with("error.view_name_taken", vec![name.to_owned()]);
                    let taken = self.text.render(&taken);
                    self.processor.note(taken);
                }
            }
            Row::Folder(old) => {
                self.doc.rename_view_folder(&old, name);
            }
        }
    }
}
