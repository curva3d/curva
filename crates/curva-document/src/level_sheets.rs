//! Each level on its own sheet (spec `layouts-and-views-panels.md` §6): a
//! clone folder can place the view of each level on a sheet of its own, made from a chosen title
//! block. The sheets follow the levels. A new level gets its view and its sheet; a renamed level
//! renames its view, and its sheet too while the sheet still has the view's old name; a deleted
//! level leaves its sheet, as a sheet keeps the view it shows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Document;
use crate::layouts::{Layout, paper_size};

/// A clone folder's sheets: one for each level.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LevelSheets {
    /// The title block template the sheets are made from; `None` for a plain sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<u64>,
    /// The sheet of each level, by level id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub of: BTreeMap<u64, u64>,
}

impl Document {
    /// Places each level of the clone folder `folder` on a sheet of its own, made from `template`
    /// (a title block template), or a plain sheet when it is `None`. The folder keeps the choice,
    /// and the model keeps the last template used. Returns false when there is no such folder, or
    /// `template` is not a template.
    pub fn place_each_on_sheet(&mut self, folder: &str, template: Option<u64>) -> bool {
        if template.is_some_and(|id| !self.layout(id).is_some_and(Layout::is_template)) {
            return false;
        }
        let Some(place) = self
            .view_extras
            .clone_folders
            .iter()
            .position(|c| c.folder.eq_ignore_ascii_case(folder))
        else {
            return false;
        };
        let sheets = self.view_extras.clone_folders[place]
            .sheets
            .get_or_insert_with(LevelSheets::default);
        sheets.template = template;
        if template.is_some() {
            self.view_extras.last_sheet_template = template;
        }
        self.follow_levels();
        true
    }

    /// The title block a clone folder's sheets start with: the folder's own choice (`None` for a
    /// plain sheet) once it places each level on a sheet; else the template used last in this
    /// model; else the first template. `None` is a plain sheet.
    #[must_use]
    pub fn sheet_template_for(&self, folder: &str) -> Option<u64> {
        let is_template = |id: u64| self.layout(id).is_some_and(Layout::is_template);
        if let Some(sheets) = self
            .clone_folder(folder)
            .and_then(|clones| clones.sheets.as_ref())
        {
            return sheets.template.filter(|id| is_template(*id));
        }
        self.view_extras
            .last_sheet_template
            .filter(|id| is_template(*id))
            .or_else(|| self.templates().first().map(|sheet| sheet.id))
    }

    /// Keeps one level's sheet after its view has been made or named. A level without a sheet gets
    /// one, numbered after the folder's last, placed in the layout folder of the clone folder's
    /// name, with its view placed on it by the same function as Place on sheet. A sheet still
    /// named as its view `was` is renamed with the view. Returns whether anything changed.
    pub(crate) fn follow_sheet(
        &mut self,
        sheets: &mut LevelSheets,
        folder: &str,
        level: u64,
        view: u64,
        was: Option<&str>,
    ) -> bool {
        let Some(name) = self.view_by_id(view).map(|saved| saved.name.clone()) else {
            return false;
        };
        if let Some(sheet) = sheets
            .of
            .get(&level)
            .copied()
            .filter(|sheet| self.layout(*sheet).is_some())
        {
            let held = self.layout(sheet).map(|found| found.name.clone());
            if let (Some(was), Some(held)) = (was, held)
                && was != name
                && held == was
            {
                self.rename_layout(sheet, name);
                return true;
            }
            return false;
        }
        let number = self.next_level_sheet_number(sheets);
        let made = match sheets
            .template
            .and_then(|template| self.new_layout_from_template(template, name.clone()))
        {
            Some(sheet) => sheet,
            // A plain sheet is the paper of the model's last sheet, or A3 landscape in an empty model.
            None => match self.layouts().last().map(|last| (last.size, last.unit)) {
                Some((size, unit)) => self.add_layout_sized(name, size, unit),
                None => {
                    let Some(paper) = paper_size("A3") else {
                        return false;
                    };
                    self.add_layout(name, paper, true)
                }
            },
        };
        let in_folder = if self.layout_folders().iter().any(|f| f == folder) {
            folder.to_owned()
        } else {
            self.add_layout_folder(folder)
        };
        // A folder with a start numbers its sheets from it when they are placed in it, as a new
        // layout does; otherwise the level's next number.
        if self.folder_start(&in_folder).is_none() {
            let _ = self.set_sheet_number(made, &number);
        }
        self.place_layout(made, Some(in_folder.as_str()), None);
        let _ = self.place_view_in_free_space(view, made, None, None);
        sheets.of.insert(level, made);
        true
    }

    /// The number of a folder's next sheet: after the last of its sheets, with the same prefix and
    /// width. A folder with no number yet starts at 1.
    fn next_level_sheet_number(&self, sheets: &LevelSheets) -> String {
        let last = sheets
            .of
            .values()
            .copied()
            .filter(|sheet| self.layout(*sheet).is_some())
            .max()
            .and_then(|sheet| self.sheet_number(sheet))
            .map(str::to_owned);
        match last {
            Some(number) => {
                let digits = number
                    .len()
                    .saturating_sub(number.trim_end_matches(|c: char| c.is_ascii_digit()).len());
                if digits == 0 {
                    return self.next_sheet_number("", 1);
                }
                let prefix = &number[..number.len() - digits];
                self.next_sheet_number(prefix, digits)
            }
            None => self.next_sheet_number("", 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str, scale: f64) -> crate::SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name, "kind": "Top", "target": [1.0, 2.0, 0.0], "yaw": 0.0, "pitch": 0.0,
            "distance": 5.0, "parallel": true, "scale": scale,
        }))
        .unwrap()
    }

    /// A model with three levels, a set-up view and a clone folder "Plans" of all three.
    fn three_levels() -> (Document, Vec<u64>) {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 0.01));
        let from = doc.saved_view("Plan").unwrap().id;
        let levels: Vec<u64> = [
            ("Ground floor", 0.0),
            ("Level 1", 3000.0),
            ("Level 2", 6000.0),
        ]
        .iter()
        .map(|(name, height)| doc.add_level(name, *height).unwrap())
        .collect();
        doc.add_clone_folder("Plans", from, &levels).unwrap();
        (doc, levels)
    }

    fn sheet_named(doc: &Document, name: &str) -> u64 {
        doc.layouts().iter().find(|l| l.name == name).unwrap().id
    }

    #[test]
    fn three_levels_give_three_sheets_with_following_numbers() {
        let (mut doc, _) = three_levels();
        assert!(doc.place_each_on_sheet("Plans", None));
        let sheets = doc.layouts();
        assert_eq!(sheets.len(), 3);
        let names: Vec<&str> = sheets.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            ["Plans, Ground floor", "Plans, Level 1", "Plans, Level 2"]
        );
        let numbers: Vec<Option<&str>> = sheets.iter().map(|l| l.number()).collect();
        assert_eq!(numbers, [Some("1"), Some("2"), Some("3")]);
        assert!(doc.layout_folders().iter().any(|f| f == "Plans"));
        assert_eq!(
            doc.sheet_number(sheet_named(&doc, "Plans, Level 2")),
            Some("3")
        );
    }

    #[test]
    fn a_folder_with_a_start_numbers_its_level_sheets_from_it() {
        let (mut doc, _) = three_levels();
        doc.set_folder_start("Plans", Some("A-101"));
        assert!(doc.place_each_on_sheet("Plans", None));
        let numbers: Vec<Option<&str>> = doc.layouts().iter().map(|l| l.number()).collect();
        assert_eq!(numbers, [Some("A-101"), Some("A-102"), Some("A-103")]);
    }

    #[test]
    fn pressing_the_button_twice_makes_no_second_set() {
        let (mut doc, _) = three_levels();
        assert!(doc.place_each_on_sheet("Plans", None));
        assert!(doc.place_each_on_sheet("Plans", None));
        assert_eq!(doc.layouts().len(), 3);
    }

    #[test]
    fn a_fourth_level_adds_one_sheet_numbered_after_the_rest() {
        let (mut doc, _) = three_levels();
        assert!(doc.place_each_on_sheet("Plans", None));
        doc.add_level("Roof", 9000.0).unwrap();
        doc.follow_levels();
        assert_eq!(doc.layouts().len(), 4);
        assert_eq!(
            doc.sheet_number(sheet_named(&doc, "Plans, Roof")),
            Some("4")
        );
    }

    #[test]
    fn a_renamed_level_renames_its_sheet_but_not_one_the_user_renamed() {
        let (mut doc, levels) = three_levels();
        assert!(doc.place_each_on_sheet("Plans", None));
        doc.rename_level(levels[1], "First floor");
        doc.follow_levels();
        assert!(doc.layouts().iter().any(|l| l.name == "Plans, First floor"));
        // The user names the ground floor's sheet; renaming its level then leaves it alone.
        let ground = sheet_named(&doc, "Plans, Ground floor");
        doc.rename_layout(ground, "Cover sheet".to_owned());
        doc.rename_level(levels[0], "Basement");
        doc.follow_levels();
        assert!(
            doc.layouts()
                .iter()
                .any(|l| l.id == ground && l.name == "Cover sheet")
        );
    }

    #[test]
    fn one_undo_takes_back_the_whole_set() {
        let (mut doc, _) = three_levels();
        let before = doc.state().clone();
        assert!(doc.place_each_on_sheet("Plans", None));
        doc.record_change(before);
        assert_eq!(doc.layouts().len(), 3);
        assert!(doc.undo());
        assert!(doc.layouts().is_empty());
        assert!(doc.redo());
        assert_eq!(doc.layouts().len(), 3);
    }
}
