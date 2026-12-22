//! What a row or a menu of the Views panel asked for, done after the list is drawn.

use super::{Kind, Row};
use crate::*;
use curva_document::Grouping;
use curva_document::view_positions::ViewPosition;

pub(super) enum Asked {
    Open(String),
    /// What the views are listed by.
    GroupBy(Grouping),
    OpenStandard(StandardView),
    OpenSheet(u64),
    /// To a viewpoint, by its view's id and its name.
    GoTo(u64, String),
    /// The view on screen as a new view.
    Save,
    /// What is on screen as a viewpoint of the view on screen, or of one that is opened first.
    SavePoint,
    SavePointIn(String),
    SetPoint(u64, String),
    DeletePoint(u64, String),
    /// The view takes what is on screen.
    SetView(String),
    Rename(Row),
    Renamed,
    /// Whether with the annotation drawn in it.
    Duplicate(String, bool),
    Lock(String, bool),
    Scale(String, f64),
    Delete(String),
    /// Into a folder of the user's, or back with those of its kind.
    MoveTo(String, Option<String>),
    /// A folder's own key.
    Fold(String),
    /// A view's viewpoints, by its id.
    Unfold(u64),
    NewFolder,
    DeleteFolder(String),
    /// A clone folder's dialog: for a new one, or one there is.
    SetUpClones(Option<String>),
    OpenSetUp(String),
    PlaceEach(String),
    Place(String, u64),
}

impl Curva {
    /// Says a line in the command line's history.
    pub(super) fn say_done(&mut self, key: &'static str, words: Vec<String>) {
        let said = self.text.render(&Message::with(key, words));
        self.processor.note(said);
    }

    pub(super) fn views_asked(&mut self, asked: Asked) {
        match asked {
            Asked::Open(name) => self.show_view_row(&name),
            Asked::GroupBy(by) => self.frames.views_ui.grouping = by,
            Asked::OpenStandard(view) => self.open_view(open_views::Wanted::View(view)),
            Asked::OpenSheet(layout) => self.open_view(open_views::Wanted::Sheet(layout)),
            Asked::GoTo(view, name) => self.go_to_position(view, &name),
            Asked::SavePoint => self.save_position(),
            Asked::SavePointIn(name) => {
                self.show_view_row(&name);
                self.save_position();
            }
            Asked::SetPoint(view, name) => self.set_position(view, name),
            Asked::DeletePoint(view, name) => self.doc.delete_view_position(view, &name),
            Asked::Rename(row) => self.rename_view_row(row),
            Asked::Renamed => self.renamed_view_row(),
            Asked::Fold(key) => {
                let shut = &mut self.frames.views_ui.shut;
                if !shut.remove(&key) {
                    shut.insert(key);
                }
            }
            Asked::Unfold(view) => {
                let unfolded = &mut self.frames.views_ui.unfolded;
                if !unfolded.remove(&view) {
                    unfolded.insert(view);
                }
            }
            Asked::NewFolder => self.new_view_folder(),
            Asked::DeleteFolder(name) => {
                if self.doc.clone_folder(&name).is_some() {
                    self.doc.delete_clone_folder(&name);
                } else {
                    self.doc.delete_view_folder(&name);
                }
            }
            Asked::SetUpClones(folder) => self.set_up_clones(folder),
            Asked::OpenSetUp(folder) => {
                let from = self.doc.clone_folder(&folder).map(|clones| clones.from);
                let view = from.and_then(|from| self.doc.view_by_id(from));
                if let Some(name) = view.map(|view| view.name.clone()) {
                    self.show_view_row(&name);
                }
            }
            Asked::PlaceEach(folder) => self.place_each(&folder),
            Asked::Place(name, layout) => self.place_view_on_row(layout, &name),
            other => self.view_changed(other),
        }
    }

    /// The asks that change one view.
    fn view_changed(&mut self, asked: Asked) {
        match asked {
            Asked::Save => {
                let shown = open_views::pane_name(&self.text, &self.panes[self.active]);
                let name = self.doc.free_view_name(&shown);
                let before = self.doc.state().clone();
                self.save_view_as(name.clone());
                self.doc.record_change(before);
                self.panes[self.active].named = Some(name.clone());
                self.sync_active_view();
                self.rename_view_row(Row::View(name));
            }
            Asked::SetView(name) => {
                self.save_view_as(name.clone());
                self.update_view(&name);
            }
            Asked::Duplicate(name, notes) => {
                let mut copy = None;
                self.undoable(|doc| {
                    copy = if notes {
                        doc.duplicate_view_with_annotation(&name)
                    } else {
                        doc.duplicate_view(&name)
                    };
                });
                let Some(copy) = copy else { return };
                // A clone folder holds only what it makes.
                let folder = self.doc.saved_view(&copy).and_then(|v| v.folder.clone());
                if folder.is_some_and(|folder| self.doc.clone_folder(&folder).is_some()) {
                    self.doc.move_view(&copy, None);
                }
                self.rename_view_row(Row::View(copy));
            }
            Asked::Lock(name, locked) => self.change_view(&name, |view| view.locked = locked),
            Asked::Scale(name, scale) => {
                self.change_view(&name, |view| view.scale = Some(scale));
            }
            Asked::MoveTo(name, folder) => {
                let id = self.doc.saved_view(&name).map(|view| view.id);
                if id.is_some_and(|id| self.doc.clone_of_view(id).is_none()) {
                    self.undoable(|doc| {
                        doc.move_view(&name, folder.as_deref());
                    });
                }
            }
            Asked::Delete(name) => {
                let id = self.doc.saved_view(&name).map(|view| view.id);
                if id.is_some_and(|id| !self.doc.sheets_using_view(id).is_empty()) {
                    self.frames.views_ui.deleting = Some(name);
                } else {
                    self.delete_view_row(&name);
                }
            }
            _ => {}
        }
    }

    fn delete_view_row(&mut self, name: &str) {
        self.undoable(|doc| {
            doc.delete_view(name);
        });
        for pane in self.every_pane() {
            if pane.named.as_deref() == Some(name) {
                pane.named = None;
            }
        }
        self.sync_active_view();
    }

    /// Asked before a view that is on a layout is deleted, naming the layouts.
    pub(crate) fn delete_view_question(&mut self, ctx: &egui::Context) {
        let Some(name) = self.frames.views_ui.deleting.clone() else {
            return;
        };
        let view = self.doc.saved_view(&name).map(|view| view.id);
        let on = view.map(|view| self.doc.sheets_using_view(view));
        let on = on.unwrap_or_default();
        let on: Vec<String> = on.into_iter().map(|id| self.sheet_number(id)).collect();
        let why = Message::with("ui.views.delete_placed", vec![name.clone(), on.join(", ")]);
        let why = self.text.render(&why);
        match self.delete_question(ctx, "ui.views.delete", why) {
            Some(true) => {
                self.frames.views_ui.deleting = None;
                self.delete_view_row(&name);
            }
            Some(false) => self.frames.views_ui.deleting = None,
            None => {}
        }
    }

    /// A question before something is deleted: Keep is the main answer, so Return and Escape
    /// both leave it. `Some(true)` deletes.
    pub(crate) fn delete_question(
        &self,
        ctx: &egui::Context,
        title: &'static str,
        why: String,
    ) -> Option<bool> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let choices = [
            ui_kit::other_choice(say("ui.layer.delete")),
            ui_kit::main_choice(say("ui.layouts.keep")),
        ];
        let answer = ui_kit::dialog(ctx, title, &say(title), &choices, |ui| {
            ui.label(why);
        });
        answer.map(|answer| answer == 0)
    }

    fn change_view(&mut self, name: &str, change: impl FnOnce(&mut curva_document::SavedView)) {
        if let Some(mut view) = self.doc.saved_view(name).cloned() {
            change(&mut view);
            self.undoable(|doc| {
                doc.save_view(view);
            });
        }
    }

    /// A click on a row: goes to the tab that shows the view, or opens one on it. The document is
    /// told it is the active view, so new annotation joins it.
    pub(crate) fn show_view_row(&mut self, name: &str) {
        let Some(view) = self.doc.saved_view(name) else {
            return;
        };
        let kind = StandardView::from_key(&view.kind).unwrap_or(match Kind::of(&view.kind) {
            Kind::Plan => StandardView::Top,
            Kind::Section | Kind::Elevation => StandardView::Front,
            Kind::Deep => StandardView::Perspective,
        });
        let name = view.name.clone();
        if !self.go_to_named(&name) {
            self.open_beside(kind);
            self.restore_view(&name);
            self.panes[self.active].settled = self.panes[self.active].camera;
        }
        self.sync_active_view();
    }

    fn go_to_position(&mut self, view: u64, name: &str) {
        let Some(saved) = self.doc.view_by_id(view).cloned() else {
            return;
        };
        self.show_view_row(&saved.name);
        let points = self.doc.view_positions(view).iter();
        if let Some(point) = points.into_iter().find(|point| point.name == name) {
            self.panes[self.active].camera = Camera::from_saved(&point.seen_in(&saved));
        }
    }

    /// The viewport in use as a viewpoint called `name`.
    fn position_here(&self, name: String) -> ViewPosition {
        let pane = &self.panes[self.active];
        ViewPosition::of(&pane.camera.saved(String::new(), pane.view), name)
    }

    /// Saves what is on screen as a viewpoint of the view on screen, and asks its name.
    fn save_position(&mut self) {
        let Some(view) = self.shown_view().map(|view| view.id) else {
            return;
        };
        let taken = self.doc.view_positions(view);
        let numbered = |number: usize| {
            let word = Message::with("ui.views.point_named", vec![number.to_string()]);
            self.text.render(&word)
        };
        let name = (1..)
            .map(numbered)
            .find(|name| !taken.iter().any(|p| p.name.eq_ignore_ascii_case(name)))
            .unwrap_or_default();
        let point = self.position_here(name.clone());
        self.doc.save_view_position(view, point);
        self.frames.views_ui.unfolded.insert(view);
        self.rename_view_row(Row::Point(view, name));
    }

    fn set_position(&mut self, view: u64, name: String) {
        let point = self.position_here(name);
        self.doc.save_view_position(view, point);
    }

    fn new_view_folder(&mut self) {
        let word = self.text.render(&Message::new("ui.layouts.folder"));
        let numbered = |number: usize| format!("{word} {number}");
        let taken = self.doc.view_folders();
        let name = std::iter::once(word.clone())
            .chain((2..).map(numbered))
            .find(|name| !taken.iter().any(|f| f.eq_ignore_ascii_case(name)))
            .unwrap_or_default();
        self.undoable(|doc| {
            doc.create_view_folder(&name);
        });
        self.rename_view_row(Row::Folder(name));
    }

    /// Starts renaming `row` in place.
    fn rename_view_row(&mut self, row: Row) {
        let name = match &row {
            Row::View(name) | Row::Point(_, name) | Row::Folder(name) => name.clone(),
        };
        self.frames.views_ui.renaming = Some((row, name, false));
    }

    /// Gives the row being renamed what was typed.
    fn renamed_view_row(&mut self) {
        let Some((row, name, _)) = self.frames.views_ui.renaming.take() else {
            return;
        };
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        match row {
            Row::View(old) => {
                let mut renamed = false;
                self.undoable(|doc| renamed = doc.rename_view(&old, name));
                if renamed {
                    self.follow_rename(&old, name);
                }
            }
            Row::Point(view, old) => {
                self.doc.rename_view_position(view, &old, name);
            }
            Row::Folder(old) => {
                self.undoable(|doc| {
                    doc.rename_view_folder(&old, name);
                });
            }
        }
    }

    /// The viewports that showed the view under its old name show it under the new one.
    fn follow_rename(&mut self, old: &str, new: &str) {
        for pane in self.every_pane() {
            if pane.named.as_deref() == Some(old) {
                pane.named = Some(new.to_owned());
            }
        }
    }
}
