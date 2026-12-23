//! Files saved before views were kept (spec `layouts-and-views-panels.md` §4): each detail that
//! shows no saved view gets one when the file opens, a view of its own camera, so nothing is lost.
//! The view mirrors the detail; the detail itself is left as it was, so each sheet prints as before.

use super::{Document, SavedView};
use crate::layouts::Detail;

/// The folder the views made from details go in: the spec's default "Details".
const FOLDER: &str = "Details";

/// The view a detail's own camera makes: the same camera, scale, display, hidden layers and lock.
fn view_of(name: &str, folder: &str, detail: &Detail) -> SavedView {
    SavedView {
        id: 0,
        name: name.to_owned(),
        kind: detail.projection.clone(),
        target: detail.target,
        yaw: 0.0,
        pitch: 0.0,
        distance: detail.distance,
        axes: None,
        parallel: detail.projection != "Perspective",
        lens: detail.look.and_then(|look| look.lens),
        style: None,
        hidden_layers: (!detail.hidden_layers.is_empty()).then(|| detail.hidden_layers.clone()),
        sun: None,
        locked: detail.locked,
        folder: Some(folder.to_owned()),
        scale: detail.scale,
        look: detail.look,
        display: Some(detail.display.clone()),
    }
}

impl Document {
    /// Makes a view of each detail that shows no saved view, and links the detail to it. Returns
    /// how many were made. A detail already linked gets nothing, so opening again makes no more.
    pub(crate) fn views_for_details_on_open(&mut self) -> usize {
        self.views_for_unlinked_details(|_| FOLDER.to_owned())
    }

    /// A new detail's view: a view of its own camera, named for its sheet and frame, in the
    /// "Details" folder, and linked to the detail (spec `layouts-and-views-panels.md` §4: "New view
    /// from these settings" is the default way to place a detail). A detail that already shows a
    /// view keeps it. Returns the view's id, or `None` when the layout or detail is not there.
    pub fn view_for_detail(&mut self, layout: u64, frame: u64) -> Option<u64> {
        if let Some(view) = self.state.detail_views.get(&frame) {
            return Some(*view);
        }
        let found = self.layout(layout)?;
        let detail = found.details.iter().find(|d| d.frame == frame)?.clone();
        let name = self.free_view_name(&format!("{} detail {frame}", found.name));
        self.save_view(view_of(&name, FOLDER, &detail));
        let id = self.saved_view(&name)?.id;
        self.state.detail_views.insert(frame, id);
        Some(id)
    }

    /// Makes a view of each detail that shows no saved view, in the folder `folder_of` names for
    /// its sheet's name, and links the detail to it. Returns how many were made. A detail already
    /// linked gets nothing.
    pub fn views_for_unlinked_details(&mut self, folder_of: impl Fn(&str) -> String) -> usize {
        let pending: Vec<(String, Detail)> = self
            .state
            .layouts
            .iter()
            .flat_map(|layout| {
                layout
                    .details
                    .iter()
                    .map(move |detail| (layout.name.clone(), detail.clone()))
            })
            .filter(|(_, detail)| !self.state.detail_views.contains_key(&detail.frame))
            .collect();
        let mut made = 0;
        for (layout, detail) in pending {
            let name = self.free_view_name(&format!("{layout} detail {}", detail.frame));
            let folder = folder_of(&layout);
            self.save_view(view_of(&name, &folder, &detail));
            if let Some(id) = self.saved_view(&name).map(|view| view.id) {
                self.state.detail_views.insert(detail.frame, id);
                made += 1;
            }
        }
        made
    }

    /// `base`, or `base` with a number after it, whichever no saved view has.
    pub(crate) fn free_view_name(&self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut number = 2;
        while self.saved_view(&name).is_some() {
            name = format!("{base} {number}");
            number += 1;
        }
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::{DetailLook, paper_size};

    fn detail(frame: u64) -> Detail {
        Detail {
            frame,
            projection: "Perspective".to_owned(),
            target: [1.0, 2.0, 3.0],
            distance: 40.0,
            scale: None,
            display: "Shaded".to_owned(),
            locked: true,
            hidden_layers: vec![7],
            look: DetailLook::new([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], Some(35.0)),
        }
    }

    fn sheet_with_detail() -> Document {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(40));
        doc
    }

    #[test]
    fn a_detail_without_a_view_gets_one_that_mirrors_it_and_the_detail_stays() {
        let mut doc = sheet_with_detail();
        let before = doc.layouts()[0].details[0].clone();
        assert_eq!(doc.views_for_details_on_open(), 1);
        let view = doc.detail_view(40).expect("a linked view");
        assert_eq!(view.name, "Sheet detail 40");
        assert_eq!(view.folder.as_deref(), Some("Details"));
        assert_eq!(view.target, [1.0, 2.0, 3.0]);
        assert_eq!(view.distance, 40.0);
        assert_eq!(view.lens, Some(35.0));
        assert!(view.locked);
        assert_eq!(view.hidden_layers, Some(vec![7]));
        assert_eq!(view.display.as_deref(), Some("Shaded"));
        assert!(!view.parallel);
        assert_eq!(doc.layouts()[0].details[0], before);
    }

    #[test]
    fn a_new_detail_gets_one_view_and_keeps_it() {
        let mut doc = sheet_with_detail();
        let first = doc
            .view_for_detail(doc.layouts()[0].id, 40)
            .expect("a view");
        assert_eq!(doc.detail_view(40).unwrap().name, "Sheet detail 40");
        assert_eq!(doc.view_for_detail(doc.layouts()[0].id, 40), Some(first));
        assert_eq!(doc.views().len(), 1);
        assert_eq!(
            doc.view_for_detail(doc.layouts()[0].id, 99),
            None,
            "no such detail"
        );
    }

    #[test]
    fn opening_again_makes_no_more_views() {
        let mut doc = sheet_with_detail();
        assert_eq!(doc.views_for_details_on_open(), 1);
        assert_eq!(doc.views_for_details_on_open(), 0);
        assert_eq!(doc.views().len(), 1);
    }

    #[test]
    fn an_older_file_with_two_details_gets_a_view_for_each() {
        // The older form: a sheet with two details, and none of the views or detail links that
        // files from after them keep. The current save is read, and those keys left out.
        let folder = std::env::temp_dir().join(format!("curva-old-form-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("older.curva");
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(40));
        doc.add_detail(sheet, detail(41));
        doc.write_copy(&path).unwrap();
        let json = {
            let mut package =
                zip::ZipArchive::new(std::io::Cursor::new(std::fs::read(&path).unwrap())).unwrap();
            let mut entry = package.by_name(crate::MODEL_ENTRY).unwrap();
            let mut json = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut json).unwrap();
            json
        };
        let mut file: serde_json::Value = serde_json::from_slice(&json).unwrap();
        file["views"] = serde_json::json!([]);
        if let Some(state) = file["state"].as_object_mut() {
            state.remove("detail_views");
        }
        std::fs::write(&path, serde_json::to_vec(&file).unwrap()).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.views().len(), 2);
        assert_eq!(opened.detail_view(40).unwrap().name, "Sheet detail 40");
        assert_eq!(opened.detail_view(41).unwrap().name, "Sheet detail 41");
        assert!(!opened.unsaved_changes());
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn opening_an_older_file_adds_its_views_and_marks_nothing_changed() {
        let folder = std::env::temp_dir().join(format!("curva-old-files-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("old.curva");
        sheet_with_detail().write_copy(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.views().len(), 1);
        assert!(opened.detail_view(40).is_some());
        assert!(!opened.unsaved_changes());
        let again = Document::open(&path).unwrap();
        assert_eq!(again.views().len(), 1);
        std::fs::remove_dir_all(&folder).ok();
    }
}
