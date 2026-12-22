//! Viewpoints (spec `layouts-and-views-panels.md` §2.2, owner's decision on #1387): what a saved
//! view looks from. A view may point at one viewpoint: a level's plan cut, a section line, a
//! standard elevation, or none for a free camera. The viewpoints are worked out from the model
//! and never stored, so they cannot go out of date; several views may share one. A viewpoint
//! that is deleted leaves its views in place, with their last camera, which say the viewpoint is gone.

use serde::{Deserialize, Serialize};

use super::{Document, SavedView, Shape};

/// What a saved view looks from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Viewpoint {
    /// A level's plan cut, by the level's id.
    Level(u64),
    /// A section line, by the id of its object.
    Section(u64),
    /// A standard elevation: "Front", "Back", "Left" or "Right".
    Elevation(String),
}

/// The standard elevations, in the order the panel lists them.
const ELEVATIONS: [&str; 4] = ["Front", "Back", "Left", "Right"];

impl Document {
    /// The viewpoints in the model now, levels highest first and then the standard elevations.
    #[must_use]
    pub fn viewpoints(&self) -> Vec<Viewpoint> {
        let mut found: Vec<Viewpoint> = self
            .state
            .levels
            .highest_first()
            .iter()
            .map(|level| Viewpoint::Level(level.id))
            .collect();
        found.extend(
            ELEVATIONS
                .iter()
                .map(|side| Viewpoint::Elevation((*side).to_owned())),
        );
        found
    }

    /// The viewpoint a saved view looks from, if it has one.
    #[must_use]
    pub fn viewpoint_of(&self, view: u64) -> Option<&Viewpoint> {
        self.state.view_viewpoints.get(&view)
    }

    /// Sets the viewpoint a saved view looks from; `None` makes it a free camera. False when
    /// there is no view with that id.
    pub fn set_viewpoint(&mut self, view: u64, viewpoint: Option<Viewpoint>) -> bool {
        if self.view_by_id(view).is_none() {
            return false;
        }
        match viewpoint {
            Some(viewpoint) => self.state.view_viewpoints.insert(view, viewpoint),
            None => self.state.view_viewpoints.remove(&view),
        };
        true
    }

    /// The saved views that look from this viewpoint.
    #[must_use]
    pub fn views_from(&self, viewpoint: &Viewpoint) -> Vec<&SavedView> {
        self.views()
            .iter()
            .filter(|view| self.viewpoint_of(view.id) == Some(viewpoint))
            .collect()
    }

    /// Whether a view's viewpoint has been deleted: its level is gone or its section line is.
    /// A free camera and a standard elevation are never gone.
    #[must_use]
    pub fn viewpoint_gone(&self, view: u64) -> bool {
        match self.viewpoint_of(view) {
            Some(Viewpoint::Level(level)) => self.state.levels.get(*level).is_none(),
            Some(Viewpoint::Section(object)) => !self.state.objects.iter().any(|o| o.id == *object),
            Some(Viewpoint::Elevation(_)) | None => false,
        }
    }

    /// The name of the level a view's plan cut is on, if it is a level's and the level is there.
    #[must_use]
    pub fn level_name_of(&self, view: u64) -> Option<&str> {
        match self.viewpoint_of(view)? {
            Viewpoint::Level(level) => self.state.levels.get(*level).map(|l| l.name.as_str()),
            _ => None,
        }
    }

    /// One sheet per level: for each level with a view in `folder` that looks from its plan cut, a
    /// sheet made from the title block layout `title_block`, named for the level, with that view
    /// placed on it in a default frame. Levels go highest first. Returns the sheets made.
    pub fn sheets_per_level(&mut self, folder: &str, title_block: u64) -> Vec<u64> {
        let levels: Vec<(u64, String)> = self
            .state
            .levels
            .highest_first()
            .iter()
            .map(|level| (level.id, level.name.clone()))
            .collect();
        let mut made = Vec::new();
        for (level, name) in levels {
            let wanted = Viewpoint::Level(level);
            let view = self
                .views()
                .iter()
                .find(|v| {
                    v.folder.as_deref() == Some(folder) && self.viewpoint_of(v.id) == Some(&wanted)
                })
                .map(|v| v.id);
            let (Some(view), Some(sheet)) = (view, self.duplicate_sheet(title_block, name)) else {
                continue;
            };
            let Some(frame) = self.default_frame(sheet) else {
                continue;
            };
            if self.place_view_on_layout(view, sheet, frame).is_ok() {
                made.push(sheet);
            }
        }
        made
    }

    /// The section lines still in the model, as (object, reference): each is a viewpoint.
    #[must_use]
    pub fn section_viewpoints(&self) -> Vec<(u64, String)> {
        self.state
            .section_lines
            .iter()
            .filter(|line| self.section_line(line.object).is_some())
            .map(|line| (line.object, line.reference.clone()))
            .collect()
    }

    /// Makes the saved view of a section line when it has none, and links it to its line as its
    /// viewpoint. A view it already has is kept. Returns its id.
    pub fn make_view_from_section(&mut self, object: u64) -> Option<u64> {
        if let Some(view) = self
            .section_line(object)
            .and_then(|line| line.view)
            .filter(|id| self.view_by_id(*id).is_some())
        {
            return Some(view);
        }
        self.make_section_view(object);
        let view = self.section_line(object)?.view?;
        self.set_viewpoint(view, Some(Viewpoint::Section(object)));
        Some(view)
    }

    /// Makes a saved view that looks from a level's plan cut: a plan from above at the level's
    /// height, in the Plans folder, named "<level> plan" (numbered when taken), linked to that
    /// viewpoint. Returns its id, or `None` when the level is not there.
    pub fn make_view_from_level(&mut self, level: u64) -> Option<u64> {
        let found = self.state.levels.get(level)?;
        let name = self.free_view_name(&format!("{} plan", found.name));
        let elevation = found.elevation;
        self.save_view(SavedView {
            id: 0,
            look: None,
            display: None,
            name: name.clone(),
            kind: "Top".to_owned(),
            target: [0.0, 0.0, elevation],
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
            folder: Some("Plans".to_owned()),
            scale: Some(crate::free_space::USUAL_SCALE),
        });
        let id = self.saved_view(&name)?.id;
        self.set_viewpoint(id, Some(Viewpoint::Level(level)));
        Some(id)
    }

    /// A rectangle on a sheet, inside its margins, for a detail's frame.
    fn default_frame(&mut self, sheet: u64) -> Option<u64> {
        let [width, height] = self.state.layouts.iter().find(|l| l.id == sheet)?.size;
        let (x0, x1) = (0.1 * width, 0.9 * width);
        let (y0, y1) = (0.15 * height, 0.85 * height);
        let points = vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]];
        let outline = curva_kernel::Curve::polyline(points, true).ok()?;
        self.set_space(Some(sheet));
        let frame = self.add_shape(Shape::Curve(outline));
        self.set_space(None);
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::paper_size;

    fn view(doc: &mut Document, name: &str, folder: Option<&str>) -> u64 {
        doc.save_view(SavedView {
            id: 0,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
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
            scale: Some(0.02),
            look: None,
            display: None,
        });
        doc.saved_view(name).unwrap().id
    }

    #[test]
    fn the_viewpoints_are_the_levels_and_the_standard_elevations() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let first = doc.add_level("First", 3000.0).unwrap();
        let found = doc.viewpoints();
        assert_eq!(found[0], Viewpoint::Level(first), "highest first");
        assert_eq!(found[1], Viewpoint::Level(ground));
        assert_eq!(found[2], Viewpoint::Elevation("Front".to_owned()));
    }

    #[test]
    fn several_views_share_one_viewpoint_and_a_free_camera_has_none() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let submission = view(&mut doc, "Submission", None);
        let client = view(&mut doc, "Client", None);
        let free = view(&mut doc, "Free", None);
        assert!(doc.set_viewpoint(submission, Some(Viewpoint::Level(ground))));
        assert!(doc.set_viewpoint(client, Some(Viewpoint::Level(ground))));
        assert_eq!(doc.views_from(&Viewpoint::Level(ground)).len(), 2);
        assert_eq!(doc.viewpoint_of(free), None);
        assert!(!doc.set_viewpoint(99, None));
    }

    #[test]
    fn a_deleted_level_leaves_its_views_and_says_the_viewpoint_is_gone() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let plan = view(&mut doc, "Plan", None);
        doc.set_viewpoint(plan, Some(Viewpoint::Level(ground)));
        assert!(!doc.viewpoint_gone(plan));
        assert_eq!(doc.level_name_of(plan), Some("Ground"));
        doc.state.levels = Default::default();
        assert!(doc.viewpoint_gone(plan));
        assert!(doc.saved_view("Plan").is_some(), "the view stays");
        assert_eq!(doc.level_name_of(plan), None);
    }

    #[test]
    fn a_view_keeps_its_viewpoint_through_save_undo_and_duplicate() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let plan = view(&mut doc, "Plan", None);
        doc.set_viewpoint(plan, Some(Viewpoint::Level(ground)));
        let folder = std::env::temp_dir().join(format!("curva-viewpoints-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("viewpoints.curva");
        doc.write_copy(&path).unwrap();
        let mut back = Document::open(&path).unwrap();
        std::fs::remove_dir_all(&folder).ok();
        let kept = back.saved_view("Plan").unwrap().id;
        assert_eq!(
            back.viewpoint_of(kept),
            Some(&Viewpoint::Level(ground)),
            "after save"
        );
        let before = back.state().clone();
        back.add_shape(Shape::Curve(
            curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap(),
        ));
        back.record_change(before);
        assert!(back.undo());
        assert_eq!(
            back.viewpoint_of(kept),
            Some(&Viewpoint::Level(ground)),
            "after undo"
        );
        let copy = back.duplicate_view("Plan").unwrap();
        let copy_id = back.saved_view(&copy).unwrap().id;
        assert_ne!(copy_id, kept, "the copy has its own id");
        assert_eq!(
            back.viewpoint_of(copy_id),
            Some(&Viewpoint::Level(ground)),
            "after duplicate"
        );
    }

    #[test]
    fn views_group_by_their_level_with_the_rest_apart() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let plan = view(&mut doc, "Plan", None);
        view(&mut doc, "Perspective", None);
        doc.set_viewpoint(plan, Some(Viewpoint::Level(ground)));
        let groups = doc.grouped_views(crate::Grouping::Level);
        let sizes: Vec<(&str, usize)> = groups.iter().map(|(k, v)| (k.as_str(), v.len())).collect();
        assert!(sizes.contains(&("Ground", 1)), "{sizes:?}");
        assert!(sizes.contains(&("No level", 1)), "{sizes:?}");
    }

    #[test]
    fn one_sheet_per_level_for_the_views_in_a_folder() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let first = doc.add_level("First", 3000.0).unwrap();
        let title = doc.add_layout("Title".to_owned(), paper_size("A3").unwrap(), true);
        let g = view(&mut doc, "Ground plan", Some("Set"));
        let f = view(&mut doc, "First plan", Some("Set"));
        doc.set_viewpoint(g, Some(Viewpoint::Level(ground)));
        doc.set_viewpoint(f, Some(Viewpoint::Level(first)));
        let sheets = doc.sheets_per_level("Set", title);
        assert_eq!(sheets.len(), 2);
        assert_eq!(
            doc.layouts()
                .iter()
                .find(|l| l.id == sheets[0])
                .unwrap()
                .name,
            "First"
        );
        assert_eq!(doc.sheets_using_view(g), vec![sheets[1]]);
    }
}

#[cfg(test)]
mod plan_cut_view_tests {
    use super::*;

    #[test]
    fn a_plan_cut_makes_a_view_at_its_level_linked_to_it() {
        let mut doc = Document::default();
        let _ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("Level 1", 3000.0).unwrap();
        let made = doc.make_view_from_level(first).unwrap();
        let view = doc.saved_view("Level 1 plan").unwrap().clone();
        assert_eq!(view.id, made);
        assert_eq!(view.target[2], 3000.0);
        assert_eq!(view.folder.as_deref(), Some("Plans"));
        assert_eq!(doc.viewpoint_of(made), Some(&Viewpoint::Level(first)));
        // A second one takes a free name, and a level that is not there makes none.
        let again = doc.make_view_from_level(first).unwrap();
        assert_ne!(again, made);
        assert!(doc.saved_view("Level 1 plan 2").is_some());
        assert!(doc.make_view_from_level(999).is_none());
    }
}

#[cfg(test)]
mod section_view_tests {
    use super::*;

    #[test]
    fn a_section_line_is_a_viewpoint_and_makes_a_linked_view_once() {
        let mut doc = Document::default();
        let line = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
            .unwrap();
        assert_eq!(doc.section_viewpoints(), vec![(line, "A".to_owned())]);
        let made = doc.make_view_from_section(line).unwrap();
        assert_eq!(doc.viewpoint_of(made), Some(&Viewpoint::Section(line)));
        // The view the line already made is kept, not made again.
        assert_eq!(doc.make_view_from_section(line), Some(made));
        assert_eq!(
            doc.views().iter().filter(|v| v.name == "Section A").count(),
            1
        );
    }
}
