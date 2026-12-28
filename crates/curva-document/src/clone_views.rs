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
fn make_view(doc: &mut Document, base: &SavedView, folder: &str, level: &Level) -> Option<u64> {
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

    /// Whether a sheet of a clone sheet folder shows the view with this id, so the view is placed
    /// on a layout.
    #[must_use]
    pub fn view_is_placed(&self, view: u64) -> bool {
        self.clone_sheet_folders()
            .iter()
            .flat_map(|folder| &folder.sheets)
            .any(|sheet| sheet.view == view)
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
