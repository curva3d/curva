//! How the Views and Layouts panels show their lists (spec `layouts-and-views-panels.md` §2.2 and
//! §3): a view with no folder of its own shows under its kind's default folder (3D, Plans,
//! Sections, Elevations), the views can be grouped by folder or by kind, and a search narrows
//! both lists to what matches.

use super::{Document, SavedView};

/// The default folder a view of this kind shows under when it has none of its own. Views of a
/// kind with no default (such as a detail's view, which is in "Details") show in no folder.
#[must_use]
pub fn default_folder(kind: &str) -> Option<&'static str> {
    match kind {
        "Top" => Some("Plans"),
        "Front" | "Back" | "Left" | "Right" | "Elevation" => Some("Elevations"),
        "Perspective" => Some("3D"),
        _ if kind.contains("Section") => Some("Sections"),
        _ => None,
    }
}

/// How the Views panel groups its views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grouping {
    /// By the folder each view shows under, the user's folders first.
    #[default]
    Folder,
    /// By kind: Top, Front, Perspective and so on.
    Kind,
    /// By level: the level a view's plan cut is on; views with no level, or whose level is gone,
    /// are grouped apart.
    Level,
}

impl Document {
    /// The folder a view shows under: its own, else its kind's default.
    #[must_use]
    pub fn shown_folder(&self, view: &SavedView) -> Option<String> {
        view.folder
            .clone()
            .filter(|f| !f.trim().is_empty())
            .or_else(|| {
                // A detail's view is in Details, whatever its kind (spec §4).
                self.state
                    .detail_views
                    .values()
                    .any(|id| *id == view.id)
                    .then(|| "Details".to_owned())
            })
            .or_else(|| default_folder(&view.kind).map(str::to_owned))
    }

    /// The views in groups, as the panel lists them. Folder groups come in the user's folder order
    /// with the views in no folder last; kind groups come in alphabetical order.
    #[must_use]
    pub fn grouped_views(&self, by: Grouping) -> Vec<(String, Vec<&SavedView>)> {
        let mut groups: Vec<(String, Vec<&SavedView>)> = Vec::new();
        let key_of = |view: &SavedView| match by {
            Grouping::Folder => self.shown_folder(view).unwrap_or_default(),
            Grouping::Kind => view.kind.clone(),
            Grouping::Level => self.level_name_of(view.id).map_or_else(
                || {
                    if self.viewpoint_gone(view.id) {
                        "Level removed".to_owned()
                    } else {
                        "No level".to_owned()
                    }
                },
                str::to_owned,
            ),
        };
        let mut keys: Vec<String> = match by {
            Grouping::Folder => self.view_folders(),
            Grouping::Kind | Grouping::Level => Vec::new(),
        };
        for view in self.views() {
            let key = key_of(view);
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        if by != Grouping::Folder {
            keys.sort_by_key(|k| k.to_lowercase());
        }
        // Views in no folder go last, as the spec's list of folders does.
        if let Some(at) = keys.iter().position(String::is_empty) {
            let none = keys.remove(at);
            keys.push(none);
        }
        for key in keys {
            let members: Vec<&SavedView> =
                self.views().iter().filter(|v| key_of(v) == key).collect();
            groups.push((key, members));
        }
        groups
    }

    /// The views whose name, kind or shown folder contains `text`, ignoring case. An empty search
    /// matches every view.
    #[must_use]
    pub fn search_views(&self, text: &str) -> Vec<&SavedView> {
        let needle = text.trim().to_lowercase();
        self.views()
            .iter()
            .filter(|view| {
                needle.is_empty()
                    || format!(
                        "{} {} {}",
                        view.name,
                        view.kind,
                        self.shown_folder(view).unwrap_or_default()
                    )
                    .to_lowercase()
                    .contains(&needle)
            })
            .collect()
    }

    /// The ids of the layouts whose name, sheet number or folder contains `text`, ignoring case.
    /// An empty search matches every layout.
    #[must_use]
    pub fn search_layouts(&self, text: &str) -> Vec<u64> {
        let needle = text.trim().to_lowercase();
        self.layouts()
            .iter()
            .filter(|layout| !layout.is_template())
            .filter(|layout| {
                needle.is_empty()
                    || format!(
                        "{} {} {}",
                        layout.name,
                        layout.number().unwrap_or(""),
                        layout.folder().unwrap_or("")
                    )
                    .to_lowercase()
                    .contains(&needle)
            })
            .map(|layout| layout.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::paper_size;

    fn view(doc: &mut Document, name: &str, kind: &str, folder: Option<&str>) {
        doc.save_view(SavedView {
            id: 0,
            name: name.to_owned(),
            kind: kind.to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: kind != "Perspective",
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: folder.map(str::to_owned),
            scale: None,
            look: None,
            display: None,
        });
    }

    #[test]
    fn a_view_with_no_folder_shows_under_its_kinds_default() {
        assert_eq!(default_folder("Top"), Some("Plans"));
        assert_eq!(default_folder("Back"), Some("Elevations"));
        assert_eq!(default_folder("Perspective"), Some("3D"));
        assert_eq!(default_folder("Section A"), Some("Sections"));
        assert_eq!(default_folder("Other"), None);
        let mut doc = Document::default();
        view(&mut doc, "Level 1", "Top", None);
        view(&mut doc, "Submission", "Top", Some("Client"));
        let level = doc.saved_view("Level 1").unwrap().clone();
        assert_eq!(doc.shown_folder(&level).as_deref(), Some("Plans"));
        let submitted = doc.saved_view("Submission").unwrap().clone();
        assert_eq!(doc.shown_folder(&submitted).as_deref(), Some("Client"));
    }

    #[test]
    fn views_group_by_folder_or_by_kind() {
        let mut doc = Document::default();
        view(&mut doc, "Level 1", "Top", None);
        view(&mut doc, "Front", "Front", None);
        view(&mut doc, "Submission", "Top", Some("Client"));
        let by_folder = doc.grouped_views(Grouping::Folder);
        let names: Vec<(&str, usize)> = by_folder
            .iter()
            .map(|(k, v)| (k.as_str(), v.len()))
            .collect();
        assert!(names.contains(&("Plans", 1)), "{names:?}");
        assert!(names.contains(&("Client", 1)), "{names:?}");
        assert!(names.contains(&("Elevations", 1)), "{names:?}");
        let by_kind = doc.grouped_views(Grouping::Kind);
        let kinds: Vec<&str> = by_kind.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(kinds, ["Front", "Top"]);
        assert_eq!(by_kind[1].1.len(), 2);
    }

    #[test]
    fn a_search_narrows_views_and_layouts_and_an_empty_one_matches_all() {
        let mut doc = Document::default();
        view(&mut doc, "Level 1", "Top", None);
        view(&mut doc, "Section A", "Section A", None);
        assert_eq!(doc.search_views("").len(), 2);
        assert_eq!(doc.search_views("plans").len(), 1);
        assert_eq!(doc.search_views("LEVEL").len(), 1);
        let sheet = doc.add_layout("Ground floor".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_sheet_number(sheet, "A-101").unwrap();
        assert_eq!(doc.search_layouts("a-10"), vec![sheet]);
        assert_eq!(doc.search_layouts("ground"), vec![sheet]);
        assert!(doc.search_layouts("roof").is_empty());
    }

    #[test]
    fn a_detail_view_is_in_details_whatever_its_kind() {
        let mut doc = Document::default();
        let view: SavedView = serde_json::from_value(serde_json::json!({
            "name": "Ground detail",
            "kind": "Top",
            "target": [0.0, 0.0, 0.0],
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": 1.0,
            "axes": null,
            "parallel": true,
            "locked": false,
        }))
        .unwrap();
        doc.save_view(view);
        let saved = doc.saved_view("Ground detail").unwrap().clone();
        assert_eq!(doc.shown_folder(&saved).as_deref(), Some("Plans"));
        doc.state.detail_views.insert(9, saved.id);
        assert_eq!(doc.shown_folder(&saved).as_deref(), Some("Details"));
    }
}
