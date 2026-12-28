//! `ClonePlaceEachOnLayout`: a clone view folder places each of its views on its own layout. One
//! sheet is made for each of the folder's levels, a copy of the title block the user chooses, named
//! for its level, and the level's view is placed on it as PlaceView places a view. The sheets go in
//! a folder called after the clone folder with ` sheets` added, so the views the folder already
//! holds are not copied. One undo step takes the sheets back.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{CloneSheetError, Document};

/// The running command.
#[derive(Default)]
pub struct ClonePlaceEachOnLayout {
    /// The clone view folder, once it is named.
    folder: Option<String>,
}

impl Command for ClonePlaceEachOnLayout {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.folder.take(), answer) {
            (None, None) => Step::Ask(Request::new("prompt.clonesheets.folder", Kind::Path)),
            (None, Some(Answer::Path(name))) => {
                let name = name.trim().to_owned();
                match doc.clone_view_folder(&name) {
                    Some(folder) if folder.levels.is_empty() => {
                        Step::Failed(Message::new("error.floorplan_no_levels"))
                    }
                    Some(folder) => {
                        self.folder = Some(folder.folder.clone());
                        Step::Ask(Request::new("prompt.clonesheets.titleblock", Kind::Path))
                    }
                    None => Step::Failed(Message::with("error.no_clone_folder", vec![name])),
                }
            }
            (Some(name), Some(Answer::Path(title))) => {
                let title = title.trim().to_owned();
                let Some(title_block) = doc
                    .layouts()
                    .iter()
                    .find(|layout| layout.name.eq_ignore_ascii_case(&title))
                    .map(|layout| layout.id)
                else {
                    return Step::Failed(Message::with("error.clone_title_block", vec![title]));
                };
                let Some(folder) = doc.clone_view_folder(&name).cloned() else {
                    return unexpected();
                };
                let sheets_folder = format!("{} sheets", folder.folder);
                match doc.add_clone_sheet_folder(
                    &sheets_folder,
                    folder.set_up,
                    title_block,
                    &folder.levels,
                ) {
                    Ok(()) => {
                        let sheets = doc
                            .clone_sheet_folder(&sheets_folder)
                            .map_or(0, |made| made.sheets.len());
                        Step::Done(Some(Message::with(
                            "done.clonesheets",
                            vec![sheets_folder, sheets.to_string()],
                        )))
                    }
                    Err(CloneSheetError::NameTaken) => {
                        Step::Failed(Message::with("error.clonesheets_name", vec![sheets_folder]))
                    }
                    Err(_) => unexpected(),
                }
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::layouts::paper_size;
    use curva_document::{Document, SavedView};

    fn view(name: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [1.0, 2.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: Some(0.02),
            section_cut: None,
        }
    }

    /// A model with a set-up view, a title block called `A1`, and a clone view folder `Floors` of
    /// three levels, at 0, 3000 and 6000 mm.
    fn model() -> Document {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let set_up = doc.saved_view("Plan").expect("the view").id;
        doc.add_layout("A1".to_owned(), paper_size("A3").expect("a size"), true);
        let levels = [
            doc.add_level("Ground", 0.0).expect("a level"),
            doc.add_level("First", 3000.0).expect("a level"),
            doc.add_level("Roof", 6000.0).expect("a level"),
        ];
        doc.add_clone_view_folder("Floors", set_up, &levels, true)
            .expect("the clone view folder is made");
        doc
    }

    #[test]
    fn a_folder_with_three_levels_gives_three_sheets_each_with_its_level_view_placed() {
        let mut doc = model();
        let processor = run(&mut doc, &["ClonePlaceEachOnLayout", "Floors", "A1"]);
        assert!(processor.log().last().unwrap().contains("3 sheet"));
        let folder = doc
            .clone_sheet_folder("Floors sheets")
            .expect("the sheet folder");
        assert_eq!(folder.sheets.len(), 3);
        for made in &folder.sheets {
            let details = doc.details_on(made.sheet);
            assert_eq!(details.len(), 1, "one view placed on each sheet");
            assert_eq!(details[0].0.view, Some(made.view));
            let shown = doc.view_by_id(made.view).expect("the level's view");
            assert_eq!(shown.folder.as_deref(), Some("Floors sheets"));
        }
        let heights: Vec<f64> = folder
            .sheets
            .iter()
            .map(|made| doc.view_by_id(made.view).expect("the view").target[2])
            .collect();
        assert_eq!(heights, [6000.0, 3000.0, 0.0], "highest level first");
    }

    #[test]
    fn one_undo_takes_the_sheets_and_their_views_back() {
        let mut doc = model();
        let layouts = doc.layouts().len();
        let views = doc.views().len();
        run(&mut doc, &["ClonePlaceEachOnLayout", "Floors", "A1"]);
        assert!(doc.clone_sheet_folder("Floors sheets").is_some());
        assert!(doc.undo());
        assert!(doc.clone_sheet_folder("Floors sheets").is_none());
        assert_eq!(doc.layouts().len(), layouts);
        assert_eq!(doc.views().len(), views);
    }

    #[test]
    fn an_unknown_folder_or_title_block_is_refused_and_nothing_is_made() {
        let mut doc = model();
        let processor = run(&mut doc, &["ClonePlaceEachOnLayout", "Nowhere"]);
        assert!(processor.log().last().unwrap().contains("Nowhere"));
        let processor = run(&mut doc, &["ClonePlaceEachOnLayout", "Floors", "A9"]);
        assert!(processor.log().last().unwrap().contains("A9"));
        assert!(doc.clone_sheet_folders().is_empty());
    }
}
