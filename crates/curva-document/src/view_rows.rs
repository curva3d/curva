//! The Views panel's list (spec `layouts-and-views-panels.md` §2.2): every saved view, folder by
//! folder in the folders' order, with what the panel shows of each. The panel draws these rows;
//! this module only decides what they are, so the drawing can change without the list.

use crate::Document;
use crate::views::SavedView;

/// One view as the Views panel lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewRow {
    /// The view's name.
    pub name: String,
    /// Its kind: Perspective, Parallel, Plan, Section or Elevation, as saved.
    pub kind: String,
    /// Its scale, for a 2D view; `None` for a 3D one.
    pub scale: Option<f64>,
    /// Whether it is locked against accidental orbiting, panning and zooming.
    pub locked: bool,
    /// Its folder, or `None` for a view in no folder.
    pub folder: Option<String>,
    /// The layouts it is placed on, in layout order; empty while it is not placed yet.
    pub placed_on: Vec<u64>,
}

impl Document {
    /// Every saved view, folder by folder in the folders' order, the views in no folder last.
    #[must_use]
    pub fn view_rows(&self) -> Vec<ViewRow> {
        let folders = self.view_folders();
        let groups = folders
            .iter()
            .map(|f| Some(f.as_str()))
            .chain(std::iter::once(None));
        groups
            .flat_map(|folder| self.views_in_folder(folder))
            .map(|view| self.row_of(view))
            .collect()
    }

    fn row_of(&self, view: &SavedView) -> ViewRow {
        ViewRow {
            name: view.name.clone(),
            kind: view.kind.clone(),
            scale: view.scale,
            locked: view.locked,
            folder: view.folder.clone(),
            placed_on: self.sheets_using_view(view.id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A saved view built from JSON, as the other view tests do.
    fn view(name: &str) -> SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name,
            "kind": "Plan",
            "target": [0.0, 0.0, 0.0],
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": 5.0,
            "parallel": true,
            "scale": 0.02,
        }))
        .unwrap()
    }

    #[test]
    fn views_list_by_folder_and_the_unfiled_ones_last() {
        let mut doc = Document::default();
        doc.save_view(view("Section A"));
        doc.save_view(view("Ground"));
        assert!(doc.create_view_folder("Plans"));
        assert!(doc.move_view("Ground", Some("Plans")));
        let rows = doc.view_rows();
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Ground", "Section A"]);
        assert_eq!(rows[0].folder.as_deref(), Some("Plans"));
        assert!(rows[1].folder.is_none());
        assert_eq!(rows[0].scale, Some(0.02));
        assert_eq!(rows[0].kind, "Plan");
        // Neither is on a layout yet, so neither is placed.
        assert!(rows.iter().all(|r| r.placed_on.is_empty()));
    }
}
