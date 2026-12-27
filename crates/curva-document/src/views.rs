//! Views and construction planes saved under a name. They are kept in the file but are not part
//! of undo, so undoing a change to the model never loses one.

use crate::Document;
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// A rectangle in a view's own plane, in millimetres: `min` is its lower left and `max` its upper right, as
/// across and up.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewCrop {
    /// The lower left corner, across and up.
    pub min: [f64; 2],
    /// The upper right corner, across and up.
    pub max: [f64; 2],
}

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
    /// The part of the view shown, in its own plane, in millimetres; `None` shows the whole view, as before
    /// crops were kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<ViewCrop>,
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
    /// For a section view, its cut as it was last worked out: kept for when its line has gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_cut: Option<crate::section_view::SectionCut>,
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
    pub fn view_by_id(&self, id: u64) -> Option<&SavedView> {
        self.views.iter().find(|v| v.id == id)
    }

    /// The detail as it draws (spec `layouts-and-views-panels.md` §2.1). A detail that shows a saved
    /// view takes its view's direction (`kind` and `look`), its display and its hidden layers, which
    /// are added to its own so the drawing hides what either hides. Its frame, scale, pan (`target`)
    /// and distance stay its own. A detail without a view keeps its own fields.
    #[must_use]
    pub fn detail_as_drawn(&self, detail: &crate::layouts::Detail) -> crate::layouts::Detail {
        let mut shown = detail.clone();
        let Some(view) = self
            .state
            .detail_views
            .get(&detail.frame)
            .and_then(|id| self.view_by_id(*id))
        else {
            return shown;
        };
        shown.projection.clone_from(&view.kind);
        shown.look = view.look.or_else(|| {
            view.axes.and_then(|[direction, _, up]| {
                crate::layouts::DetailLook::new(direction, up, view.lens)
            })
        });
        if let Some(display) = &view.display {
            shown.display.clone_from(display);
        }
        for layer in view.hidden_layers.iter().flatten() {
            if !shown.hidden_layers.contains(layer) {
                shown.hidden_layers.push(*layer);
            }
        }
        shown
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

    /// Saves a view, replacing one with the same name. A view that is replaced keeps its id, so the details that
    /// refer to it still find it.
    pub fn save_view(&mut self, mut view: SavedView) {
        // A view saved again under a name keeps the id it had, whatever id the new one carries, so the
        // details that refer to it still find it. Any other view keeps its id only if no view holds it.
        let held_id = self
            .views
            .iter()
            .find(|held| held.name.eq_ignore_ascii_case(&view.name))
            .map(|held| held.id);
        view.id = match held_id {
            Some(id) => id,
            None if view.id != 0 && !self.views.iter().any(|held| held.id == view.id) => view.id,
            None => self.new_view_id(),
        };
        self.keep_view(view);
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

    /// Sets or clears the crop of the saved view with this id. Returns false if there is no such view.
    pub fn set_view_crop_by_id(&mut self, id: u64, crop: Option<ViewCrop>) -> bool {
        match self.views.iter_mut().find(|held| held.id == id) {
            Some(held) => {
                held.crop = crop;
                true
            }
            None => false,
        }
    }

    /// Sets or clears the crop of a saved view, ignoring case in its name. Returns false if there is no such view.
    pub fn set_view_crop(&mut self, name: &str, crop: Option<ViewCrop>) -> bool {
        match self
            .views
            .iter_mut()
            .find(|held| held.name.eq_ignore_ascii_case(name))
        {
            Some(held) => {
                held.crop = crop;
                true
            }
            None => false,
        }
    }

    /// Sets a 2D saved view's scale, the ratio its sheets show it at; None takes it away. False when no view has
    /// that id.
    pub fn set_view_scale(&mut self, id: u64, scale: Option<f64>) -> bool {
        let Some(view) = self.views.iter_mut().find(|v| v.id == id) else {
            return false;
        };
        view.scale = scale;
        // A detail that shows the view takes its scale, so its sheet's scale bar and scale text follow it.
        let frames: Vec<u64> = self
            .state
            .detail_views
            .iter()
            .filter(|(_, held)| **held == id)
            .map(|(frame, _)| *frame)
            .collect();
        for layout in &mut self.state.layouts {
            for detail in &mut layout.details {
                if frames.contains(&detail.frame) {
                    detail.scale = scale;
                }
            }
        }
        true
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
    /// Marks the view called `name` locked or unlocked. Returns whether there is such a view.
    pub fn set_view_locked(&mut self, name: &str, locked: bool) -> bool {
        match self
            .views
            .iter_mut()
            .find(|v| v.name.eq_ignore_ascii_case(name))
        {
            Some(view) => {
                view.locked = locked;
                true
            }
            None => false,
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
    fn views_saved_before_ids_are_each_given_their_own_on_opening() {
        let mut doc = Document::default();
        doc.views.push(view("A", 5.0));
        doc.views.push(view("B", 6.0));
        doc.give_missing_view_ids();
        let ids: Vec<u64> = doc.views().iter().map(|v| v.id).collect();
        assert!(
            ids.iter().all(|id| *id != 0),
            "each view has an id: {ids:?}"
        );
        assert_ne!(ids[0], ids[1], "no two views share an id: {ids:?}");
    }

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
            doc.detail_as_drawn(&detail).hidden_layers,
            vec![9, 11],
            "no view"
        );
        doc.state.detail_views.insert(42, id);
        assert_eq!(
            doc.detail_as_drawn(&detail).hidden_layers,
            vec![9, 11, 7],
            "with its view"
        );
    }

    fn view(name: &str, distance: f64) -> SavedView {
        SavedView {
            id: 0,
            crop: None,
            look: None,
            display: None,
            crop: None,
            name: name.to_owned(),
            kind: "Perspective".to_owned(),
            target: [1.0, 2.0, 3.0],
            yaw: 0.5,
            pitch: 0.25,
            distance,
            axes: None,
            parallel: false,
            section_cut: None,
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
    fn a_view_takes_a_scale_and_it_can_be_taken_away_or_changed() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 10.0));
        let id = doc.saved_view("Plan").unwrap().id;
        assert!(doc.set_view_scale(id, Some(50.0)));
        assert_eq!(doc.view_by_id(id).unwrap().scale, Some(50.0));
        // A detail showing the view follows its scale.
        let sheet = doc.add_layout(
            "Sheet".to_owned(),
            crate::layouts::paper_size("A3").unwrap(),
            true,
        );
        doc.add_detail(
            sheet,
            crate::layouts::Detail {
                crop: None,
                frame: 7,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 10.0,
                scale: Some(0.02),
                display: "Shaded".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        doc.state.detail_views.insert(7, id);
        assert!(doc.set_view_scale(id, Some(100.0)));
        assert_eq!(doc.layout(sheet).unwrap().details[0].scale, Some(100.0));
        assert!(doc.set_view_scale(id, None));
        assert_eq!(doc.view_by_id(id).unwrap().scale, None);
        assert!(!doc.set_view_scale(9_999, Some(10.0)));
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
            crop: None,
            look: None,
            display: None,
            crop: None,
            name: name.to_owned(),
            kind: kind.to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 1.0,
            axes: None,
            parallel: kind != "Perspective",
            section_cut: None,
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

#[cfg(test)]
mod crop_set_tests {
    use super::{SavedView, ViewCrop};
    use crate::Document;

    fn view(name: &str) -> SavedView {
        SavedView {
            id: 0,
            crop: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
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
            section_cut: None,
        }
    }

    #[test]
    fn a_crop_is_set_on_the_named_view_and_cleared_again() {
        let mut doc = Document::default();
        doc.save_view(view("Detail 1"));
        let crop = ViewCrop {
            min: [0.0, 0.0],
            max: [500.0, 300.0],
        };
        assert!(doc.set_view_crop("detail 1", Some(crop.clone())));
        assert_eq!(
            doc.saved_view("Detail 1").and_then(|v| v.crop.clone()),
            Some(crop)
        );
        assert!(doc.set_view_crop("Detail 1", None));
        assert_eq!(
            doc.saved_view("Detail 1").and_then(|v| v.crop.clone()),
            None
        );
        assert!(!doc.set_view_crop("Missing", None));
    }
}

impl Document {
    /// Records the right and up directions of the viewport a command works in (`None` for none). Not saved, not an
    /// undo step, and not a change to the model.
    pub fn set_view_frame(&mut self, frame: Option<[curva_kernel::Point; 2]>) {
        self.view_frame = frame;
    }

    /// The right and up directions of the viewport a command works in, if one is shown.
    #[must_use]
    pub fn view_frame(&self) -> Option<[curva_kernel::Point; 2]> {
        self.view_frame
    }
}

#[cfg(test)]
mod frame_tests {
    use crate::Document;

    #[test]
    fn the_view_frame_is_not_a_change_to_the_model() {
        let mut doc = Document::default();
        let before = (doc.unsaved_changes(), doc.undo_mark());
        doc.set_view_frame(Some([[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]));
        assert_eq!(doc.view_frame().map(|f| f[1]), Some([0.0, 0.0, 1.0]));
        assert_eq!((doc.unsaved_changes(), doc.undo_mark()), before);
        doc.set_view_frame(None);
        assert_eq!(doc.view_frame(), None);
    }
}

#[cfg(test)]
mod save_again_tests {
    use super::*;
    use crate::Document;

    fn named(name: &str, id: u64) -> SavedView {
        SavedView {
            id,
            crop: None,
            name: name.to_owned(),
            kind: "Perspective".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: false,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            section_cut: None,
        }
    }

    /// A view saved again under its name keeps its first id, whatever id it arrives with; a new view
    /// that carries an id another view holds gets a fresh one, so no two views share an id.
    #[test]
    fn saved_again_keeps_its_id_and_no_two_views_share_one() {
        let mut doc = Document::default();
        doc.save_view(named("Entrance", 0));
        let first = doc.saved_view("Entrance").expect("the view").id;
        doc.save_view(named("Entrance", 99));
        assert_eq!(doc.saved_view("Entrance").expect("the view").id, first);
        doc.save_view(named("Other", first));
        let other = doc.saved_view("Other").expect("the view").id;
        assert_ne!(other, first);
        assert_eq!(doc.views().len(), 2);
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

    }
}
