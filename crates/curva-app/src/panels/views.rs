//! The Views panel (plan `ui-frame.md` §7e, spec `layouts-and-views-panels.md` §2.2): one list of
//! every saved view in its folder, with its scale and the layout it is on, or a ring while it is on
//! none. Its viewpoints fold under it. A click opens the view, a right-click has the rest, and a row
//! is dragged onto a folder, a layout or the open sheet. The rows come from `Document::view_rows`;
//! what they ask for is done in `asked`, the folders are in `groups`, the clone folders' dialog is in
//! `clones` and putting a view on a sheet in `placing`.

mod asked;
mod clones;
mod groups;
mod placing;

pub(crate) use placing::{Carried, ViewDrag};

use super::layer_tools::name_matches;
use crate::icons::panels::{self as icon, PanelIcon};
use crate::*;
use asked::Asked;
use curva_document::Grouping;
use curva_document::view_rows::ViewRow;
use groups::Folder;
use std::collections::BTreeSet;

/// The scales offered for a flat view, as model lengths to one on paper.
const SCALES: [f64; 9] = [5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0];

/// A row of the list.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Row {
    /// A view, by its name.
    View(String),
    /// A viewpoint: its view's id and its name.
    Point(u64, String),
    /// A folder of the user's.
    Folder(String),
}

/// What the Views panel remembers between frames.
#[derive(Default)]
pub(crate) struct ViewsUi {
    /// What the search box holds.
    search: String,
    /// The folders folded shut, and the views whose viewpoints show, by id.
    shut: BTreeSet<String>,
    unfolded: BTreeSet<u64>,
    /// The row being renamed, its name so far, and whether it was given the keyboard.
    renaming: Option<(Row, String, bool)>,
    /// The clone folder being set up.
    clones: Option<clones::Draft>,
    /// What the views are listed by.
    grouping: Grouping,
    /// The placed view asked about before it is deleted.
    deleting: Option<String>,
}

/// Where a view that is in no folder of the user's is listed: with those of its kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Deep,
    Plan,
    Section,
    Elevation,
}

impl Kind {
    const ALL: [Self; 4] = [Self::Deep, Self::Plan, Self::Section, Self::Elevation];

    /// The kind of a view saved as `key`.
    pub(crate) fn of(key: &str) -> Self {
        match key {
            "Top" | "Bottom" | "Plan" => Self::Plan,
            "Section" => Self::Section,
            "Front" | "Back" | "Left" | "Right" | "Elevation" => Self::Elevation,
            _ => Self::Deep,
        }
    }

    fn name_key(self) -> &'static str {
        match self {
            Self::Deep => "ui.views.deep",
            Self::Plan => "ui.views.plans",
            Self::Section => "ui.views.sections",
            Self::Elevation => "ui.views.elevations",
        }
    }

    pub(crate) fn icon(self) -> PanelIcon {
        match self {
            Self::Deep => icon::solid_view,
            Self::Plan => icon::flat_view,
            Self::Section => icon::section_view,
            Self::Elevation => icon::home,
        }
    }
}

impl Curva {
    /// The Views panel's contents.
    pub(crate) fn views_panel(&mut self, ui: &mut egui::Ui) {
        self.doc.follow_levels();
        let mut asked = self.views_head(ui);
        ui_kit::scroll(ui, ui_kit::Scroll::Down, |ui| {
            ui_kit::with_gap(ui, 0.0, |ui| {
                asked = self.view_folder_rows(ui).or(asked.take());
            });
        });
        if let Some(asked) = asked {
            self.views_asked(asked);
        }
    }

    /// Lists the views by their folders, kinds or levels.
    pub(crate) fn list_views_by(&mut self, by: Grouping) {
        self.frames.views_ui.grouping = by;
    }

    /// The search field, and the plus with what can be made.
    fn views_head(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let showing = open_views::pane_name(&self.text, &self.panes[self.active]);
        let here = Message::with("ui.views.save_point_in", vec![showing]);
        let here = self.text.render(&here);
        let (hint, name) = (say("ui.views.search"), say("ui.views.add"));
        let about = self.about("ui.views.add");
        let on_model = self.open_layout().is_none();
        let named = self.shown_view().is_some();
        let mut asked = None;
        let mut search = std::mem::take(&mut self.frames.views_ui.search);
        ui_kit::search_with_plus(
            ui,
            &mut search,
            &hint,
            &name,
            || about,
            |ui| {
                let mut item = |ui: &mut egui::Ui, enabled, word, does| {
                    if ui_kit::menu_item(ui, enabled, word, None).clicked() {
                        asked = Some(does);
                    }
                };
                item(ui, on_model, say("ui.views.save"), Asked::Save);
                item(ui, on_model && named, here, Asked::SavePoint);
                ui.separator();
                item(ui, true, say("ui.layouts.new_folder"), Asked::NewFolder);
                let clone = say("ui.views.new_clones");
                item(ui, true, clone, Asked::SetUpClones(None));
                ui.separator();
                ui_kit::menu_more(ui, say("ui.views.list_by"), |ui| {
                    for (key, by) in groups::GROUPINGS {
                        let on = self.frames.views_ui.grouping == by;
                        if ui_kit::menu_choice(ui, on, &say(key)).clicked() {
                            asked = Some(Asked::GroupBy(by));
                            ui.close();
                        }
                    }
                });
            },
        );
        self.frames.views_ui.search = search;
        asked
    }

    /// The saved view the viewport in use shows, while the model is on screen.
    pub(crate) fn shown_view(&self) -> Option<&curva_document::SavedView> {
        let pane = &self.panes[self.active];
        let name = pane.named.as_deref()?;
        self.open_layout()
            .is_none()
            .then(|| self.doc.saved_view(name))?
    }

    /// Every folder with its views: the standard ones that hold any, then the user's.
    fn view_folder_rows(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let rows = self.doc.view_rows();
        if rows.is_empty() && self.doc.view_folders().is_empty() {
            return self.standard_view_rows(ui);
        }
        let search = self.frames.views_ui.search.trim().to_owned();
        let (mut asked, mut any) = (None, false);
        for folder in self.shown_folders() {
            let inside: Vec<&ViewRow> = rows
                .iter()
                .filter(|row| self.is_listed_in(row, &folder))
                .filter(|row| self.view_found(row, &search))
                .collect();
            let always = matches!(folder, Folder::Own(_)) && search.is_empty();
            if inside.is_empty() && !always {
                continue;
            }
            any = true;
            asked = self
                .view_folder_row(ui, &folder, inside.is_empty())
                .or(asked);
            if search.is_empty() && self.frames.views_ui.shut.contains(&folder.key()) {
                continue;
            }
            for row in &inside {
                asked = self.view_row(ui, row, !search.is_empty()).or(asked);
            }
            if inside.is_empty() {
                self.empty_folder(ui);
            }
        }
        if !any {
            ui.label(self.text.render(&Message::new("ui.views.no_match")));
        }
        asked
    }

    /// Whether a view or one of its viewpoints matches the search.
    fn view_found(&self, row: &ViewRow, search: &str) -> bool {
        search.is_empty()
            || name_matches(&row.name, search)
            || self
                .doc
                .saved_view(&row.name)
                .is_some_and(|view| self.points_found(view.id, search).next().is_some())
    }

    fn points_found<'a>(
        &'a self,
        view: u64,
        search: &'a str,
    ) -> impl Iterator<Item = &'a str> + 'a {
        let points = self.doc.view_positions(view).iter();
        points
            .map(|point| point.name.as_str())
            .filter(move |name| search.is_empty() || name_matches(name, search))
    }

    /// Before any view is saved: the two a new model opens with, so the list says what it is for.
    fn standard_view_rows(&mut self, ui: &mut egui::Ui) -> Option<Asked> {
        let mut asked = None;
        for (kind, view) in [
            (Kind::Deep, StandardView::Perspective),
            (Kind::Plan, StandardView::Top),
        ] {
            let folder = Folder::Standard(kind);
            asked = self.view_folder_row(ui, &folder, false).or(asked);
            if self.frames.views_ui.shut.contains(&folder.key()) {
                continue;
            }
            let pane = &self.panes[self.active];
            let on = self.open_layout().is_none() && pane.view == view && pane.named.is_none();
            let name = self.text.render(&Message::new(view_label(view)));
            let row = ui_kit::list_row(ui, on, false, |ui| {
                ui_kit::tight(ui);
                ui_kit::tree_indent(ui, 1.0);
                ui_kit::tree_icon(ui, kind.icon());
                ui_kit::row_words(ui, name);
            });
            if row.clicked() {
                asked = Some(Asked::OpenStandard(view));
            }
        }
        asked
    }

    fn empty_folder(&self, ui: &mut egui::Ui) {
        let word = self.text.render(&Message::new("ui.views.empty"));
        ui_kit::list_row(ui, false, false, |ui| {
            ui_kit::tree_indent(ui, 1.5);
            ui_kit::row_words(ui, ui_kit::quiet(word));
        });
    }

    /// A folder's row. A view dropped on it goes in it.
    fn view_folder_row(
        &mut self,
        ui: &mut egui::Ui,
        folder: &Folder,
        empty: bool,
    ) -> Option<Asked> {
        let clones = match folder {
            Folder::Own(name) => self.doc.clone_folder(name),
            Folder::Standard(_) | Folder::Level(_) => None,
        };
        let tail = clones.map_or_else(String::new, |clones| clones.views.len().to_string());
        let drawn = if clones.is_some() {
            icon::clone_folder
        } else {
            icon::folder as PanelIcon
        };
        let is_clones = clones.is_some();
        let (name, row) = match folder {
            Folder::Standard(kind) => (self.text.render(&Message::new(kind.name_key())), None),
            Folder::Own(name) => (name.clone(), Some(Row::Folder(name.clone()))),
            Folder::Level(level) => (self.level_heading(*level), None),
        };
        let shut = self.frames.views_ui.shut.contains(&folder.key());
        let mut asked = None;
        let shown = ui_kit::folder_row(ui, (drawn, &name, &tail), (false, shut), |ui| {
            let Some(row) = &row else { return false };
            let typing = self.rename_view_field(ui, row);
            if typing == Some(true) {
                asked = Some(Asked::Renamed);
            }
            typing.is_some()
        });
        if shown.turned || shown.row.clicked() {
            asked = Some(Asked::Fold(folder.key()));
        }
        let takes = !is_clones && self.frames.views_ui.grouping == Grouping::Folder;
        if takes {
            ui_kit::drop_outline::<ViewDrag>(ui, &shown.row, shown.row.rect);
            if let Some(dragged) = ui_kit::dropped::<ViewDrag>(&shown.row) {
                let into = row.is_some().then(|| name.clone());
                asked = Some(Asked::MoveTo(dragged.name().to_owned(), into));
            }
        }
        self.view_folder_menu(&shown.row, folder, (is_clones, empty))
            .or(asked)
    }

    /// A view's row, then its viewpoints when they are unfolded.
    fn view_row(&mut self, ui: &mut egui::Ui, row: &ViewRow, searching: bool) -> Option<Asked> {
        let view = self.doc.saved_view(&row.name)?.id;
        let search = self.frames.views_ui.search.trim().to_owned();
        let points: Vec<String> = self.points_found(view, "").map(str::to_owned).collect();
        let shut = !self.frames.views_ui.unfolded.contains(&view)
            && !(searching && self.points_found(view, &search).next().is_some());
        let key = Row::View(row.name.clone());
        // One of a clone folder's says only its level, as its folder says the rest.
        let level = self.doc.clone_of_view(view).and_then(|(_, level)| {
            let levels = &self.doc.state().levels;
            levels.get(level).map(|level| level.name.clone())
        });
        let point = self.point_shown(view);
        let on = self.view_lit(view) && point.is_none();
        let mut asked = None;
        let response = ui_kit::list_row(ui, on, false, |ui| {
            ui_kit::tight(ui);
            ui_kit::tree_indent(ui, 1.0);
            ui_kit::tree_icon(ui, Kind::of(&row.kind).icon());
            if let Some(done) = self.rename_view_field(ui, &key) {
                asked = done.then_some(Asked::Renamed);
                return;
            }
            let marks = |ui: &mut egui::Ui| {
                self.placed_mark(ui, &row.placed_on);
                if let Some(scale) = row.scale {
                    let scale = curva_document::layouts::scale_text(scale);
                    ui_kit::row_words(ui, ui_kit::quiet(scale));
                }
                if row.locked {
                    ui_kit::tree_icon(ui, icon::locked);
                }
                if !points.is_empty() && ui_kit::fold_count(ui, points.len(), shut).clicked() {
                    asked = Some(Asked::Unfold(view));
                }
            };
            ui_kit::row_marks(ui, marks, |ui| {
                ui_kit::row_words(ui, level.as_deref().unwrap_or(&row.name));
            });
        });
        ui_checks::note_spot(ui.ctx(), ("view", &row.name), response.rect);
        let response = response.interact(egui::Sense::click_and_drag());
        response.dnd_set_drag_payload(ViewDrag::new(&row.name));
        if response.clicked() && asked.is_none() {
            asked = Some(Asked::Open(row.name.clone()));
        }
        asked = self.view_row_menu(&response, row, view).or(asked);
        if !shut {
            for name in points {
                asked = self.point_row(ui, view, &name, point.as_ref()).or(asked);
            }
        }
        asked
    }

    /// Whether a view is lit in the list: it is on screen, or the detail chosen on the open sheet
    /// shows it.
    fn view_lit(&self, view: u64) -> bool {
        if self.shown_view().is_some_and(|shown| shown.id == view) {
            return true;
        }
        let chosen = self
            .inside_detail()
            .or_else(|| match self.doc.selection()[..] {
                [frame] if self.open_layout().is_some() => Some(frame),
                _ => None,
            });
        chosen
            .and_then(|frame| self.doc.detail_view(frame))
            .is_some_and(|shown| shown.id == view)
    }

    /// The viewpoint of `view` the viewport in use looks from, if it is at one.
    fn point_shown(&self, view: u64) -> Option<String> {
        let shown = self.shown_view().filter(|shown| shown.id == view)?;
        let camera = self.panes[self.active].camera;
        let points = self.doc.view_positions(view).iter();
        points
            .filter(|point| Camera::from_saved(&point.seen_in(shown)) == camera)
            .map(|point| point.name.clone())
            .next()
    }

    /// At the row's end, the number of the layout a view is on, or a ring.
    fn placed_mark(&self, ui: &mut egui::Ui, placed_on: &[u64]) {
        let named = |id: &u64| {
            let index = self.doc.layouts().iter().position(|l| l.id == *id)?;
            let layout = &self.doc.layouts()[index];
            let name = sheets::layout_title(&self.text, layout, index);
            Some(layout.number().map_or(name, str::to_owned))
        };
        let names: Vec<String> = placed_on.iter().filter_map(named).collect();
        if names.is_empty() {
            let word = self.text.render(&Message::new("ui.views.not_placed"));
            ui_kit::whole_text(ui_kit::ring(ui), word);
        } else {
            ui_kit::row_words(ui, names.join(", "));
            ui.add_space(ui_kit::TIGHT_GAP);
        }
    }

    /// A viewpoint's row, under its view.
    fn point_row(
        &mut self,
        ui: &mut egui::Ui,
        view: u64,
        name: &str,
        shown: Option<&String>,
    ) -> Option<Asked> {
        let key = Row::Point(view, name.to_owned());
        let mut asked = None;
        let on = shown.is_some_and(|shown| shown == name);
        let response = ui_kit::list_row(ui, on, false, |ui| {
            ui_kit::tight(ui);
            ui_kit::tree_indent(ui, 2.0);
            ui_kit::tree_icon(ui, icon::views);
            if let Some(done) = self.rename_view_field(ui, &key) {
                asked = done.then_some(Asked::Renamed);
            } else {
                ui_kit::row_words(ui, name);
            }
        });
        ui_checks::note_spot(ui.ctx(), ("viewpoint", name), response.rect);
        if response.clicked() && asked.is_none() {
            asked = Some(Asked::GoTo(view, name.to_owned()));
        }
        response.context_menu(|ui| {
            let here = self.shown_view().is_some_and(|shown| shown.id == view);
            let mut item = |ui: &mut egui::Ui, enabled, key: &'static str, does| {
                let word = self.text.render(&Message::new(key));
                if ui_kit::menu_item(ui, enabled, word, None).clicked() {
                    asked = Some(does);
                }
            };
            let point = || name.to_owned();
            item(
                ui,
                here,
                "ui.views.set_here",
                Asked::SetPoint(view, point()),
            );
            item(ui, true, "ui.layouts.rename", Asked::Rename(key.clone()));
            ui.separator();
            let delete = Asked::DeletePoint(view, point());
            item(ui, true, "ui.views.delete_point", delete);
        });
        asked
    }

    /// The field of the row being renamed. `None` for any other row; else whether the typing is
    /// done.
    fn rename_view_field(&mut self, ui: &mut egui::Ui, row: &Row) -> Option<bool> {
        let (_, name, begun) = self
            .frames
            .views_ui
            .renaming
            .as_mut()
            .filter(|(renaming, ..)| renaming == row)?;
        let new = !*begun;
        let width = ui.available_width();
        let field = ui_kit::rename_field(ui, (name, begun), width);
        Some(!new && field.lost_focus())
    }

    /// The menu on a folder's row.
    fn view_folder_menu(
        &self,
        response: &egui::Response,
        folder: &Folder,
        (is_clones, empty): (bool, bool),
    ) -> Option<Asked> {
        let mut asked = None;
        response.context_menu(|ui| {
            let mut item = |ui: &mut egui::Ui, enabled, key: &'static str, does| {
                let word = self.text.render(&Message::new(key));
                if ui_kit::menu_item(ui, enabled, word, None).clicked() {
                    asked = Some(does);
                }
            };
            let Folder::Own(name) = folder else {
                item(ui, true, "ui.layouts.new_folder", Asked::NewFolder);
                return;
            };
            let name = || name.clone();
            if is_clones {
                let set_up = Asked::SetUpClones(Some(name()));
                item(ui, true, "ui.views.clones_change", set_up);
                item(ui, true, "ui.views.clones_open", Asked::OpenSetUp(name()));
                item(
                    ui,
                    !empty,
                    "ui.views.clones_place",
                    Asked::PlaceEach(name()),
                );
            }
            item(
                ui,
                true,
                "ui.layouts.rename",
                Asked::Rename(Row::Folder(name())),
            );
            item(ui, true, "ui.layouts.new_folder", Asked::NewFolder);
            ui.separator();
            if is_clones {
                item(
                    ui,
                    true,
                    "ui.views.clones_delete",
                    Asked::DeleteFolder(name()),
                );
            } else {
                item(
                    ui,
                    true,
                    "ui.layouts.delete_folder",
                    Asked::DeleteFolder(name()),
                );
            }
        });
        asked
    }

    /// The menu on a view's row. One a clone folder made follows its set-up view, so what comes
    /// from there is not offered.
    fn view_row_menu(&self, response: &egui::Response, row: &ViewRow, view: u64) -> Option<Asked> {
        let cloned = self.doc.clone_of_view(view).is_some();
        let here = self.shown_view().is_some_and(|shown| shown.id == view);
        let mut asked = None;
        response.context_menu(|ui| {
            let mut item = |ui: &mut egui::Ui, enabled, key: &'static str, does| {
                let word = self.text.render(&Message::new(key));
                if ui_kit::menu_item(ui, enabled, word, None).clicked() {
                    asked = Some(does);
                }
            };
            let name = || row.name.clone();
            item(ui, true, "ui.layouts.open", Asked::Open(name()));
            item(ui, true, "ui.views.save_point", Asked::SavePointIn(name()));
            item(ui, here, "ui.views.set_here", Asked::SetView(name()));
            ui.separator();
            item(
                ui,
                !cloned,
                "ui.layouts.rename",
                Asked::Rename(Row::View(name())),
            );
            item(
                ui,
                true,
                "ui.views.duplicate",
                Asked::Duplicate(name(), false),
            );
            let with = Asked::Duplicate(name(), true);
            item(ui, true, "ui.views.duplicate_notes", with);
            let lock = if row.locked {
                "ui.views.unlock"
            } else {
                "ui.views.lock"
            };
            item(ui, true, lock, Asked::Lock(name(), !row.locked));
            if !cloned {
                asked = self.view_choices(ui, row).or(asked.take());
            }
            ui.separator();
            asked = self.view_places(ui, row).or(asked.take());
            if !cloned {
                ui.separator();
                let word = self.text.render(&Message::new("ui.views.delete"));
                if ui_kit::menu_item(ui, true, word, None).clicked() {
                    asked = Some(Asked::Delete(name()));
                }
            }
            if asked.is_some() {
                ui.close();
            }
        });
        asked
    }

    /// A view's scale and folder, each a menu of its own.
    fn view_choices(&self, ui: &mut egui::Ui, row: &ViewRow) -> Option<Asked> {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut asked = None;
        if Kind::of(&row.kind) != Kind::Deep {
            ui_kit::menu_more(ui, say("ui.views.scale"), |ui| {
                for to in SCALES {
                    let scale = 1.0 / to;
                    let on = row.scale.is_some_and(|held| (held * to - 1.0).abs() < 1e-9);
                    let word = curva_document::layouts::scale_text(scale);
                    if ui_kit::menu_choice(ui, on, &word).clicked() {
                        asked = Some(Asked::Scale(row.name.clone(), scale));
                    }
                }
            });
        }
        ui_kit::menu_more(ui, say("ui.layouts.folder"), |ui| {
            let kind = say(Kind::of(&row.kind).name_key());
            if ui_kit::menu_choice(ui, row.folder.is_none(), &kind).clicked() {
                asked = Some(Asked::MoveTo(row.name.clone(), None));
            }
            for folder in self.doc.view_folders() {
                if self.doc.clone_folder(&folder).is_some() {
                    continue;
                }
                let on = row.folder.as_deref() == Some(folder.as_str());
                if ui_kit::menu_choice(ui, on, &folder).clicked() {
                    asked = Some(Asked::MoveTo(row.name.clone(), Some(folder)));
                }
            }
        });
        asked
    }

    /// Going to the sheets a view is on, and putting it on one.
    fn view_places(&self, ui: &mut egui::Ui, row: &ViewRow) -> Option<Asked> {
        let mut asked = None;
        let titled = |index: usize, layout: &curva_document::layouts::Layout| {
            let name = sheets::layout_title(&self.text, layout, index);
            layout
                .number()
                .map_or(name.clone(), |n| format!("{n} {name}"))
        };
        for (index, layout) in self.doc.layouts().iter().enumerate() {
            if row.placed_on.contains(&layout.id) {
                let word = Message::with("ui.views.go_to", vec![titled(index, layout)]);
                let word = self.text.render(&word);
                if ui_kit::menu_item(ui, true, word, None).clicked() {
                    asked = Some(Asked::OpenSheet(layout.id));
                }
            }
        }
        let place = self.text.render(&Message::new("ui.views.place"));
        ui_kit::menu_more(ui, place, |ui| {
            for (index, layout) in self.doc.layouts().iter().enumerate() {
                let word = titled(index, layout);
                if ui_kit::menu_item(ui, true, word, None).clicked() {
                    asked = Some(Asked::Place(row.name.clone(), layout.id));
                }
            }
            if self.doc.layouts().is_empty() {
                let none = self.text.render(&Message::new("ui.layouts.none"));
                ui_kit::menu_item(ui, false, none, None);
            }
        });
        asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_view_has_its_folder() {
        for view in StandardView::ALL {
            let kind = match view {
                StandardView::Perspective | StandardView::TwoPoint => Kind::Deep,
                StandardView::Top | StandardView::Bottom => Kind::Plan,
                _ => Kind::Elevation,
            };
            assert_eq!(Kind::of(view.key()), kind, "{view:?}");
        }
        assert_eq!(Kind::of("Section"), Kind::Section);
        assert_eq!(Kind::of("Parallel"), Kind::Deep);
    }
}
