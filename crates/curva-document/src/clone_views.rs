//! Clone view folders (spec `layouts-and-views-panels.md` §3, item 3): a folder of views, one for
//! each chosen level, all set up as one view the user chose (its camera or cut, style, layers,
//! scale and sun). Each view names its level in its `level` field and is listed in the folder.
//! Views follow the levels: a new level gets a view when the folder follows new levels, and a
//! removed level's view is removed, unless a sheet shows it (then it stays, marked as having lost
//! its level) or it is locked (then the level is not removed). Each change is one undo step.

use crate::levels::Level;
use crate::{Document, SavedView};
use serde::{Deserialize, Serialize};

/// One level's view in a clone view folder, by ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClonedView {
    /// The level, by id.
    pub level: u64,
    /// The view made for it, by view id.
    pub view: u64,
}

/// A folder of views, one for each level chosen, all made from one set-up view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloneViewFolder {
    /// The folder's name on the Views panel, which the views are listed in.
    pub folder: String,
    /// The set-up view the views were made from, by view id.
    pub set_up: u64,
    /// The levels the folder has views for, by id.
    #[serde(default)]
    pub levels: Vec<u64>,
    /// Whether a level added later gets a view too (the folder was made for every level).
    #[serde(default)]
    pub follows_new_levels: bool,
    /// The views made for levels still in the model, highest level first.
    #[serde(default)]
    pub views: Vec<ClonedView>,
    /// The views whose level was removed while a sheet showed them, by view id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost_level_views: Vec<u64>,
}

/// Why a clone view folder was not made, or a level change was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneViewError {
    /// The folder has no name.
    NoName,
    /// A views folder, a clone sheet folder or another clone view folder has the name.
    NameTaken,
    /// There is no saved view with the set-up view's id.
    NoView,
    /// The set-up view, or a view a level change would remove, is locked.
    ViewLocked,
    /// No level was chosen, or the model has none.
    NoLevels,
}

/// Makes the view of one level for a clone view folder: a copy of `base` named for its level, in
/// the folder, with its `level` set. A Top view looks down at the level's cut plane. `None` if the
/// view could not be saved.
pub(crate) fn make_view(
    doc: &mut Document,
    base: &SavedView,
    folder: &str,
    level: &Level,
) -> Option<u64> {
    let mut view = base.clone();
    view.id = 0;
    view.name = doc.unused_view_name(&format!("{folder}, {}", level.name));
    view.folder = Some(folder.to_owned());
    view.level = Some(level.id);
    view.locked = false;
    if base.kind == "Top" {
        view.target[2] = level.elevation + level.cut_height;
    }
    let name = view.name.clone();
    doc.put_view(view);
    doc.saved_view(&name).map(|saved| saved.id)
}

impl Document {
    /// The clone view folders, oldest first.
    #[must_use]
    pub fn clone_view_folders(&self) -> &[CloneViewFolder] {
        &self.state.clone_view_folders
    }

    /// The clone view folder called `name`, ignoring case.
    #[must_use]
    pub fn clone_view_folder(&self, name: &str) -> Option<&CloneViewFolder> {
        self.clone_view_folders()
            .iter()
            .find(|f| f.folder.eq_ignore_ascii_case(name))
    }

    /// Whether a detail on a sheet shows the view with this id, so the view is placed on a layout.
    #[must_use]
    pub fn view_is_placed(&self, view: u64) -> bool {
        !self.sheets_showing(view).is_empty()
    }

    /// Makes a clone view folder: one view for each level in `levels`, each set up as the view
    /// `set_up` is, in a folder of that name. `follows_new_levels` says a level added later gets a
    /// view too. One undo step. A locked set-up view is refused.
    pub fn add_clone_view_folder(
        &mut self,
        name: &str,
        set_up: u64,
        levels: &[u64],
        follows_new_levels: bool,
    ) -> Result<(), CloneViewError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CloneViewError::NoName);
        }
        let taken = self
            .view_folders()
            .iter()
            .any(|f| f.eq_ignore_ascii_case(name))
            || self
                .clone_sheet_folders()
                .iter()
                .any(|f| f.folder.eq_ignore_ascii_case(name))
            || self
                .clone_view_folders()
                .iter()
                .any(|f| f.folder.eq_ignore_ascii_case(name));
        if taken {
            return Err(CloneViewError::NameTaken);
        }
        let Some(base) = self.view_by_id(set_up).cloned() else {
            return Err(CloneViewError::NoView);
        };
        if base.locked {
            return Err(CloneViewError::ViewLocked);
        }
        // Highest first, as the Levels panel lists them.
        let mut chosen: Vec<Level> = self
            .state
            .levels
            .list()
            .iter()
            .filter(|level| levels.contains(&level.id))
            .cloned()
            .collect();
        if chosen.is_empty() {
            return Err(CloneViewError::NoLevels);
        }
        chosen.sort_by(|a, b| b.elevation.total_cmp(&a.elevation));
        let name = name.to_owned();
        self.styles_edit(|doc| {
            // Listed as a folder even while it is empty, so a folder keeps its place.
            doc.state.view_folders.push(name.clone());
            let mut views = Vec::new();
            for level in &chosen {
                if let Some(view) = make_view(doc, &base, &name, level) {
                    views.push(ClonedView {
                        level: level.id,
                        view,
                    });
                }
            }
            doc.state.clone_view_folders.push(CloneViewFolder {
                folder: name.clone(),
                set_up,
                levels: chosen.iter().map(|level| level.id).collect(),
                follows_new_levels,
                views,
                lost_level_views: Vec::new(),
            });
        });
        Ok(())
    }

    /// Brings every clone view folder into step with the levels in the model: it makes a view for a
    /// level it has none for (a folder that follows new levels takes every level), and removes the
    /// view of a level that is gone. A view a sheet shows is kept and marked as having lost its
    /// level. A locked view that would be removed refuses the whole change, with nothing changed.
    /// Not an undo step of its own: call it inside one (the level methods below do).
    pub fn sync_clone_view_folders(&mut self) -> Result<(), CloneViewError> {
        let in_model: Vec<u64> = self.state.levels.list().iter().map(|l| l.id).collect();
        let refused = self
            .clone_view_folders()
            .iter()
            .flat_map(|folder| &folder.views)
            .any(|cv| {
                !in_model.contains(&cv.level)
                    && !self.view_is_placed(cv.view)
                    && self.view_id_locked(cv.view)
            });
        if refused {
            return Err(CloneViewError::ViewLocked);
        }
        let levels: Vec<Level> = self
            .state
            .levels
            .highest_first()
            .into_iter()
            .cloned()
            .collect();
        let mut folders = std::mem::take(&mut self.state.clone_view_folders);
        let mut dropped: Vec<u64> = Vec::new();
        for folder in &mut folders {
            if folder.follows_new_levels {
                folder.levels = levels.iter().map(|level| level.id).collect();
            } else {
                folder.levels.retain(|id| in_model.contains(id));
            }
            let (current, gone): (Vec<ClonedView>, Vec<ClonedView>) = folder
                .views
                .iter()
                .copied()
                .partition(|cv| in_model.contains(&cv.level));
            folder.views = current;
            for cv in gone {
                if self.view_is_placed(cv.view) {
                    if !folder.lost_level_views.contains(&cv.view) {
                        folder.lost_level_views.push(cv.view);
                    }
                } else {
                    dropped.push(cv.view);
                }
            }
            let Some(base) = self.view_by_id(folder.set_up).cloned() else {
                continue;
            };
            for level in &levels {
                let wanted = folder.levels.contains(&level.id);
                let has = folder.views.iter().any(|cv| cv.level == level.id);
                if wanted && !has {
                    if let Some(view) = make_view(self, &base, &folder.folder, level) {
                        folder.views.push(ClonedView {
                            level: level.id,
                            view,
                        });
                    }
                }
            }
        }
        self.state.clone_view_folders = folders;
        self.views.retain(|view| !dropped.contains(&view.id));
        Ok(())
    }

    /// The view of `level` in the clone view folder called `folder`: the one the folder holds. When
    /// it holds none (or its view is gone), one is made now from the folder's set-up view and
    /// recorded in the folder, highest level first. Not an undo step of its own: call it inside
    /// one. `None` if there is no such folder or set-up view, or the view could not be saved.
    pub(crate) fn clone_view_for_level(&mut self, folder: &str, level: &Level) -> Option<u64> {
        let (set_up, held) = {
            let found = self.clone_view_folder(folder)?;
            let held = found
                .views
                .iter()
                .find(|cv| cv.level == level.id)
                .map(|cv| cv.view)
                .filter(|id| self.view_by_id(*id).is_some());
            (found.set_up, held)
        };
        if held.is_some() {
            return held;
        }
        let base = self.view_by_id(set_up)?.clone();
        let view = make_view(self, &base, folder, level)?;
        let heights: Vec<(u64, f64)> = self
            .state
            .levels
            .list()
            .iter()
            .map(|l| (l.id, l.elevation))
            .collect();
        let height = |id: u64| {
            heights
                .iter()
                .find(|(level, _)| *level == id)
                .map_or(0.0, |(_, h)| *h)
        };
        let found = self
            .state
            .clone_view_folders
            .iter_mut()
            .find(|f| f.folder.eq_ignore_ascii_case(folder))?;
        found.views.retain(|cv| cv.level != level.id);
        found.views.push(ClonedView {
            level: level.id,
            view,
        });
        found
            .views
            .sort_by(|a, b| height(b.level).total_cmp(&height(a.level)));
        Some(view)
    }

    /// Copies the set-up view `set_up` into every view a clone view folder made from it, so a
    /// change to the set-up reaches each level's view (and so each sheet that shows it). Each view
    /// keeps its own name, folder, level, lock and height. Not an undo step of its own.
    pub(crate) fn follow_set_up(&mut self, set_up: u64) {
        let Some(base) = self.view_by_id(set_up).cloned() else {
            return;
        };
        let ids: Vec<u64> = self
            .state
            .clone_view_folders
            .iter()
            .filter(|f| f.set_up == set_up)
            .flat_map(|f| f.views.iter().map(|cv| cv.view))
            .collect();
        for id in ids {
            let Some(held) = self.views.iter_mut().find(|v| v.id == id) else {
                continue;
            };
            let kept = held.clone();
            let mut next = base.clone();
            next.id = kept.id;
            next.name = kept.name;
            next.folder = kept.folder;
            next.level = kept.level;
            next.locked = kept.locked;
            next.target[2] = kept.target[2];
            *held = next;
        }
    }

    /// The name of the first locked view of a clone view folder that would be removed with level
    /// `id`: a view no sheet shows. `remove_level` refuses then, and the level stays. None when
    /// there is no such view.
    #[must_use]
    pub fn level_removal_blocker(&self, id: u64) -> Option<String> {
        self.clone_view_folders()
            .iter()
            .flat_map(|folder| &folder.views)
            .filter(|cv| cv.level == id && !self.view_is_placed(cv.view))
            .filter_map(|cv| self.view_by_id(cv.view))
            .find(|view| view.locked)
            .map(|view| view.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::{Detail, paper_size};

    /// A model with a set-up view (a Top view at scale 1:50 with layer 7 hidden) and three levels.
    fn model() -> (Document, u64, [u64; 3]) {
        let mut doc = Document::default();
        let view: SavedView = serde_json::from_value(serde_json::json!({
            "name": "Plan", "kind": "Top", "target": [1.0, 2.0, 0.0], "yaw": 0.0, "pitch": 0.0,
            "distance": 5.0, "parallel": true, "scale": 0.02, "hidden_layers": [7],
        }))
        .unwrap();
        doc.save_view(view);
        let set_up = doc.saved_view("Plan").unwrap().id;
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let first = doc.add_level("Level 1", 3000.0).unwrap();
        let roof = doc.add_level("Roof", 6000.0).unwrap();
        (doc, set_up, [ground, first, roof])
    }

    /// Places `view` on a new sheet: a detail on it shows the view, so the view is placed.
    fn place(doc: &mut Document, view: u64) {
        let sheet = doc.add_layout("Placed".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            curva_kernel::Curve::polyline(
                vec![
                    [10.0, 10.0, 0.0],
                    [100.0, 10.0, 0.0],
                    [100.0, 80.0, 0.0],
                    [10.0, 80.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.set_space(None);
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 100.0,
                scale: Some(0.02),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
                view: Some(view),
            },
        );
    }

    /// Makes a change the way the Levels panel does, through the drag steps, as one undo step.
    fn panel_change(doc: &mut Document, edit: impl FnOnce(&mut Document)) {
        crate::drag_steps::DragSteps::default().change(doc, edit);
    }

    fn panel_add(doc: &mut Document, name: &str, elevation: f64) -> Option<u64> {
        let mut id = None;
        panel_change(doc, |d| id = d.add_level(name, elevation));
        id
    }

    fn panel_remove(doc: &mut Document, id: u64) -> bool {
        let mut removed = false;
        panel_change(doc, |d| removed = d.remove_level(id));
        removed
    }

    fn view_of_level(doc: &Document, level: u64) -> u64 {
        doc.clone_view_folder("Floors")
            .unwrap()
            .views
            .iter()
            .find(|cv| cv.level == level)
            .unwrap()
            .view
    }

    #[test]
    fn three_levels_give_three_views_set_up_as_the_set_up_view() {
        let (mut doc, set_up, [ground, first, roof]) = model();
        assert_eq!(
            doc.add_clone_view_folder("Floors", set_up, &[ground, first, roof], false),
            Ok(())
        );
        let views = doc.views_in_folder("Floors");
        assert_eq!(views.len(), 3);
        let mut levels: Vec<u64> = views.iter().filter_map(|v| v.level).collect();
        levels.sort_unstable();
        assert_eq!(levels, [ground, first, roof]);
        for view in &views {
            assert_eq!(view.scale, Some(0.02));
            assert_eq!(view.hidden_layers.as_deref(), Some(&[7][..]));
            assert_eq!(view.kind, "Top");
        }
        let roof_view = doc.saved_view("Floors, Roof").unwrap();
        let cut = doc.state().levels.get(roof).unwrap().cut_height;
        assert_eq!(roof_view.target[2], 6000.0 + cut);
        assert_eq!(
            doc.add_clone_view_folder("floors", set_up, &[ground], false),
            Err(CloneViewError::NameTaken)
        );
        assert!(doc.undo(), "the folder and its views are one undo step");
        assert!(doc.clone_view_folder("Floors").is_none());
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn a_locked_set_up_view_refuses_and_makes_nothing() {
        let (mut doc, set_up, [ground, first, _]) = model();
        assert!(doc.set_view_locked("Plan", true));
        assert_eq!(
            doc.add_clone_view_folder("Floors", set_up, &[ground, first], false),
            Err(CloneViewError::ViewLocked)
        );
        assert!(doc.clone_view_folder("Floors").is_none());
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn a_new_level_with_its_view_is_one_undo_step() {
        let (mut doc, set_up, [ground, first, _]) = model();
        doc.add_clone_view_folder("Floors", set_up, &[ground, first], true)
            .unwrap();
        let views_before = doc.views().len();
        let attic = panel_add(&mut doc, "Attic", 9000.0).expect("a level");
        assert_eq!(doc.views_in_folder("Floors").len(), 3);
        assert!(doc.saved_view("Floors, Attic").is_some());
        assert!(doc.undo(), "the level and its view are one undo step");
        assert!(doc.state().levels.get(attic).is_none());
        assert!(doc.saved_view("Floors, Attic").is_none());
        assert_eq!(doc.views().len(), views_before);
        assert_eq!(doc.views_in_folder("Floors").len(), 2);
    }

    #[test]
    fn a_removed_level_with_a_placed_view_keeps_the_view_and_marks_it() {
        let (mut doc, set_up, [ground, first, _]) = model();
        doc.add_clone_view_folder("Floors", set_up, &[ground, first], false)
            .unwrap();
        let kept = view_of_level(&doc, first);
        place(&mut doc, kept);
        assert!(panel_remove(&mut doc, first));
        assert!(doc.view_by_id(kept).is_some());
        assert!(doc.view_lost_its_level(kept));
        assert_eq!(doc.view_by_id(kept).unwrap().level, Some(first));
        assert_eq!(doc.views_in_folder("Floors").len(), 2);
    }

    #[test]
    fn a_removed_level_with_an_unplaced_view_removes_both_in_one_undo_step() {
        let (mut doc, set_up, [ground, first, _]) = model();
        doc.add_clone_view_folder("Floors", set_up, &[ground, first], false)
            .unwrap();
        let gone = view_of_level(&doc, ground);
        let views_before = doc.views().len();
        assert!(panel_remove(&mut doc, ground));
        assert!(doc.view_by_id(gone).is_none());
        assert!(!doc.view_lost_its_level(gone));
        assert_eq!(doc.clone_view_folder("Floors").unwrap().views.len(), 1);
        assert!(doc.undo(), "the level and its view are one undo step");
        assert!(doc.state().levels.get(ground).is_some());
        assert!(
            doc.view_by_id(gone).is_some(),
            "one undo brings the view back"
        );
        assert_eq!(doc.views().len(), views_before);
        assert_eq!(doc.clone_view_folder("Floors").unwrap().views.len(), 2);
    }

    #[test]
    fn a_locked_view_refuses_the_removal_and_the_level_stays() {
        let (mut doc, set_up, [ground, first, _]) = model();
        doc.add_clone_view_folder("Floors", set_up, &[ground, first], false)
            .unwrap();
        assert!(doc.set_view_locked("Floors, Ground", true));
        let state_before = doc.state().clone();
        let views_before = doc.views().to_vec();
        assert!(!panel_remove(&mut doc, ground));
        assert!(doc.state() == &state_before, "nothing changed");
        assert!(doc.views() == views_before.as_slice(), "no view changed");
        assert!(doc.state().levels.get(ground).is_some());
        assert!(doc.saved_view("Floors, Ground").is_some());
    }

    #[test]
    fn deleting_a_placed_clone_view_removes_its_record_and_undo_restores_both() {
        let (mut doc, set_up, [ground, first, roof]) = model();
        doc.add_clone_view_folder("Floors", set_up, &[ground, first, roof], false)
            .unwrap();
        let roof_view = view_of_level(&doc, roof);
        let name = doc.view_by_id(roof_view).unwrap().name.clone();
        place(&mut doc, roof_view);
        assert!(doc.delete_view(&name));
        let folder = doc.clone_view_folder("Floors").unwrap();
        assert_eq!(
            folder.views.len(),
            2,
            "the record of the deleted view is gone"
        );
        assert!(folder.views.iter().all(|cv| cv.view != roof_view));
        assert!(doc.undo(), "deleting the view is one undo step");
        let folder = doc.clone_view_folder("Floors").unwrap();
        assert_eq!(folder.views.len(), 3, "undo restores the record");
        assert!(folder.views.iter().any(|cv| cv.view == roof_view));
        assert!(doc.saved_view(&name).is_some(), "undo restores the view");
    }
}
