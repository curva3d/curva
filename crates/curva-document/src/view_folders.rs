//! The Views panel's logic, apart from its drawing (spec `layouts-and-views-panels.md`): the
//! folders that hold saved views (kept while empty), moving a view between them, duplicating a
//! view, clone folders that make one view per level, and the link from a detail to the view it
//! shows. Names match ignoring case, as saved views do.

use super::{Document, SavedView};

/// The folder a new view goes in when none is given, by its kind (spec §2.2): 3D for the cameras,
/// then Plans, Sections and Elevations for the cuts. The app saves a plan as `Top`.
pub fn default_folder(kind: &str) -> Option<&'static str> {
    match kind {
        "Perspective" | "Parallel" => Some("3D"),
        "Plan" | "Top" => Some("Plans"),
        "Section" => Some("Sections"),
        "Elevation" => Some("Elevations"),
        _ => None,
    }
}

impl Document {
    /// Saves a view the user made: unless it has a folder or replaces one of the same name, it
    /// goes in the folder of its kind (`default_folder`). Files and clone folders keep theirs.
    pub fn save_new_view(&mut self, mut view: SavedView) {
        if view.folder.is_none() && self.saved_view(&view.name).is_none() {
            view.folder = default_folder(&view.kind).map(str::to_owned);
        }
        self.save_view(view);
    }
}

/// Why a pan or a turn of a detail did not change its view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewChangeError {
    /// The detail shows its own camera, not a saved view; it changes as it did before.
    NotLinked,
    /// The detail or the view it shows is locked.
    Locked,
    /// The detail's link names a view that is no longer saved.
    MissingView,
}

/// Whether a view's folder is the one asked for; `None` is the views in no folder.
fn same_folder(held: Option<&str>, asked: Option<&str>) -> bool {
    match (held, asked) {
        (None, None) => true,
        (Some(held), Some(asked)) => held.eq_ignore_ascii_case(asked),
        _ => false,
    }
}

/// A folder name as the panel keeps it: trimmed, and `None` when nothing is left.
fn tidy(folder: Option<&str>) -> Option<String> {
    folder
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .map(str::to_owned)
}

impl Document {
    /// The folders saved views are listed in, sorted by name: those kept while empty, and those
    /// views name.
    #[must_use]
    pub fn view_folders(&self) -> Vec<String> {
        let mut folders = self.state.view_folders.clone();
        folders.extend(self.views.iter().filter_map(|v| tidy(v.folder.as_deref())));
        folders.sort_by_key(|f| f.to_lowercase());
        folders.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        folders
    }

    /// Adds an empty folder. False if the name is empty or a folder has it already.
    pub fn create_view_folder(&mut self, name: &str) -> bool {
        let Some(name) = tidy(Some(name)) else {
            return false;
        };
        if self
            .view_folders()
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&name))
        {
            return false;
        }
        self.state.view_folders.push(name);
        true
    }

    /// Keeps every folder views name in the list, so moving the last view out of one leaves it
    /// there, empty, and keeps `extra` as well.
    fn remember_folders(&mut self, extra: Option<&str>) {
        let mut names = self.view_folders();
        names.extend(extra.map(str::to_owned));
        for name in names {
            if !self
                .state
                .view_folders
                .iter()
                .any(|f| f.eq_ignore_ascii_case(&name))
            {
                self.state.view_folders.push(name);
            }
        }
    }

    /// The views in a folder, or in no folder when `folder` is `None`, oldest first.
    #[must_use]
    pub fn views_in_folder(&self, folder: Option<&str>) -> Vec<&SavedView> {
        self.views
            .iter()
            .filter(|v| same_folder(v.folder.as_deref(), folder))
            .collect()
    }

    /// Moves a view into a folder, or out of every folder when `folder` is `None`. False if there
    /// is no view with that name.
    pub fn move_view(&mut self, name: &str, folder: Option<&str>) -> bool {
        let folder = tidy(folder);
        if self.saved_view(name).is_none() {
            return false;
        }
        self.remember_folders(folder.as_deref());
        if let Some(view) = self
            .views
            .iter_mut()
            .find(|v| v.name.eq_ignore_ascii_case(name))
        {
            view.folder = folder;
        }
        true
    }

    /// Saves a copy of a view under a new name in the same folder, and returns that name: "A copy",
    /// then "A copy 2" and so on while taken. `None` if there is no view called `name`.
    pub fn duplicate_view(&mut self, name: &str) -> Option<String> {
        let original = self.saved_view(name)?.clone();
        let base = format!("{} copy", original.name);
        let mut candidate = base.clone();
        let mut number = 2;
        while self.saved_view(&candidate).is_some() {
            candidate = format!("{base} {number}");
            number += 1;
        }
        let original_id = original.id;
        let mut copy = original;
        copy.id = 0;
        copy.name.clone_from(&candidate);
        self.save_view(copy);
        // The copy looks from the same viewpoint as the original.
        if let (Some(viewpoint), Some(id)) = (
            self.viewpoint_of(original_id).cloned(),
            self.saved_view(&candidate).map(|v| v.id),
        ) {
            self.state.view_viewpoints.insert(id, viewpoint);
        }
        Some(candidate)
    }

    /// Renames a folder, moving its views along. False if no folder has the name `old`, the new
    /// name is empty, or it is another folder's name.
    pub fn rename_view_folder(&mut self, old: &str, new: &str) -> bool {
        let Some(new) = tidy(Some(new)) else {
            return false;
        };
        let folders = self.view_folders();
        let exists = folders.iter().any(|f| f.eq_ignore_ascii_case(old));
        let taken = folders
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&new) && !f.eq_ignore_ascii_case(old));
        if !exists || taken {
            return false;
        }
        self.remember_folders(None);
        for name in &mut self.state.view_folders {
            if name.eq_ignore_ascii_case(old) {
                name.clone_from(&new);
            }
        }
        for clones in &mut self.view_extras.clone_folders {
            if clones.folder.eq_ignore_ascii_case(old) {
                clones.folder.clone_from(&new);
            }
        }
        for view in &mut self.views {
            if same_folder(view.folder.as_deref(), Some(old)) {
                view.folder = Some(new.clone());
            }
        }
        self.follow_levels();
        true
    }

    /// Deletes a folder but keeps its views, which move to no folder. Returns how many moved.
    pub fn delete_view_folder(&mut self, folder: &str) -> usize {
        self.state
            .view_folders
            .retain(|f| !f.eq_ignore_ascii_case(folder));
        let mut moved = 0;
        for view in &mut self.views {
            if same_folder(view.folder.as_deref(), Some(folder)) {
                view.folder = None;
                moved += 1;
            }
        }
        moved
    }

    /// Makes a detail show a saved view (by its id), or its own camera again (`None`). False if no
    /// detail has that frame, or no view has that id.
    pub fn link_detail_to_view(&mut self, frame: u64, view: Option<u64>) -> bool {
        let detail_exists = self
            .state
            .layouts
            .iter()
            .any(|l| l.details.iter().any(|d| d.frame == frame));
        if !detail_exists {
            return false;
        }
        match view {
            Some(id) if self.view_by_id(id).is_some() => {
                self.state.detail_views.insert(frame, id);
            }
            Some(_) => return false,
            None => {
                self.state.detail_views.remove(&frame);
            }
        }
        // The view that was on this frame is off the sheet, and the new one is on it: the marks
        // show each one's sheet.
        self.redraw_section_marks();
        true
    }

    /// The saved view a detail shows, if it shows one.
    #[must_use]
    pub fn detail_view(&self, frame: u64) -> Option<&SavedView> {
        let id = *self.state.detail_views.get(&frame)?;
        self.view_by_id(id)
    }

    /// Changes the saved view a detail shows, as a pan or a turn of that detail does. Every other
    /// detail showing the view follows it. Returns how many other details follow, for the notice.
    /// Refused when the detail or the view is locked, and when the detail shows its own camera.
    pub fn change_linked_view(
        &mut self,
        frame: u64,
        change: impl FnOnce(&mut SavedView),
    ) -> Result<usize, ViewChangeError> {
        let id = *self
            .state
            .detail_views
            .get(&frame)
            .ok_or(ViewChangeError::NotLinked)?;
        let detail_locked = self
            .state
            .layouts
            .iter()
            .flat_map(|l| l.details.iter())
            .any(|d| d.frame == frame && d.locked);
        let view = self
            .views
            .iter_mut()
            .find(|v| v.id == id)
            .ok_or(ViewChangeError::MissingView)?;
        if detail_locked || view.locked {
            return Err(ViewChangeError::Locked);
        }
        change(view);
        Ok(self
            .state
            .detail_views
            .iter()
            .filter(|(other, held)| **held == id && **other != frame)
            .count())
    }

    /// The layouts with a detail showing this view (by its id), in their order.
    #[must_use]
    pub fn sheets_using_view(&self, id: u64) -> Vec<u64> {
        // A detail whose frame was deleted is gone from the sheet, though its record is kept.
        let framed = |frame: u64| self.state.object(frame).is_some();
        self.state
            .layouts
            .iter()
            .filter(|l| {
                l.details
                    .iter()
                    .any(|d| self.state.detail_views.get(&d.frame) == Some(&id) && framed(d.frame))
            })
            .map(|l| l.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::{Detail, paper_size};

    fn view(name: &str, folder: Option<&str>) -> SavedView {
        SavedView {
            id: 0,
            look: None,
            display: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: folder.map(str::to_owned),
            scale: None,
        }
    }

    fn detail(frame: u64) -> Detail {
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0, 0.0, 0.0],
            distance: 5.0,
            scale: Some(0.02),
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }
    }

    #[test]
    fn folders_are_listed_once_sorted_and_views_are_found_in_them() {
        let mut doc = Document::default();
        doc.save_view(view("A", Some("Client")));
        doc.save_view(view("B", Some("client")));
        doc.save_view(view("C", Some("Construction")));
        doc.save_view(view("D", None));
        assert_eq!(doc.view_folders(), vec!["Client", "Construction"]);
        assert_eq!(doc.views_in_folder(Some("CLIENT")).len(), 2);
        assert_eq!(doc.views_in_folder(None).len(), 1);
    }

    #[test]
    fn a_new_view_goes_in_the_folder_of_its_kind_and_a_replaced_one_keeps_its_own() {
        let mut doc = Document::default();
        let mut section = view("Section A", None);
        section.kind = "Section".to_owned();
        doc.save_new_view(section.clone());
        assert_eq!(
            doc.saved_view("Section A").unwrap().folder.as_deref(),
            Some("Sections")
        );
        assert!(doc.move_view("Section A", None));
        doc.save_new_view(section);
        assert_eq!(
            doc.saved_view("Section A").unwrap().folder,
            None,
            "a view moved out stays out"
        );
        doc.save_new_view(view("Top A", None));
        assert_eq!(
            doc.saved_view("Top A").unwrap().folder.as_deref(),
            Some("Plans")
        );
    }

    #[test]
    fn a_view_moves_between_folders_and_out_of_them() {
        let mut doc = Document::default();
        doc.save_view(view("A", None));
        assert!(doc.move_view("a", Some("  Client ")));
        assert_eq!(
            doc.saved_view("A").unwrap().folder.as_deref(),
            Some("Client")
        );
        assert!(doc.move_view("A", Some("   ")));
        assert_eq!(doc.saved_view("A").unwrap().folder, None);
        assert!(!doc.move_view("Missing", Some("Client")));
    }

    #[test]
    fn an_emptied_folder_stays_until_it_is_deleted() {
        let mut doc = Document::default();
        doc.save_view(view("A", Some("Client")));
        assert!(doc.move_view("A", None));
        assert_eq!(doc.view_folders(), vec!["Client"]);
        assert!(doc.create_view_folder("Plans"));
        assert!(!doc.create_view_folder("plans"));
        assert_eq!(doc.delete_view_folder("client"), 0);
        assert_eq!(doc.view_folders(), vec!["Plans"]);
    }

    #[test]
    fn duplicates_are_named_in_turn_and_keep_their_folder() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", Some("Client")));
        assert_eq!(doc.duplicate_view("Plan").as_deref(), Some("Plan copy"));
        assert_eq!(doc.duplicate_view("plan").as_deref(), Some("Plan copy 2"));
        assert_eq!(doc.duplicate_view("Missing"), None);
        assert_eq!(doc.views_in_folder(Some("Client")).len(), 3);
    }

    #[test]
    fn a_folder_renames_with_its_views_and_refuses_a_taken_name() {
        let mut doc = Document::default();
        doc.save_view(view("A", Some("Client")));
        doc.save_view(view("B", Some("Plans")));
        assert!(!doc.rename_view_folder("Client", "plans"));
        assert!(!doc.rename_view_folder("Client", "  "));
        assert!(doc.rename_view_folder("Client", "Owner"));
        assert_eq!(doc.views_in_folder(Some("Owner")).len(), 1);
        assert!(!doc.rename_view_folder("Client", "Owner"));
    }

    #[test]
    fn deleting_a_folder_keeps_its_views_unfiled() {
        let mut doc = Document::default();
        doc.save_view(view("A", Some("Client")));
        doc.save_view(view("B", Some("Client")));
        assert_eq!(doc.delete_view_folder("client"), 2);
        assert_eq!(doc.views().len(), 2);
        assert!(doc.view_folders().is_empty());
    }

    #[test]
    fn a_dropped_view_becomes_a_detail_showing_it_and_an_unknown_one_places_nothing() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", None));
        let view_id = doc.saved_view("Plan").unwrap().id;
        let layout = doc.add_layout_sized(
            "A-101".to_owned(),
            [297.0, 210.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        let frame = doc
            .place_view_in_free_space(view_id, layout, Some([60.0, 50.0]), None)
            .expect("a view on a layout places")
            .frame;
        assert_eq!(
            doc.detail_view(frame).map(|v| v.name.as_str()),
            Some("Plan")
        );
        assert_eq!(doc.sheets_using_view(view_id), vec![layout]);
        assert_eq!(doc.details_on(layout).len(), 1);
        // A view can sit on several sheets: the panel
        // lists every one, and each detail shows the view.
        let other_sheet = doc.add_layout_sized(
            "A-103".to_owned(),
            [297.0, 210.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        assert!(
            doc.place_view_in_free_space(view_id, other_sheet, None, None)
                .is_ok()
        );
        assert_eq!(doc.sheets_using_view(view_id), vec![layout, other_sheet]);
        // A view that is not there places nothing.
        assert_eq!(
            doc.place_view_in_free_space(999_999, layout, None, None),
            Err(crate::sheet_placement::PlaceError::NoView)
        );
        // Another view near the first one's spot goes to the first clear space instead.
        doc.save_view(view("Section A", None));
        let other = doc.saved_view("Section A").unwrap().id;
        let second = doc
            .place_view_in_free_space(other, layout, Some([60.0, 50.0]), None)
            .expect("a clear space is found")
            .frame;
        assert_ne!(second, frame);
    }

    /// The next smaller scale rather than a cropped view, as in the interface plan
    /// (`ui-frame.md` §7e).
    #[test]
    fn a_view_too_big_for_the_sheet_takes_the_next_smaller_scale() {
        let mut doc = Document::default();
        let mut big = view("Big", None);
        big.scale = Some(0.02);
        doc.save_view(big);
        let view_id = doc.saved_view("Big").unwrap().id;
        let layout = doc.add_layout_sized(
            "A-102".to_owned(),
            [297.0, 210.0],
            crate::layouts::PaperUnit::Millimetres,
        );
        // 15 metres at 1:50 is 300 paper millimetres high: taller than an A4 sheet.
        let shows = Some([20_000.0, 15_000.0]);
        let placed = doc
            .place_view_in_free_space(view_id, layout, None, shows)
            .expect("it fits at 1:100");
        assert_eq!((placed.scale, placed.smaller), (Some(0.01), true));
        let detail = doc.details_on(layout);
        let (found, [low, high]) = &detail[0];
        assert_eq!(found.scale, Some(0.01));
        assert!(high[1] - low[1] >= 150.0, "all of it is in the frame");
        assert!(
            high[1] <= 210.0 && low[1] >= 0.0,
            "the frame fits the sheet"
        );
        // The view itself keeps its scale.
        assert_eq!(doc.view_by_id(view_id).unwrap().scale, Some(0.02));
    }

    #[test]
    fn views_get_ids_that_are_not_reused_and_survive_a_rename() {
        let mut doc = Document::default();
        doc.save_view(view("A", None));
        doc.save_view(view("B", None));
        let a = doc.saved_view("A").unwrap().id;
        let b = doc.saved_view("B").unwrap().id;
        assert!(a != 0 && b != 0 && a != b);
        assert!(doc.rename_view("A", "Alpha"));
        assert_eq!(doc.view_by_id(a).unwrap().name, "Alpha");
        assert!(doc.delete_view("B"));
        doc.save_view(view("C", None));
        assert!(doc.saved_view("C").unwrap().id > b);
    }

    #[test]
    fn a_pan_of_a_linked_detail_changes_its_view_for_all_of_them() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(40));
        doc.add_detail(sheet, detail(41));
        doc.save_view(view("Plan", None));
        let plan = doc.saved_view("Plan").unwrap().id;
        assert!(doc.link_detail_to_view(40, Some(plan)));
        assert!(doc.link_detail_to_view(41, Some(plan)));
        let followers = doc.change_linked_view(40, |v| v.target = [5.0, 0.0, 0.0]);
        assert_eq!(followers, Ok(1));
        assert_eq!(doc.detail_view(41).unwrap().target, [5.0, 0.0, 0.0]);
    }

    #[test]
    fn a_locked_detail_or_a_locked_view_refuses_the_change() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(40));
        doc.save_view(view("Plan", None));
        let plan = doc.saved_view("Plan").unwrap().id;
        assert_eq!(
            doc.change_linked_view(40, |_| {}),
            Err(ViewChangeError::NotLinked)
        );
        assert!(doc.link_detail_to_view(40, Some(plan)));
        doc.change_detail(40, |d| d.locked = true);
        assert_eq!(
            doc.change_linked_view(40, |_| {}),
            Err(ViewChangeError::Locked)
        );
        doc.change_detail(40, |d| d.locked = false);
        let mut locked = doc.saved_view("Plan").unwrap().clone();
        locked.locked = true;
        doc.save_view(locked);
        assert_eq!(
            doc.change_linked_view(40, |_| {}),
            Err(ViewChangeError::Locked)
        );
        assert_eq!(doc.saved_view("Plan").unwrap().target, [0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_detail_shows_a_view_until_the_view_is_deleted() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        // Its frame is an object: a sheet holds only details whose frame is still there.
        let corners = vec![[0.0; 3], [80.0, 0.0, 0.0], [80.0, 60.0, 0.0]];
        let frame = doc.add(curva_kernel::Curve::polyline(corners, true).unwrap());
        doc.add_detail(sheet, detail(frame));
        doc.save_view(view("Plan", None));
        let plan = doc.saved_view("Plan").unwrap().id;
        assert!(!doc.link_detail_to_view(frame + 1, Some(plan)));
        assert!(!doc.link_detail_to_view(frame, Some(plan + 100)));
        assert!(doc.link_detail_to_view(frame, Some(plan)));
        assert_eq!(doc.detail_view(frame).unwrap().name, "Plan");
        assert_eq!(doc.sheets_using_view(plan), vec![sheet]);
        // With its frame deleted the view is on no sheet, and undo puts it back.
        let before = doc.state().clone();
        doc.remove(&[frame]);
        assert!(doc.sheets_using_view(plan).is_empty());
        doc.restore(before);
        assert_eq!(doc.sheets_using_view(plan), vec![sheet]);
        assert!(doc.delete_view("Plan"));
        assert!(doc.detail_view(frame).is_none());
        assert!(doc.sheets_using_view(plan).is_empty());
        assert!(doc.link_detail_to_view(frame, None));
    }
}
