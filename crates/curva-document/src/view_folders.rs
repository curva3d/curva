//! The folders of the Views panel (spec `layouts-and-views-panels.md` §2): a saved view is listed
//! in a folder it names, and a view with none is listed in the default folder of its kind. The
//! defaults come first; the user's own folders follow in the order they were made. Names match
//! ignoring case. Changes to the folder list, and a view's move into a folder, are undo steps: a
//! view's folder is part of the view, which undo restores with the rest.

use crate::Document;
use crate::views::SavedView;

/// The folders every model has, in the order the panel lists them.
pub const DEFAULT_VIEW_FOLDERS: [&str; 4] = ["Plan", "Section", "Elevation", "3D"];

/// The default folder of a view of this kind, by its key (`Top`, `Front`, `Section` and so on).
/// Any other kind, such as a perspective, is listed in `3D`.
#[must_use]
pub fn default_view_folder(kind: &str) -> &'static str {
    match kind {
        "Top" | "Bottom" => "Plan",
        "Section" => "Section",
        "Front" | "Back" | "Left" | "Right" => "Elevation",
        _ => "3D",
    }
}

/// Whether two folder names are the same folder.
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// A folder name as the panel keeps it: trimmed, and `None` when nothing is left.
fn tidy(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// Whether a folder is one of the defaults, which cannot be renamed, removed or made again.
fn is_default(name: &str) -> bool {
    DEFAULT_VIEW_FOLDERS.iter().any(|d| same(d, name))
}

impl SavedView {
    /// The folder the Views panel lists this view in: its own, or its kind's default.
    #[must_use]
    pub fn listed_folder(&self) -> String {
        match self.folder.as_deref().and_then(tidy) {
            Some(folder) => folder,
            None => default_view_folder(&self.kind).to_owned(),
        }
    }
}

impl Document {
    /// The folder the Views panel lists each saved view in, as (view id, folder name), oldest view
    /// first. One call gives a panel the folders of every view.
    #[must_use]
    pub fn view_folder_list(&self) -> Vec<(u64, String)> {
        self.views
            .iter()
            .map(|view| (view.id, view.listed_folder()))
            .collect()
    }

    /// The folders the Views panel lists, in order: the defaults, then the user's own, then any a
    /// view names that no folder of the list holds.
    #[must_use]
    pub fn view_folders(&self) -> Vec<String> {
        let mut folders: Vec<String> = DEFAULT_VIEW_FOLDERS
            .iter()
            .map(|folder| (*folder).to_owned())
            .collect();
        let named = self.state.view_folders.iter().cloned().chain(
            self.view_folder_list()
                .into_iter()
                .map(|(_, folder)| folder),
        );
        for name in named {
            if !folders.iter().any(|f| same(f, &name)) {
                folders.push(name);
            }
        }
        folders
    }

    /// The views the Views panel lists in a folder, oldest first.
    #[must_use]
    pub fn views_in_folder(&self, folder: &str) -> Vec<&SavedView> {
        self.views
            .iter()
            .zip(self.view_folder_list())
            .filter(|(_, (_, listed))| same(listed, folder))
            .map(|(view, _)| view)
            .collect()
    }

    /// Adds a folder of the user's own. False if the name is empty or a folder has it already.
    pub fn add_view_folder(&mut self, name: &str) -> bool {
        let Some(name) = tidy(name) else {
            return false;
        };
        if self.view_folders().iter().any(|f| same(f, &name)) {
            return false;
        }
        self.styles_edit(|doc| doc.state.view_folders.push(name));
        true
    }

    /// Lists every folder the views name among the user's own, so that a folder keeps its place
    /// while it is empty.
    fn keep_view_folders(&mut self) {
        let mut stored = self.state.view_folders.clone();
        for folder in self.view_folders() {
            if !is_default(&folder) && !stored.iter().any(|f| same(f, &folder)) {
                stored.push(folder);
            }
        }
        self.state.view_folders = stored;
    }

    /// Renames one of the user's folders and the views in it. False if there is no such folder
    /// (the defaults cannot be renamed), the new name is empty, or another folder has it.
    pub fn rename_view_folder(&mut self, old: &str, new: &str) -> bool {
        let Some(new) = tidy(new) else {
            return false;
        };
        let folders = self.view_folders();
        let exists = folders.iter().any(|f| same(f, old)) && !is_default(old);
        let taken = folders.iter().any(|f| same(f, &new) && !same(f, old));
        if !exists || taken {
            return false;
        }
        self.styles_edit(|doc| {
            doc.keep_view_folders();
            for name in &mut doc.state.view_folders {
                if same(name, old) {
                    name.clone_from(&new);
                }
            }
            for view in &mut doc.views {
                if view.folder.as_deref().is_some_and(|f| same(f, old)) {
                    view.folder = Some(new.clone());
                }
            }
        });
        true
    }

    /// Deletes one of the user's folders. Its views move to the default folder of their kinds, as
    /// they hold no folder of their own. Returns how many moved; a default folder is not deleted.
    pub fn remove_view_folder(&mut self, folder: &str) -> usize {
        if is_default(folder) {
            return 0;
        }
        let mut moved = 0;
        self.styles_edit(|doc| {
            doc.state.view_folders.retain(|f| !same(f, folder));
            for view in &mut doc.views {
                if view.folder.as_deref().is_some_and(|f| same(f, folder)) {
                    view.folder = None;
                    moved += 1;
                }
            }
        });
        moved
    }

    /// Moves a view into a folder the panel lists. A view moved into the default folder of its own
    /// kind holds no folder of its own. False if there is no view called `name` or no folder called
    /// `folder`, or if the view is locked (a locked view is not moved until it is unlocked).
    pub fn move_view_to_folder(&mut self, name: &str, folder: &str) -> bool {
        if self.view_locked(name) {
            return false;
        }
        let Some(target) = self.view_folders().into_iter().find(|f| same(f, folder)) else {
            return false;
        };
        let Some(kind) = self.saved_view(name).map(|view| view.kind.clone()) else {
            return false;
        };
        let own = (!same(&target, default_view_folder(&kind))).then_some(target);
        self.styles_edit(|doc| {
            doc.keep_view_folders();
            if let Some(view) = doc
                .views
                .iter_mut()
                .find(|view| view.name.eq_ignore_ascii_case(name))
            {
                view.folder = own;
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str, kind: &str) -> SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name, "kind": kind, "target": [0.0, 0.0, 0.0], "yaw": 0.0, "pitch": 0.0,
            "distance": 5.0, "parallel": true,
        }))
        .unwrap()
    }

    #[test]
    fn a_view_is_listed_in_its_kinds_default_folder_until_it_is_moved() {
        let mut doc = Document::default();
        doc.save_view(view("Plan A", "Top"));
        doc.save_view(view("Front A", "Front"));
        assert_eq!(doc.views_in_folder("plan").len(), 1);
        assert_eq!(doc.views_in_folder("Elevation").len(), 1);
        let listed: Vec<String> = doc.view_folder_list().into_iter().map(|(_, f)| f).collect();
        assert_eq!(
            listed,
            ["Plan", "Elevation"],
            "one call lists every view's folder"
        );
        assert!(doc.add_view_folder("Client"));
        assert!(!doc.add_view_folder(" client "));
        assert!(doc.move_view_to_folder("plan a", "Client"));
        assert_eq!(doc.views_in_folder("Client")[0].name, "Plan A");
        assert!(doc.views_in_folder("Plan").is_empty());
        assert!(doc.move_view_to_folder("Plan A", "plan"));
        assert_eq!(doc.saved_view("Plan A").unwrap().folder, None);
        assert_eq!(doc.views_in_folder("Plan").len(), 1);
        assert!(!doc.move_view_to_folder("Missing", "Client"));
        assert!(!doc.move_view_to_folder("Plan A", "Missing"));
    }

    #[test]
    fn a_move_into_a_folder_is_one_undo_step_and_undo_puts_the_view_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan A", "Top"));
        doc.add_view_folder("Client");
        assert!(doc.move_view_to_folder("Plan A", "Client"));
        assert_eq!(doc.views_in_folder("Client").len(), 1);
        assert!(doc.undo());
        assert!(doc.views_in_folder("Client").is_empty());
        assert_eq!(doc.views_in_folder("Plan").len(), 1);
        assert_eq!(doc.saved_view("Plan A").unwrap().folder, None);
    }

    #[test]
    fn removing_a_folder_moves_its_views_to_their_kinds_defaults() {
        let mut doc = Document::default();
        doc.save_view(view("Front A", "Front"));
        doc.add_view_folder("Client");
        assert!(doc.move_view_to_folder("Front A", "Client"));
        assert_eq!(doc.remove_view_folder("client"), 1);
        assert_eq!(doc.views_in_folder("Elevation").len(), 1);
        assert!(!doc.view_folders().iter().any(|f| f == "Client"));
        assert_eq!(doc.remove_view_folder("Plan"), 0);
    }

    #[test]
    fn an_emptied_folder_stays_until_it_is_removed_and_renames_keep_its_views() {
        let mut doc = Document::default();
        doc.save_view(view("A", "Top"));
        doc.add_view_folder("Client");
        assert!(doc.move_view_to_folder("A", "Client"));
        assert!(doc.move_view_to_folder("A", "Plan"));
        assert!(doc.view_folders().iter().any(|f| f == "Client"));
        assert!(doc.rename_view_folder("Client", "Owner"));
        assert!(!doc.rename_view_folder("Owner", "plan"));
        assert!(!doc.rename_view_folder("Plan", "Drawings"));
        assert!(!doc.rename_view_folder("Owner", "  "));
        assert!(doc.views_in_folder("Owner").is_empty());
    }

    #[test]
    fn a_locked_view_is_not_moved_to_a_folder_until_it_is_unlocked() {
        let mut doc = Document::default();
        doc.save_view(view("A", "Top"));
        doc.add_view_folder("Client");
        assert!(doc.set_view_locked("A", true));
        let before = doc.views().to_vec();
        assert!(!doc.move_view_to_folder("A", "Client"));
        assert_eq!(doc.views(), before.as_slice());
        // The refused move added no undo step: undo takes back only the lock.
        assert!(doc.undo());
        assert!(!doc.saved_view("A").unwrap().locked);
        assert!(doc.set_view_locked("A", false));
        assert!(doc.move_view_to_folder("A", "Client"));
        assert_eq!(doc.views_in_folder("Client").len(), 1);
    }
}
