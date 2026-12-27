//! Clone folders (spec `layouts-and-views-panels.md` §6, the owner's third answer): a folder of the
//! Views panel that holds one view for each level, all made from one set-up view. They keep the
//! set-up view's style, layers and scale, and follow the levels: a new level gets its view, a
//! renamed one renames it, and a deleted one takes its view away unless a sheet shows it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::viewpoints::Viewpoint;
use crate::{Document, SavedView};

/// A folder with one view for each level.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CloneFolder {
    /// The folder's name.
    pub folder: String,
    /// The set-up view, by its id.
    pub from: u64,
    /// The levels it makes no view for, by id. A level added later is not among them, so it gets
    /// its view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<u64>,
    /// The view of each level, both by id.
    #[serde(default)]
    pub views: BTreeMap<u64, u64>,
    /// The views of deleted levels, by level, for when an undo brings the level back. Saved, so a view someone
    /// set up is not lost when the file is closed. Files leave out an empty map.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) put_away: BTreeMap<u64, SavedView>,
}

/// Two are the same when the file keeps the same of both, whatever they have put away.
impl PartialEq for CloneFolder {
    fn eq(&self, other: &Self) -> bool {
        let kept = |c: &Self| (c.from, c.left_out.clone(), c.views.clone());
        self.folder == other.folder && kept(self) == kept(other)
    }
}

/// What the file keeps of the Views panel beside the views themselves.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct ViewExtras {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) clone_folders: Vec<CloneFolder>,
}

impl ViewExtras {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Why a clone folder was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneError {
    /// It has no name.
    NoName,
    /// Another folder has the name.
    NameTaken,
    /// There is no set-up view with that id, or it is itself made by a clone folder.
    NoView,
    /// There is no clone folder with that name.
    NoFolder,
}

impl Document {
    /// The clone folders, oldest first.
    #[must_use]
    pub fn clone_folders(&self) -> &[CloneFolder] {
        &self.state.view_extras.clone_folders
    }

    /// The clone folder called `name`, if that folder is one.
    #[must_use]
    pub fn clone_folder(&self, name: &str) -> Option<&CloneFolder> {
        self.clone_folders()
            .iter()
            .find(|c| c.folder.eq_ignore_ascii_case(name))
    }

    /// The clone folder that made a view, and the level the view is of.
    #[must_use]
    pub fn clone_of_view(&self, view: u64) -> Option<(&CloneFolder, u64)> {
        self.clone_folders().iter().find_map(|clones| {
            let level = clones.views.iter().find(|(_, made)| **made == view)?.0;
            Some((clones, *level))
        })
    }

    /// Makes a clone folder of one view for each of `levels`, by id, from the view `from`.
    pub fn add_clone_folder(
        &mut self,
        name: &str,
        from: u64,
        levels: &[u64],
    ) -> Result<(), CloneError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CloneError::NoName);
        }
        if self
            .view_folders()
            .iter()
            .any(|f| f.eq_ignore_ascii_case(name))
        {
            return Err(CloneError::NameTaken);
        }
        self.set_up_view(from)?;
        let left_out = self.levels_beside(levels);
        self.state.view_extras.clone_folders.push(CloneFolder {
            folder: name.to_owned(),
            from,
            left_out,
            views: BTreeMap::new(),
            put_away: BTreeMap::new(),
        });
        self.follow_levels();
        Ok(())
    }

    /// Gives a clone folder another set-up view or other levels.
    pub fn change_clone_folder(
        &mut self,
        name: &str,
        from: u64,
        levels: &[u64],
    ) -> Result<(), CloneError> {
        self.set_up_view(from)?;
        let left_out = self.levels_beside(levels);
        let clones = self
            .view_extras
            .clone_folders
            .iter_mut()
            .find(|c| c.folder.eq_ignore_ascii_case(name))
            .ok_or(CloneError::NoName)?;
        clones.from = from;
        clones.left_out = left_out;
        self.follow_levels();
        Ok(())
    }

    /// Deletes a clone folder with the views it made. Details showing them keep their picture.
    pub fn delete_clone_folder(&mut self, name: &str) {
        let Some(place) = self
            .clone_folders()
            .iter()
            .position(|c| c.folder.eq_ignore_ascii_case(name))
        else {
            return;
        };
        let clones = self.state.view_extras.clone_folders.remove(place);
        for view in clones.views.values() {
            self.delete_view_by_id(*view);
        }
        self.delete_view_folder(&clones.folder);
    }

    /// The views of a clone folder whose level is gone: they stay until they are asked to go.
    #[must_use]
    pub fn gone_copies(&self, folder: &str) -> Vec<u64> {
        let Some(clones) = self.clone_folder(folder) else {
            return Vec::new();
        };
        clones
            .views
            .iter()
            .filter(|(level, _)| self.state.levels.get(**level).is_none())
            .map(|(_, view)| *view)
            .collect()
    }

    /// Removes the views of a clone folder whose level is gone, as asked. Returns how many went.
    pub fn delete_gone_copies(&mut self, folder: &str) -> usize {
        let gone = self.gone_copies(folder);
        let Some(place) = self
            .clone_folders()
            .iter()
            .position(|c| c.folder.eq_ignore_ascii_case(folder))
        else {
            return 0;
        };
        for view in &gone {
            self.delete_view_by_id(*view);
        }
        self.state.view_extras.clone_folders[place]
            .views
            .retain(|_, view| !gone.contains(&*view));
        gone.len()
    }

    /// The names of the views a change of `levels` would take out of the folder `name` that sit on
    /// sheets. The change asks before it removes them.
    #[must_use]
    pub fn clone_views_on_sheets(&self, name: &str, levels: &[u64]) -> Vec<String> {
        let Some(clones) = self.clone_folder(name) else {
            return Vec::new();
        };
        let left_out = self.levels_beside(levels);
        clones
            .views
            .iter()
            .filter(|(level, _)| left_out.contains(level))
            .filter(|(_, view)| !self.sheets_using_view(**view).is_empty())
            .filter_map(|(_, view)| self.view_by_id(*view))
            .map(|view| view.name.clone())
            .collect()
    }

    /// Changes a clone folder's set-up view and its levels. The view of a level taken out is
    /// removed; one that sits on a sheet is removed only when `remove_on_sheets` is set, and
    /// otherwise stays as an ordinary view. A level put back is made as the folder makes them.
    pub fn change_clone_folder(
        &mut self,
        name: &str,
        from: u64,
        levels: &[u64],
        remove_on_sheets: bool,
    ) -> Result<(), CloneError> {
        let Some(place) = self
            .clone_folders()
            .iter()
            .position(|c| c.folder.eq_ignore_ascii_case(name))
        else {
            return Err(CloneError::NoFolder);
        };
        self.set_up_view(from)?;
        let left_out = self.levels_beside(levels);
        let taken_out: Vec<(u64, u64)> = self.view_extras.clone_folders[place]
            .views
            .iter()
            .filter(|(level, _)| left_out.contains(level))
            .map(|(level, view)| (*level, *view))
            .collect();
        for (level, view) in taken_out {
            if remove_on_sheets || self.sheets_using_view(view).is_empty() {
                self.delete_view_by_id(view);
            }
            self.view_extras.clone_folders[place].views.remove(&level);
        }
        let clones = &mut self.view_extras.clone_folders[place];
        clones.from = from;
        clones.left_out = left_out;
        self.follow_levels();
        Ok(())
    }

    /// Brings every clone folder up to date with the levels and with its set-up view. Returns
    /// whether anything changed. Every change of a level, undone ones too, and of a set-up view
    /// ends with it.
    pub fn follow_levels(&mut self) -> bool {
        if self.state.view_extras.clone_folders.is_empty() {
            return false;
        }
        let levels: Vec<(u64, String, f64)> = self
            .state
            .levels
            .highest_first()
            .iter()
            .rev()
            .map(|level| (level.id, level.name.clone(), level.elevation))
            .collect();
        let mut changed = false;
        for place in 0..self.state.view_extras.clone_folders.len() {
            changed |= self.follow_in(place, &levels);
        }
        changed
    }

    fn follow_in(&mut self, place: usize, levels: &[(u64, String, f64)]) -> bool {
        let clones = self.state.view_extras.clone_folders[place].clone();
        // Without its set-up view the folder keeps the views it has.
        let Some(base) = self.view_by_id(clones.from).cloned() else {
            return false;
        };
        let (mut views, mut put_away) = (clones.views.clone(), clones.put_away.clone());
        let mut changed = false;
        for (level, name, height) in levels {
            if clones.left_out.contains(level) {
                continue;
            }
            let wanted = format!("{}, {name}", clones.folder);
            if let Some(back) = put_away.remove(level)
                && self.view_by_id(back.id).is_none()
            {
                // The same view again, so the sheets and the annotation that had it have it back.
                views.insert(*level, back.id);
                let name = self.free_view_name(&back.name);
                self.save_view(SavedView { name, ..back });
                changed = true;
            }
            let held = views.get(level).and_then(|id| self.view_by_id(*id));
            let view = clone_of(&base, held, &clones.folder, *height);
            let id = match held {
                Some(held) => {
                    let id = held.id;
                    if *held != view {
                        self.put_view(view);
                        changed = true;
                    }
                    if self
                        .view_by_id(id)
                        .is_some_and(|v| v.name != wanted && self.saved_view(&wanted).is_none())
                    {
                        self.rename_view_by_id(id, &wanted);
                        changed = true;
                    }
                    id
                }
                None => {
                    changed = true;
                    let name = self.free_view_name(&wanted);
                    self.save_view(SavedView { name, ..view });
                    self.views().last().map_or(0, |v| v.id)
                }
            };
            views.insert(*level, id);
            let from = Viewpoint::Level(*level);
            if self.viewpoint_of(id) != Some(&from) {
                self.set_viewpoint(id, Some(from));
            }
        }
        let gone: Vec<(u64, u64)> = views
            .iter()
            // A level that is gone keeps its view, as a sheet's drawing may need it; it goes only when asked.
            .filter(|(level, _)| clones.left_out.contains(level))
            .map(|(level, view)| (*level, *view))
            .collect();
        for (level, view) in gone {
            // A view a sheet shows stays until it is taken off, so no drawing empties by itself.
            if self.sheets_using_view(view).is_empty() {
                put_away.extend(self.view_by_id(view).map(|kept| (level, kept.clone())));
                self.delete_view_by_id(view);
                views.remove(&level);
                changed = true;
            }
        }
        let kept = &mut self.state.view_extras.clone_folders[place];
        (kept.views, kept.put_away) = (views, put_away);
        changed
    }

    fn set_up_view(&self, from: u64) -> Result<(), CloneError> {
        let found = self.view_by_id(from).is_some() && self.clone_of_view(from).is_none();
        found.then_some(()).ok_or(CloneError::NoView)
    }

    /// The levels that are not in `levels`.
    fn levels_beside(&self, levels: &[u64]) -> Vec<u64> {
        self.state
            .levels
            .highest_first()
            .iter()
            .map(|level| level.id)
            .filter(|id| !levels.contains(id))
            .collect()
    }
}

/// The view of one level: the set-up view at that level's height, keeping where `held` was panned
/// to when it is already there.
fn clone_of(base: &SavedView, held: Option<&SavedView>, folder: &str, height: f64) -> SavedView {
    let at = held.unwrap_or(base);
    SavedView {
        id: held.map_or(0, |view| view.id),
        name: at.name.clone(),
        folder: Some(folder.to_owned()),
        crop: at.crop,
        target: [at.target[0], at.target[1], height],
        distance: at.distance,
        locked: held.is_some_and(|view| view.locked),
        ..base.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str, scale: f64) -> SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name, "kind": "Top", "target": [1.0, 2.0, 0.0], "yaw": 0.0, "pitch": 0.0,
            "distance": 5.0, "parallel": true, "scale": scale,
        }))
        .unwrap()
    }

    /// A model with two levels and a set-up view: the document, the view and the levels.
    fn two_levels() -> (Document, u64, [u64; 2]) {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 0.01));
        let from = doc.saved_view("Plan").unwrap().id;
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("Level 1", 3000.0).unwrap();
        (doc, from, [ground, first])
    }

    fn names(doc: &Document, folder: &str) -> Vec<String> {
        let views = doc.views_in_folder(Some(folder));
        views.iter().map(|v| v.name.clone()).collect()
    }

    #[test]
    fn a_clone_folder_makes_one_view_for_each_level_and_follows_them() {
        let (mut doc, from, [ground, first]) = two_levels();
        doc.add_clone_folder("Area plans", from, &[ground, first])
            .unwrap();
        assert_eq!(
            names(&doc, "Area plans"),
            ["Area plans, Ground floor", "Area plans, Level 1"]
        );
        let upper = doc.saved_view("Area plans, Level 1").unwrap();
        assert_eq!(upper.target, [1.0, 2.0, 3000.0]);
        assert_eq!(doc.viewpoint_of(upper.id), Some(&Viewpoint::Level(first)));
        assert!(!doc.follow_levels(), "nothing to do the second time");
        // A new level, a renamed one and a deleted one.
        doc.add_level("Roof", 6000.0).unwrap();
        doc.rename_level(first, "First floor");
        doc.remove_level(ground);
        assert!(!doc.follow_levels(), "each change was followed at once");
        assert_eq!(
            names(&doc, "Area plans"),
            ["Area plans, First floor", "Area plans, Roof"]
        );
    }

    #[test]
    fn the_views_keep_the_set_up_views_scale_and_their_own_place() {
        let (mut doc, from, [ground, _]) = two_levels();
        doc.add_clone_folder("Area plans", from, &[ground]).unwrap();
        assert_eq!(names(&doc, "Area plans").len(), 1);
        let mut moved = doc.saved_view("Area plans, Ground floor").unwrap().clone();
        moved.target = [50.0, 60.0, 0.0];
        doc.save_view(moved);
        let mut base = doc.view_by_id(from).unwrap().clone();
        base.scale = Some(0.02);
        doc.save_view(base);
        let clone = doc.saved_view("Area plans, Ground floor").unwrap();
        assert_eq!(clone.scale, Some(0.02));
        assert_eq!(clone.target, [50.0, 60.0, 0.0]);
    }

    #[test]
    fn a_view_on_a_sheet_outlives_its_level() {
        let (mut doc, from, [ground, first]) = two_levels();
        doc.add_clone_folder("Area plans", from, &[ground, first])
            .unwrap();
        let view = doc.saved_view("Area plans, Level 1").unwrap().id;
        let paper = crate::layouts::PaperUnit::Millimetres;
        let sheet = doc.add_layout_sized("A-101".to_owned(), [297.0, 210.0], paper);
        doc.place_view_in_free_space(view, sheet, None, None)
            .unwrap();
        doc.remove_level(first);
        assert!(doc.view_by_id(view).is_some());
        assert_eq!(doc.sheets_using_view(view), vec![sheet]);
        assert_eq!(doc.details_on(sheet).len(), 1);
        doc.delete_layout(sheet);
        doc.follow_levels();
        assert_eq!(doc.gone_copies("Area plans"), vec![view]);
        assert_eq!(doc.delete_gone_copies("Area plans"), 1);
        assert!(doc.view_by_id(view).is_none());
    }

    #[test]
    fn one_undo_takes_back_a_new_level_with_its_view() {
        let (mut doc, from, levels) = two_levels();
        doc.add_clone_folder("Plans", from, &levels).unwrap();
        let before = doc.state().clone();
        doc.add_level("Roof", 6000.0).unwrap();
        doc.record_change(before);
        let roof = doc.saved_view("Plans, Roof").unwrap().id;
        assert!(doc.undo());
        assert_eq!(doc.state().levels.highest_first().len(), 2);
        assert_eq!(names(&doc, "Plans").len(), 2);
        assert!(doc.redo());
        assert_eq!(doc.saved_view("Plans, Roof").unwrap().id, roof);
        assert!(!doc.follow_levels());
    }

    #[test]
    fn undoing_a_deleted_level_brings_back_the_same_view_where_it_was() {
        let (mut doc, from, [ground, first]) = two_levels();
        doc.add_clone_folder("Plans", from, &[ground, first])
            .unwrap();
        let mut panned = doc.saved_view("Plans, Level 1").unwrap().clone();
        panned.target = [70.0, 80.0, 3000.0];
        doc.save_view(panned.clone());
        let before = doc.state().clone();
        assert!(doc.remove_level(first));
        doc.record_change(before);
        assert_eq!(
            doc.saved_view("Plans, Level 1"),
            Some(&panned),
            "a view of a level that is gone stays"
        );
        assert!(doc.undo());
        assert_eq!(doc.saved_view("Plans, Level 1"), Some(&panned));
        assert_eq!(doc.viewpoint_of(panned.id), Some(&Viewpoint::Level(first)));
    }

    #[test]
    fn it_is_refused_without_a_name_or_a_view_and_deleted_with_its_views() {
        let (mut doc, from, levels) = two_levels();
        assert_eq!(
            doc.add_clone_folder(" ", from, &levels),
            Err(CloneError::NoName)
        );
        assert_eq!(
            doc.add_clone_folder("Plans", 99, &levels),
            Err(CloneError::NoView)
        );
        doc.add_clone_folder("Plans", from, &levels).unwrap();
        assert_eq!(
            doc.add_clone_folder("plans", from, &levels),
            Err(CloneError::NameTaken)
        );
        // One made by a clone folder cannot set another up.
        let made = doc.saved_view("Plans, Level 1").unwrap().id;
        assert_eq!(
            doc.add_clone_folder("More", made, &levels),
            Err(CloneError::NoView)
        );
        doc.delete_clone_folder("Plans");
        assert_eq!(doc.views().len(), 1);
        assert!(doc.view_folders().is_empty() && doc.clone_folders().is_empty());
    }

    #[test]
    fn a_renamed_folder_keeps_its_views_in_step_and_the_file_keeps_it() {
        let (mut doc, from, levels) = two_levels();
        doc.add_clone_folder("Plans", from, &levels).unwrap();
        assert!(doc.rename_view_folder("Plans", "Client"));
        assert_eq!(
            names(&doc, "Client"),
            ["Client, Ground floor", "Client, Level 1"]
        );
        let folder = std::env::temp_dir().join(format!("curva-clones-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("clones.curva");
        doc.save(&path).unwrap();
        let mut back = Document::open(&path).unwrap();
        assert_eq!(back.clone_folders(), doc.clone_folders());
        assert!(!back.follow_levels(), "it opens in step");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// A file saved without clone folders opens with none, as before they were kept.
    #[test]
    fn a_file_without_clone_folders_opens_with_none() {
        let folder = std::env::temp_dir().join("curva-clone-folders-plain");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("plain.curva");
        Document::default().save(&path).unwrap();
        let back = Document::open(&path).unwrap();
        assert!(back.clone_folders().is_empty());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The copy of a level that is gone stays, listed as one, until it is asked to go.
    #[test]
    fn a_gone_levels_copy_stays_until_it_is_asked_to_go() {
        let (mut doc, from, levels) = two_levels();
        doc.add_clone_folder("Copies", from, &levels).unwrap();
        let copy = doc.clone_folder("Copies").unwrap().views[&levels[0]];
        assert!(doc.remove_level(levels[0]));
        assert!(doc.view_by_id(copy).is_some(), "the copy stays");
        assert_eq!(doc.gone_copies("Copies"), vec![copy]);
        assert_eq!(doc.delete_gone_copies("Copies"), 1);
        assert!(doc.view_by_id(copy).is_none());
        assert!(doc.gone_copies("Copies").is_empty());
    }

    #[test]
    fn a_new_level_brings_a_view_that_one_undo_takes_back_and_a_removed_level_keeps_its_view() {
        let (mut doc, from, [ground, first]) = two_levels();
        let second = doc.add_level("Level 2", 6000.0).unwrap();
        doc.add_clone_folder("Plans", from, &[ground, first, second])
            .unwrap();
        assert_eq!(names(&doc, "Plans").len(), 3);

        // Adding a fourth level makes its view.
        let before = doc.state().clone();
        let roof = doc.add_level("Roof", 9000.0).unwrap();
        doc.record_change(before);
        assert!(doc.saved_view("Plans, Roof").is_some());
        assert_eq!(names(&doc, "Plans").len(), 4);

        // One undo takes the level and its view back.
        assert!(doc.undo());
        assert!(doc.saved_view("Plans, Roof").is_none());
        assert_eq!(names(&doc, "Plans").len(), 3);
        assert!(doc.state().levels.get(roof).is_none());

        // Removing a level keeps its view, and the view stays in the folder's list.
        let kept = doc.clone_folder("Plans").unwrap().views[&first];
        assert!(doc.remove_level(first));
        assert!(doc.view_by_id(kept).is_some());
        assert!(names(&doc, "Plans").contains(&"Plans, Level 1".to_owned()));
    }

    /// A folder over both levels, with the upper level's view placed on a sheet.
    fn folder_with_a_view_on_a_sheet() -> (Document, u64, u64, u64, u64) {
        let (mut doc, from, [ground, first]) = two_levels();
        doc.add_clone_folder("Area plans", from, &[ground, first])
            .unwrap();
        let upper = doc.saved_view("Area plans, Level 1").unwrap().id;
        let paper = crate::layouts::PaperUnit::Millimetres;
        let sheet = doc.add_layout_sized("A-101".to_owned(), [297.0, 210.0], paper);
        doc.place_view_in_free_space(upper, sheet, None, None)
            .unwrap();
        (doc, from, ground, first, upper)
    }

    #[test]
    fn a_level_taken_out_asks_about_its_view_on_a_sheet_and_removes_it_when_told() {
        let (mut doc, from, ground, _, upper) = folder_with_a_view_on_a_sheet();
        assert_eq!(
            doc.clone_views_on_sheets("Area plans", &[ground]),
            ["Area plans, Level 1"]
        );
        doc.change_clone_folder("Area plans", from, &[ground], true)
            .unwrap();
        assert!(doc.view_by_id(upper).is_none());
        assert!(doc.saved_view("Area plans, Ground floor").is_some());
    }

    #[test]
    fn a_view_on_a_sheet_stays_when_its_level_is_taken_out_and_told_to_keep_it() {
        let (mut doc, from, ground, _, upper) = folder_with_a_view_on_a_sheet();
        doc.change_clone_folder("Area plans", from, &[ground], false)
            .unwrap();
        assert!(doc.view_by_id(upper).is_some());
        assert_eq!(doc.sheets_using_view(upper).len(), 1);
    }

    #[test]
    fn a_view_not_on_a_sheet_goes_when_its_level_is_taken_out() {
        let (mut doc, from, _, first, _) = folder_with_a_view_on_a_sheet();
        let ground_view = doc.saved_view("Area plans, Ground floor").unwrap().id;
        assert!(doc.clone_views_on_sheets("Area plans", &[first]).is_empty());
        doc.change_clone_folder("Area plans", from, &[first], false)
            .unwrap();
        assert!(doc.view_by_id(ground_view).is_none());
        assert!(doc.saved_view("Area plans, Level 1").is_some());
    }
}
