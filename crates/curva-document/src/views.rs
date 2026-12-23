//! Views and construction planes saved under a name. They are kept in the file but are not part
//! of undo, so undoing a change to the model never loses one.

use crate::Document;
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// A viewport's camera, saved under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedView {
    /// Identifies it for as long as the document lasts, so a detail can refer to it. Files saved
    /// before ids were kept have none (0) and are given one on opening.
    #[serde(default)]
    pub id: u64,
    /// What the user called it.
    pub name: String,
    /// The standard view it was looking from, such as `Top`, which decides its plane.
    pub kind: String,
    /// The point looked at.
    pub target: Point,
    /// Turn around the vertical, in radians.
    pub yaw: f64,
    /// Height above the horizon, in radians.
    pub pitch: f64,
    /// Distance from the target.
    pub distance: f64,
    /// Forward, right and up for a view along a fixed direction, if it has one.
    pub axes: Option<[Point; 3]>,
    /// Whether it has no perspective.
    pub parallel: bool,
    /// A perspective's lens length in millimetres on 35 mm film, as Rhino gives it; `None` for a
    /// view saved before lenses were kept, or with the standard lens.
    #[serde(default)]
    pub lens: Option<f64>,
    /// The style it draws with, by name: the model's own style or a built-in one
    /// ([`Document::style_named`]). `None` keeps the viewport's display mode, as views saved
    /// before styles were kept do.
    #[serde(default)]
    pub style: Option<String>,
    /// The layers this view hides, by layer id, so a view keeps its own layer state (spec
    /// `views-and-styles.md` §1.4). `None` for a view saved before views kept layers: it shows
    /// the modelling layers, as before.
    #[serde(default)]
    pub hidden_layers: Option<Vec<u64>>,
    /// The view's sun, as compass degrees clockwise from north and height in degrees (spec
    /// §1.5); `None` takes the sun of its style.
    #[serde(default)]
    pub sun: Option<[f64; 2]>,
    /// Whether the view is locked: orbiting, panning and zooming leave it as it is (spec §1.1).
    #[serde(default)]
    pub locked: bool,
    /// The folder it is listed in on the Views panel (spec `layouts-and-views-panels.md` §2.1);
    /// `None` puts it in the kind's default folder. Files leave out none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// For a flat view, paper length per model length, as a detail's scale is (1:50 is 0.02);
    /// `None` for a perspective view, and for one saved before scales were kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// The way a detail that showed this view looked, where that is not its standard view's (a
    /// turned or perspective view). Only set for views made from details (#1387); files leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<crate::layouts::DetailLook>,
    /// The display mode a detail that showed this view drew it in, by name. Only set for views made
    /// from details; files leave it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
}

impl Document {
    /// A view id no saved view has had this session, so a detail link never comes to point at
    /// another view.
    fn new_view_id(&mut self) -> u64 {
        let highest = self.views.iter().map(|v| v.id).max().unwrap_or(0);
        self.next_view_id = self.next_view_id.max(highest) + 1;
        self.next_view_id
    }

    /// Gives every saved view an id, as files saved before ids were kept have none.
    pub fn give_missing_view_ids(&mut self) {
        for index in 0..self.views.len() {
            if self.views[index].id == 0 {
                let id = self.new_view_id();
                self.views[index].id = id;
            }
        }
    }

    /// The saved view with this id.
    #[must_use]
    /// A document with this state and these views: what a thumbnail is drawn from, so that a view
    /// can be placed on its sheet.
    #[must_use]
    pub fn from_state_and_views(state: crate::State, views: crate::ViewsSnapshot) -> Self {
        let mut doc = Self::from_state(state);
        doc.put_views(views);
        doc
    }

    pub fn view_by_id(&self, id: u64) -> Option<&SavedView> {
        self.views.iter().find(|v| v.id == id)
    }

    /// The detail with the layers its view hides added to its own, so the drawing hides what either
    /// hides (spec `layouts-and-views-panels.md` §2.1). A detail without a view keeps its own.
    #[must_use]
    pub fn detail_with_view_layers(
        &self,
        detail: &crate::layouts::Detail,
    ) -> crate::layouts::Detail {
        let mut shown = detail.clone();
        let view = self
            .state
            .detail_views
            .get(&detail.frame)
            .and_then(|id| self.view_by_id(*id));
        for layer in view
            .and_then(|v| v.hidden_layers.as_ref())
            .into_iter()
            .flatten()
        {
            if !shown.hidden_layers.contains(layer) {
                shown.hidden_layers.push(*layer);
            }
        }
        shown
    }

    /// Sets the layers a saved view hides, when it is saved from a pane. Not part of undo, as saving is not.
    pub fn set_view_layers(&mut self, id: u64, layers: Option<Vec<u64>>) -> bool {
        match self.views.iter_mut().find(|v| v.id == id) {
            Some(view) => {
                view.hidden_layers = layers;
                true
            }
            None => false,
        }
    }

    /// The saved views, oldest first.
    #[must_use]
    pub fn views(&self) -> &[SavedView] {
        &self.views
    }

    /// The saved view with this name, ignoring case.
    #[must_use]
    pub fn saved_view(&self, name: &str) -> Option<&SavedView> {
        self.views
            .iter()
            .find(|view| view.name.eq_ignore_ascii_case(name))
    }

    /// Saves a view, replacing one with the same name.
    pub fn save_view(&mut self, mut view: SavedView) {
        if view.id == 0 {
            view.id = self
                .saved_view(&view.name)
                .map(|held| held.id)
                .unwrap_or_else(|| self.new_view_id());
        }
        let sets_up = self.clone_folders().iter().any(|c| c.from == view.id);
        self.keep_view(view);
        if sets_up {
            self.follow_levels();
        }
    }

    /// Puts a view in place of the one with its name, or adds it.
    fn keep_view(&mut self, view: SavedView) {
        match self
            .views
            .iter_mut()
            .find(|held| held.name.eq_ignore_ascii_case(&view.name))
        {
            Some(held) => *held = view,
            None => self.views.push(view),
        }
    }

    /// Puts a view in place of the one with its id, whatever either is called.
    pub(crate) fn put_view(&mut self, view: SavedView) {
        if let Some(held) = self.views.iter_mut().find(|held| held.id == view.id) {
            *held = view;
        }
    }

    /// Renames the view with an id, as [`Self::rename_view`].
    pub fn rename_view_by_id(&mut self, id: u64, new: &str) -> bool {
        let old = self.view_by_id(id).map(|view| view.name.clone());
        old.is_some_and(|old| self.rename_view(&old, new))
    }

    /// Forgets the view with an id, as [`Self::delete_view`].
    pub fn delete_view_by_id(&mut self, id: u64) -> bool {
        let name = self.view_by_id(id).map(|view| view.name.clone());
        name.is_some_and(|name| self.delete_view(&name))
    }

    /// Forgets a saved view. Returns false if there was none with that name.
    pub fn delete_view(&mut self, name: &str) -> bool {
        // Details that show the view keep their picture and lose the link to it.
        let gone: Vec<u64> = self
            .views
            .iter()
            .filter(|v| v.name.eq_ignore_ascii_case(name))
            .map(|v| v.id)
            .collect();
        for id in gone {
            // Its own annotation goes with it, in the same undo step (spec §2.2a).
            self.remove_view_annotation(id);
            self.state.detail_views.retain(|_, held| *held != id);
        }
        let before = self.views.len();
        self.views
            .retain(|view| !view.name.eq_ignore_ascii_case(name));
        self.redraw_section_marks();
        self.views.len() != before
    }
}

/// A construction plane, saved under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedCPlane {
    /// What the user called it.
    pub name: String,
    /// Where its X and Y start.
    pub origin: Point,
    /// Its X direction, of length 1.
    pub x: Point,
    /// Its Y direction, of length 1, at a right angle to `x`.
    pub y: Point,
}

impl Document {
    /// The saved construction planes, oldest first.
    #[must_use]
    pub fn cplanes(&self) -> &[SavedCPlane] {
        &self.cplanes
    }

    /// The saved construction plane with this name, ignoring case.
    #[must_use]
    pub fn saved_cplane(&self, name: &str) -> Option<&SavedCPlane> {
        self.cplanes
            .iter()
            .find(|plane| plane.name.eq_ignore_ascii_case(name))
    }

    /// Saves a construction plane, replacing one with the same name.
    pub fn save_cplane(&mut self, plane: SavedCPlane) {
        match self
            .cplanes
            .iter_mut()
            .find(|held| held.name.eq_ignore_ascii_case(&plane.name))
        {
            Some(held) => *held = plane,
            None => self.cplanes.push(plane),
        }
    }

    /// Forgets a saved construction plane. Returns false if there was none with that name.
    pub fn delete_cplane(&mut self, name: &str) -> bool {
        let before = self.cplanes.len();
        self.cplanes
            .retain(|plane| !plane.name.eq_ignore_ascii_case(name));
        self.cplanes.len() != before
    }

    /// Renames a saved construction plane. False if there was none called `old`, or `new` is
    /// another one's name (#776).
    pub fn rename_cplane(&mut self, old: &str, new: &str) -> bool {
        let taken = self
            .cplanes
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(new) && !p.name.eq_ignore_ascii_case(old));
        match self
            .cplanes
            .iter_mut()
            .find(|p| p.name.eq_ignore_ascii_case(old))
        {
            Some(plane) if !taken => {
                new.clone_into(&mut plane.name);
                true
            }
            _ => false,
        }
    }

    /// Renames a saved view. False if there was none called `old`, or `new` is another one's
    /// name (#776).
    pub fn rename_view(&mut self, old: &str, new: &str) -> bool {
        let taken = self
            .views
            .iter()
            .any(|v| v.name.eq_ignore_ascii_case(new) && !v.name.eq_ignore_ascii_case(old));
        match self
            .views
            .iter_mut()
            .find(|v| v.name.eq_ignore_ascii_case(old))
        {
            Some(view) if !taken => {
                new.clone_into(&mut view.name);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_saved_before_lenses_were_kept_opens_with_none() {
        let old = r#"{"name":"A","kind":"Top","target":[0,0,0],"yaw":0,"pitch":0,"distance":5,"axes":null,"parallel":true}"#;
        let view: SavedView = serde_json::from_str(old).unwrap();
        assert_eq!(view.lens, None);
        let mut with = view.clone();
        with.lens = Some(28.0);
        let back: SavedView = serde_json::from_str(&serde_json::to_string(&with).unwrap()).unwrap();
        assert_eq!(back.lens, Some(28.0));
    }

    #[test]
    fn a_detail_hides_its_views_layers_and_its_own_once_each() {
        use crate::layouts::Detail;
        let mut doc = Document::default();
        let mut saved = view("Plan", 10.0);
        saved.hidden_layers = Some(vec![7, 9]);
        doc.save_view(saved);
        let id = doc.saved_view("Plan").unwrap().id;
        let detail = Detail {
            frame: 42,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 10.0,
            scale: None,
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: vec![9, 11],
            look: None,
        };
        assert_eq!(
            doc.detail_with_view_layers(&detail).hidden_layers,
            vec![9, 11],
            "no view"
        );
        doc.state.detail_views.insert(42, id);
        assert_eq!(
            doc.detail_with_view_layers(&detail).hidden_layers,
            vec![9, 11, 7],
            "with its view"
        );
    }

    #[test]
    fn a_view_keeps_its_layers_until_a_pane_saves_them_to_it() {
        let mut doc = Document::default();
        let mut saved = view("Plan", 10.0);
        saved.hidden_layers = Some(vec![7]);
        doc.save_view(saved);
        let id = doc.saved_view("Plan").unwrap().id;
        // The pane's own toggles are its own until they are saved to the view.
        assert_eq!(doc.view_by_id(id).unwrap().hidden_layers, Some(vec![7]));
        assert!(doc.set_view_layers(id, Some(vec![7, 9])));
        assert_eq!(doc.view_by_id(id).unwrap().hidden_layers, Some(vec![7, 9]));
        assert_eq!(doc.view_by_id(id).unwrap().name, "Plan");
        assert!(!doc.set_view_layers(999, None));
    }

    #[test]
    fn undoing_a_view_change_brings_the_view_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 10.0));
        let (before, before_views) = (doc.state().clone(), doc.views_snapshot());
        assert!(doc.rename_view("Plan", "Ground"));
        doc.record_views_change(before, before_views);
        assert!(doc.saved_view("Ground").is_some());
        assert!(doc.undo());
        assert!(doc.saved_view("Plan").is_some() && doc.saved_view("Ground").is_none());
        assert!(doc.redo());
        assert!(doc.saved_view("Ground").is_some());
    }

    #[test]
    fn a_file_keeps_the_views_their_folders_clone_folders_layers_and_sheets() {
        let path =
            std::env::temp_dir().join(format!("curva-save-audit-{}.curva", std::process::id()));
        let mut doc = Document::default();
        let hidden = doc.add_layer("Hidden".to_owned());
        let mut plan = view("Plan", 10.0);
        plan.kind = "Top".to_owned();
        plan.hidden_layers = Some(vec![hidden]);
        plan.locked = true;
        doc.save_view(plan);
        let id = doc.saved_view("Plan").unwrap().id;
        assert!(doc.create_view_folder("Plans"));
        assert!(doc.move_view("Plan", Some("Plans")));
        doc.add_clone_folder("Floors", id, &[]).unwrap();
        let paper = crate::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Sheet".to_owned(), paper, true);
        doc.place_view_in_free_space(id, sheet, None, None).unwrap();
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(opened.views(), doc.views());
        assert_eq!(opened.views_snapshot(), doc.views_snapshot());
        assert_eq!(opened.state(), doc.state());
        assert_eq!(
            opened.saved_view("Plan").unwrap().folder.as_deref(),
            Some("Plans")
        );
        assert!(opened.clone_folder("Floors").is_some());
        let (detail, _) = opened.details_on(sheet).remove(0);
        assert_eq!(
            opened.detail_with_view_layers(&detail).hidden_layers,
            vec![hidden]
        );
    }

    #[test]
    fn undo_brings_back_a_new_view_and_a_deleted_placed_view_with_its_link_and_keeps_the_camera() {
        let mut doc = Document::default();
        let (state, views) = (doc.state().clone(), doc.views_snapshot());
        let mut plan = view("Plan", 10.0);
        plan.kind = "Top".to_owned();
        doc.save_view(plan);
        doc.record_views_change(state, views);
        assert!(doc.undo());
        assert!(
            doc.saved_view("Plan").is_none(),
            "a new view undone is gone"
        );
        assert!(doc.redo());
        assert!(doc.saved_view("Plan").is_some());

        let mut ground = view("Ground", 10.0);
        ground.kind = "Top".to_owned();
        doc.save_view(ground);
        let ground_id = doc.saved_view("Ground").unwrap().id;
        let paper = crate::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Sheet".to_owned(), paper, true);
        doc.place_view_in_free_space(ground_id, sheet, None, None)
            .unwrap();
        let frame = doc.details_on(sheet)[0].0.frame;
        let (state, views) = (doc.state().clone(), doc.views_snapshot());
        assert!(doc.delete_view("Ground"));
        doc.record_views_change(state, views);
        assert!(doc.saved_view("Ground").is_none());
        assert!(doc.undo());
        assert!(
            doc.saved_view("Ground").is_some(),
            "the deleted view is back"
        );
        assert_eq!(
            doc.state().detail_views.get(&frame),
            Some(&ground_id),
            "and its link"
        );
        assert!(doc.redo());
        assert!(doc.saved_view("Ground").is_none());
        assert!(doc.undo());

        let level = doc.add_level("Level 1", 0.0).unwrap();
        // A camera move between view changes is kept: the rename goes back, the move stays.
        let (state, views) = (doc.state().clone(), doc.views_snapshot());
        assert!(doc.rename_view("Plan", "Plan two"));
        doc.record_views_change(state, views);
        let plan_id = doc.saved_view("Plan two").unwrap().id;
        doc.state
            .view_viewpoints
            .insert(plan_id, crate::viewpoints::Viewpoint::Level(level));
        assert!(doc.undo());
        assert!(doc.saved_view("Plan").is_some(), "the rename is undone");
        assert!(
            doc.state.view_viewpoints.contains_key(&plan_id),
            "the camera move is kept"
        );
    }

    #[test]
    fn a_document_from_a_state_and_its_views_can_place_a_view_and_one_from_state_alone_cannot() {
        let mut doc = Document::default();
        let mut plan = view("Plan", 10.0);
        plan.kind = "Top".to_owned();
        doc.save_view(plan);
        let id = doc.saved_view("Plan").unwrap().id;
        let size = [64.0, 48.0];
        let unit = crate::layouts::PaperUnit::Millimetres;
        let mut bare = Document::from_state(doc.state().clone());
        let sheet = bare.add_layout_sized("Thumbnail".to_owned(), size, unit);
        assert!(
            bare.place_view_in_free_space(id, sheet, None, None)
                .is_err()
        );
        let mut whole = Document::from_state_and_views(doc.state().clone(), doc.views_snapshot());
        let sheet = whole.add_layout_sized("Thumbnail".to_owned(), size, unit);
        assert!(
            whole
                .place_view_in_free_space(id, sheet, None, None)
                .is_ok()
        );
    }

    fn view(name: &str, distance: f64) -> SavedView {
        SavedView {
            id: 0,
            look: None,
            display: None,
            name: name.to_owned(),
            kind: "Perspective".to_owned(),
            target: [1.0, 2.0, 3.0],
            yaw: 0.5,
            pitch: 0.25,
            distance,
            axes: None,
            parallel: false,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: None,
        }
    }

    #[test]
    fn a_name_is_saved_once_and_found_whatever_its_case() {
        let mut doc = Document::default();
        doc.save_view(view("Entrance", 10.0));
        doc.save_view(view("entrance", 20.0));
        assert_eq!(doc.views().len(), 1);
        assert_eq!(doc.saved_view("ENTRANCE").unwrap().distance, 20.0);
        assert!(doc.delete_view("Entrance"));
        assert!(!doc.delete_view("Entrance"));
    }

    #[test]
    fn views_survive_undo_and_are_kept_in_the_file() {
        let folder = std::env::temp_dir().join(format!("curva-views-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("views.curva");
        let mut doc = Document::default();
        let before = doc.state().clone();
        doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.record_change(before);
        doc.save_view(view("Corner", 5.0));
        doc.undo();
        assert_eq!(doc.views().len(), 1);
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.views(), doc.views());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn construction_planes_are_saved_by_name_and_kept_in_the_file() {
        let folder = std::env::temp_dir().join(format!("curva-cplanes-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("cplanes.curva");
        let plane = |name: &str, z: f64| SavedCPlane {
            name: name.to_owned(),
            origin: [0.0, 0.0, z],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let mut doc = Document::default();
        doc.save_cplane(plane("Level 1", 0.0));
        doc.save_cplane(plane("LEVEL 1", 3.0));
        doc.save_cplane(plane("Roof", 9.0));
        assert_eq!(doc.cplanes().len(), 2);
        assert_eq!(doc.saved_cplane("level 1").unwrap().origin[2], 3.0);
        doc.save(&path).unwrap();
        assert_eq!(Document::open(&path).unwrap().cplanes(), doc.cplanes());
        assert!(doc.delete_cplane("roof"));
        assert!(!doc.delete_cplane("roof"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

/// For each viewport, by its standard view's key (`Top`, `Perspective`...), the view a file was
/// saved with that it should show (#479): the one of its name, else one looking the same way
/// that no other viewport has taken, as Rhino's viewports can be renamed ("Top - Floor 1").
#[must_use]
pub fn views_for_viewports<'a>(
    opened: &'a [SavedView],
    keys: &[&str],
) -> Vec<Option<&'a SavedView>> {
    let mut taken = vec![false; opened.len()];
    let mut chosen: Vec<Option<usize>> = keys
        .iter()
        .map(|key| {
            let at = opened.iter().position(|v| v.name == *key)?;
            taken[at] = true;
            Some(at)
        })
        .collect();
    for (k, key) in keys.iter().enumerate() {
        if chosen[k].is_none()
            && let Some(at) = (0..opened.len()).find(|&i| !taken[i] && opened[i].kind == *key)
        {
            taken[at] = true;
            chosen[k] = Some(at);
        }
    }
    chosen
        .into_iter()
        .map(|at| at.map(|i| &opened[i]))
        .collect()
}

#[cfg(test)]
mod opened_tests {
    use super::*;

    fn view(name: &str, kind: &str) -> SavedView {
        SavedView {
            id: 0,
            look: None,
            display: None,
            name: name.to_owned(),
            kind: kind.to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 1.0,
            axes: None,
            parallel: kind != "Perspective",
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: None,
        }
    }

    #[test]
    fn viewports_take_the_view_of_their_name_else_one_looking_their_way() {
        let opened = [
            view("Perspective", "Perspective"),
            view("Top - Floor 1", "Top"),
            view("Front", "Front"),
            view("Right", "Right"),
        ];
        let found = views_for_viewports(&opened, &["Top", "Front", "Right", "Perspective", "Back"]);
        let names: Vec<Option<&str>> = found.iter().map(|v| v.map(|v| v.name.as_str())).collect();
        assert_eq!(
            names,
            [
                Some("Top - Floor 1"),
                Some("Front"),
                Some("Right"),
                Some("Perspective"),
                None
            ]
        );
    }
}

impl Document {
    /// The saved view the active viewport shows, or `None` for the model (spec §2.2a). Not saved,
    /// and not part of undo.
    pub fn set_active_view(&mut self, view: Option<u64>) {
        self.active_view = view;
    }

    /// The saved view the active viewport shows, if any.
    #[must_use]
    pub fn active_view(&self) -> Option<u64> {
        self.active_view
    }

    /// The view of the detail being worked in on a sheet, or `None`. Not saved, not undone.
    pub fn set_entered_view(&mut self, view: Option<u64>) {
        self.entered_view = view;
    }
}
