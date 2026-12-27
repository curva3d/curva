//! Clone sheet folders (spec `layouts-and-views-panels.md` §6): a folder of sheets that are copies
//! of one title block, one sheet for each level. Each sheet holds a detail showing a saved view of
//! its level. Removing a level never deletes a sheet: the sheet stays, and its view is marked as
//! having lost its level. The title block is chosen when the folder's sheets are first made, and
//! the folder remembers it.

use curva_kernel::Curve;
use serde::{Deserialize, Serialize};

use crate::layout_folders::{FOLDER, NUMBER};
use crate::layouts::{Detail, Layout};
use crate::{Document, SavedView, Shape};

/// One level's sheet and the view it shows, all by id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClonedSheet {
    /// The level, by id. It may be gone; the sheet stays either way.
    pub level: u64,
    /// The sheet, by layout id.
    pub sheet: u64,
    /// The view the sheet shows, by id.
    pub view: u64,
}

/// A folder of sheets, one for each level, all copied from one title block.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloneSheetFolder {
    /// The folder's name, which is also the layout folder its sheets are in.
    pub folder: String,
    /// The title block the sheets were copied from, chosen when they were first made.
    pub title_block: u64,
    /// The sheets, highest level first.
    #[serde(default)]
    pub sheets: Vec<ClonedSheet>,
    /// The views whose level was removed while their sheet stayed, by view id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost_level_views: Vec<u64>,
}

/// Why a clone sheet folder was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloneSheetError {
    /// It has no name.
    NoName,
    /// A layout folder or another clone folder has the name.
    NameTaken,
    /// There is no saved view with the set-up view's id.
    NoView,
    /// There is no layout with the title block's id.
    NoTitleBlock,
    /// One of the levels is not in the model.
    NoLevel,
}

/// The first of `wanted`, then `wanted 2` and so on, that `taken` does not refuse.
fn free_name(taken: impl Fn(&str) -> bool, wanted: &str) -> String {
    let mut name = wanted.to_owned();
    let mut number = 2;
    while taken(&name) {
        name = format!("{wanted} {number}");
        number += 1;
    }
    name
}

/// A sheet number split into the text before its last run of digits, and that run's value and
/// width, so `A-101` is `("A-", 101, 3)`.
fn split_number(number: &str) -> Option<(&str, u64, usize)> {
    let digits = number.len() - number.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    let (prefix, run) = number.split_at(number.len() - digits);
    Some((prefix, run.parse().ok()?, digits))
}

impl Document {
    /// The clone sheet folders, oldest first.
    #[must_use]
    pub fn clone_sheet_folders(&self) -> &[CloneSheetFolder] {
        &self.state.clone_sheet_folders
    }

    /// The clone sheet folder called `name`, ignoring case.
    #[must_use]
    pub fn clone_sheet_folder(&self, name: &str) -> Option<&CloneSheetFolder> {
        self.clone_sheet_folders()
            .iter()
            .find(|f| f.folder.eq_ignore_ascii_case(name))
    }

    /// Whether a view's level was removed while its sheet stayed, so the view is kept for it.
    #[must_use]
    pub fn view_lost_its_level(&self, view: u64) -> bool {
        self.clone_sheet_folders()
            .iter()
            .any(|f| f.lost_level_views.contains(&view))
    }

    /// Makes a clone sheet folder: one sheet per level in `levels`, each a copy of the title block
    /// `title_block`, in the folder, named for its level. Each sheet holds a detail showing a view
    /// made from the set-up view `from` at its level's height, in the folder too.
    pub fn add_clone_sheet_folder(
        &mut self,
        name: &str,
        from: u64,
        title_block: u64,
        levels: &[u64],
    ) -> Result<(), CloneSheetError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(CloneSheetError::NoName);
        }
        let taken = self
            .layout_folders()
            .iter()
            .any(|f| f.eq_ignore_ascii_case(name))
            || self
                .clone_sheet_folders()
                .iter()
                .any(|f| f.folder.eq_ignore_ascii_case(name));
        if taken {
            return Err(CloneSheetError::NameTaken);
        }
        let Some(base) = self.view_by_id(from).cloned() else {
            return Err(CloneSheetError::NoView);
        };
        if self.layout(title_block).is_none() {
            return Err(CloneSheetError::NoTitleBlock);
        }
        if levels.iter().any(|id| self.state.levels.get(*id).is_none()) {
            return Err(CloneSheetError::NoLevel);
        }
        // Highest first, as the Layouts panel lists them.
        let order: Vec<(u64, String, f64)> = self
            .state
            .levels
            .highest_first()
            .iter()
            .filter(|level| levels.contains(&level.id))
            .map(|level| (level.id, level.name.clone(), level.elevation))
            .collect();
        let name = name.to_owned();
        self.styles_edit(|doc| {
            let mut sheets = Vec::new();
            for (level, level_name, elevation) in order {
                let view_name = free_name(
                    |taken| doc.saved_view(taken).is_some(),
                    &format!("{name}, {level_name}"),
                );
                let mut view = base.clone();
                view.id = 0;
                view.name.clone_from(&view_name);
                view.folder = Some(name.clone());
                view.target[2] = elevation;
                doc.put_view(view);
                let Some(view_id) = doc.saved_view(&view_name).map(|v| v.id) else {
                    continue;
                };
                let sheet_name = free_name(
                    |taken| {
                        doc.layouts()
                            .iter()
                            .any(|l| l.name.eq_ignore_ascii_case(taken))
                    },
                    &level_name,
                );
                let Some(sheet) = doc.copy_layout(title_block, sheet_name) else {
                    continue;
                };
                doc.set_layout_text(sheet, FOLDER, &name);
                // Numbered after the title block's folder's series, or after the sheets already
                // in this folder.
                let series = doc
                    .layout(title_block)
                    .and_then(Layout::folder)
                    .map(str::to_owned);
                let folders: Vec<&str> = series
                    .as_deref()
                    .into_iter()
                    .chain([name.as_str()])
                    .collect();
                let number = doc.next_sheet_number(&folders);
                doc.set_layout_text(sheet, NUMBER, &number);
                let Some(frame) = doc.sheet_frame(sheet) else {
                    continue;
                };
                doc.add_detail(
                    sheet,
                    Detail {
                        frame,
                        projection: base.kind.clone(),
                        target: [base.target[0], base.target[1], elevation],
                        distance: base.distance,
                        scale: base.scale,
                        display: "Shaded".to_owned(),
                        locked: false,
                        hidden_layers: Vec::new(),
                        look: None,
                    },
                );
                doc.link_detail_to_view(frame, Some(view_id));
                sheets.push(ClonedSheet {
                    level,
                    sheet,
                    view: view_id,
                });
            }
            doc.state.clone_sheet_folders.push(CloneSheetFolder {
                folder: name.clone(),
                title_block,
                sheets,
                lost_level_views: Vec::new(),
            });
        });
        Ok(())
    }

    /// Removes a clone sheet folder but keeps its sheets, with their details and views, where they
    /// are. Asks nothing; one undo brings the folder back. False if there is no such folder.
    pub fn remove_clone_sheet_folder(&mut self, name: &str) -> bool {
        if self.clone_sheet_folder(name).is_none() {
            return false;
        }
        self.styles_edit(|doc| {
            doc.state
                .clone_sheet_folders
                .retain(|f| !f.folder.eq_ignore_ascii_case(name));
        });
        true
    }

    /// Removes a level as `remove_level` does, but keeps every sheet of a clone sheet folder made
    /// for it, and marks its view as having lost its level. False when the level cannot be removed.
    pub fn remove_level_keeping_sheets(&mut self, id: u64) -> bool {
        self.styles_edit(|doc| {
            if !doc.remove_level(id) {
                return false;
            }
            for folder in &mut doc.state.clone_sheet_folders {
                for sheet in &folder.sheets {
                    if sheet.level == id && !folder.lost_level_views.contains(&sheet.view) {
                        folder.lost_level_views.push(sheet.view);
                    }
                }
            }
            true
        })
    }

    /// The number a new sheet takes: after the highest number in the folders given, keeping its
    /// text before the digits, or the lowest free whole number when no sheet in them is numbered.
    fn next_sheet_number(&self, folders: &[&str]) -> String {
        let numbers: Vec<&str> = self
            .layouts()
            .iter()
            .filter(|l| l.folder().is_some_and(|f| folders.contains(&f)))
            .filter_map(Layout::number)
            .collect();
        let taken = |candidate: &str| self.layouts().iter().any(|l| l.number() == Some(candidate));
        let highest = numbers
            .iter()
            .filter_map(|n| split_number(n))
            .max_by_key(|(_, value, _)| *value);
        match highest {
            Some((prefix, value, width)) => (1_u64..)
                .map(|step| format!("{prefix}{:0width$}", value + step, width = width))
                .find(|candidate| !taken(candidate.as_str()))
                .unwrap_or_default(),
            None => (1_u64..)
                .map(|n| n.to_string())
                .find(|candidate| !taken(candidate.as_str()))
                .unwrap_or_default(),
        }
    }

    /// A rectangle on a sheet inside its margins, for a detail's frame.
    fn sheet_frame(&mut self, sheet: u64) -> Option<u64> {
        let [width, height] = self.layout(sheet)?.size;
        let (x0, x1) = (0.1 * width, 0.9 * width);
        let (y0, y1) = (0.15 * height, 0.85 * height);
        let points = vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]];
        let outline = Curve::polyline(points, true).ok()?;
        let previous = self.space();
        self.set_space(Some(sheet));
        let frame = self.add_shape(Shape::Curve(outline));
        self.set_space(previous);
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout_folders::{FOLDER, NUMBER};
    use crate::layouts::paper_size;

    /// A model with a set-up view, a title block numbered in the series `Series`, and two levels.
    fn model() -> (Document, u64, u64, [u64; 2]) {
        let mut doc = Document::default();
        let view: SavedView = serde_json::from_value(serde_json::json!({
            "name": "Plan", "kind": "Top", "target": [1.0, 2.0, 0.0], "yaw": 0.0, "pitch": 0.0,
            "distance": 5.0, "parallel": true, "scale": 0.02,
        }))
        .unwrap();
        doc.save_view(view);
        let from = doc.saved_view("Plan").unwrap().id;
        let title = doc.add_layout("A1".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_layout_text(title, FOLDER, "Series");
        doc.set_layout_text(title, NUMBER, "A-101");
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("Level 1", 3000.0).unwrap();
        (doc, from, title, [ground, first])
    }

    #[test]
    fn a_clone_folder_makes_one_sheet_per_level_numbered_after_the_series() {
        let (mut doc, from, title, [ground, first]) = model();
        assert_eq!(
            doc.add_clone_sheet_folder("Floors", from, title, &[ground, first]),
            Ok(())
        );
        assert_eq!(
            doc.add_clone_sheet_folder("floors", from, title, &[]),
            Err(CloneSheetError::NameTaken)
        );
        let folder = doc.clone_sheet_folder("Floors").unwrap();
        assert_eq!(folder.title_block, title);
        assert_eq!(folder.sheets.len(), 2);
        let upper = doc.layout(folder.sheets[0].sheet).unwrap();
        assert_eq!(upper.name, "Level 1");
        assert_eq!(upper.folder(), Some("Floors"));
        assert_eq!(upper.number(), Some("A-102"));
        let lower = doc.layout(folder.sheets[1].sheet).unwrap();
        assert_eq!(lower.name, "Ground floor");
        assert_eq!(lower.number(), Some("A-103"));
        assert_eq!(doc.views_in_folder("Floors").len(), 2);
    }

    #[test]
    fn removing_a_level_keeps_its_sheet_and_marks_its_view() {
        let (mut doc, from, title, [ground, first]) = model();
        doc.add_clone_sheet_folder("Floors", from, title, &[ground, first])
            .unwrap();
        let folder = doc.clone_sheet_folder("Floors").unwrap();
        let upper = *folder.sheets.iter().find(|s| s.level == first).unwrap();
        let lower = *folder.sheets.iter().find(|s| s.level == ground).unwrap();
        assert!(doc.remove_level_keeping_sheets(first));
        assert!(doc.layout(upper.sheet).is_some());
        assert!(doc.view_by_id(upper.view).is_some());
        assert!(doc.view_lost_its_level(upper.view));
        assert!(!doc.view_lost_its_level(lower.view));
        assert!(!doc.remove_level_keeping_sheets(first));
    }

    #[test]
    fn undoing_the_delete_of_a_view_a_sheet_uses_brings_it_back_with_its_place() {
        let (mut doc, from, title, [ground, first]) = model();
        doc.add_clone_sheet_folder("Floors", from, title, &[ground, first])
            .unwrap();
        let folder = doc.clone_sheet_folder("Floors").unwrap();
        let upper = *folder.sheets.iter().find(|s| s.level == first).unwrap();
        let name = doc.view_by_id(upper.view).unwrap().name.clone();
        assert!(doc.delete_view(&name));
        assert!(doc.view_by_id(upper.view).is_none());
        assert!(doc.undo());
        let back = doc.view_by_id(upper.view).unwrap();
        assert_eq!(back.name, name);
        assert_eq!(back.folder.as_deref(), Some("Floors"));
        assert_eq!(back.scale, Some(0.02));
        assert!(doc.layout(upper.sheet).is_some());
        assert!(!doc.layout(upper.sheet).unwrap().details.is_empty());
    }

    #[test]
    fn removing_a_clone_folder_keeps_its_sheets_and_one_undo_brings_it_back() {
        let (mut doc, from, title, [ground, first]) = model();
        doc.add_clone_sheet_folder("Floors", from, title, &[ground, first])
            .unwrap();
        let folder = doc.clone_sheet_folder("Floors").unwrap();
        let sheets: Vec<u64> = folder.sheets.iter().map(|s| s.sheet).collect();
        assert!(doc.remove_clone_sheet_folder("floors"));
        assert!(doc.clone_sheet_folder("Floors").is_none());
        for sheet in &sheets {
            assert!(doc.layout(*sheet).is_some());
        }
        assert!(!doc.remove_clone_sheet_folder("Floors"));
        assert!(doc.undo());
        assert_eq!(doc.clone_sheet_folder("Floors").unwrap().sheets.len(), 2);
    }
}
