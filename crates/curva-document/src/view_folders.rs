//! The Views panel's logic, apart from its drawing (spec `layouts-and-views-panels.md`): the
//! folders that hold saved views, moving a view between them, duplicating a view, and clone
//! folders that make one view per level. Names match ignoring case, as saved views do.

use super::{Document, SavedView};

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
    /// The folders that hold views, sorted by name. Views in no folder are not listed.
    #[must_use]
    pub fn view_folders(&self) -> Vec<String> {
        let mut folders: Vec<String> = self.views.iter().filter_map(|v| v.folder.clone()).collect();
        folders.sort_by_key(|f| f.to_lowercase());
        folders.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        folders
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
        match self
            .views
            .iter_mut()
            .find(|v| v.name.eq_ignore_ascii_case(name))
        {
            Some(view) => {
                view.folder = folder;
                true
            }
            None => false,
        }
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
        let mut copy = original;
        copy.name.clone_from(&candidate);
        self.save_view(copy);
        Some(candidate)
    }

    /// Renames a folder, moving its views along. False if no view is in `old`, the new name is
    /// empty, or it is another folder's name.
    pub fn rename_view_folder(&mut self, old: &str, new: &str) -> bool {
        let Some(new) = tidy(Some(new)) else {
            return false;
        };
        let taken = self
            .view_folders()
            .iter()
            .any(|f| f.eq_ignore_ascii_case(&new) && !f.eq_ignore_ascii_case(old));
        if taken
            || !self
                .views
                .iter()
                .any(|v| same_folder(v.folder.as_deref(), Some(old)))
        {
            return false;
        }
        for view in &mut self.views {
            if same_folder(view.folder.as_deref(), Some(old)) {
                view.folder = Some(new.clone());
            }
        }
        true
    }

    /// Deletes a folder but keeps its views, which move to no folder. Returns how many moved.
    pub fn delete_view_folder(&mut self, folder: &str) -> usize {
        let mut moved = 0;
        for view in &mut self.views {
            if same_folder(view.folder.as_deref(), Some(folder)) {
                view.folder = None;
                moved += 1;
            }
        }
        moved
    }

    /// Adds one view to a folder per level, each a copy of the view `template` with its target
    /// lifted to the level's height and named "<template> <level>". A level already named is
    /// skipped. Returns the names added; empty if there is no view called `template`.
    pub fn add_clone_views(
        &mut self,
        template: &str,
        folder: &str,
        levels: &[(String, f64)],
    ) -> Vec<String> {
        let Some(base) = self.saved_view(template).cloned() else {
            return Vec::new();
        };
        let folder = tidy(Some(folder));
        let mut added = Vec::new();
        for (level, height) in levels {
            let name = format!("{} {}", base.name, level);
            if self.saved_view(&name).is_some() {
                continue;
            }
            let mut view = base.clone();
            view.name.clone_from(&name);
            view.folder.clone_from(&folder);
            view.target[2] = *height;
            self.save_view(view);
            added.push(name);
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str, folder: Option<&str>) -> SavedView {
        SavedView {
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
    fn a_clone_folder_makes_one_view_per_level_and_skips_the_named_ones() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", None));
        let levels = vec![("Level 1".to_owned(), 3.0), ("Level 2".to_owned(), 6.5)];
        assert_eq!(
            doc.add_clone_views("Plan", "Floors", &levels),
            vec!["Plan Level 1", "Plan Level 2"]
        );
        assert_eq!(
            doc.add_clone_views("Plan", "Floors", &levels),
            Vec::<String>::new()
        );
        let second = doc.saved_view("Plan Level 2").unwrap();
        assert_eq!(second.target, [0.0, 0.0, 6.5]);
        assert_eq!(second.folder.as_deref(), Some("Floors"));
        assert!(doc.add_clone_views("Missing", "Floors", &levels).is_empty());
    }
}
