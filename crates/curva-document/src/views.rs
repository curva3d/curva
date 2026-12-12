//! Views and construction planes saved under a name. They are kept in the file but are not part
//! of undo, so undoing a change to the model never loses one.

use crate::Document;
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// A viewport's camera, saved under a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedView {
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
    /// The folder it is listed in on the Views panel (spec `layouts-and-views-panels.md` §2.1);
    /// files leave out none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// For a flat view, paper length per model length, as a layout detail's scale is (1:50 is
    /// 0.02); `None` for a perspective view, and for one saved before scales were kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// Whether it cannot be orbited, panned or zoomed by accident.
    #[serde(default)]
    pub locked: bool,
    /// Layers hidden in this view only, by id, as a detail keeps them; files leave out none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_layers: Vec<u64>,
    /// The view's own sun, if it has one; `None` keeps the model's sun. Files leave out none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sun: Option<ViewSun>,
}

/// A view's own sun: where it shines from and how high, as the style's sun is (spec §2.1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewSun {
    /// Where it shines from, in degrees clockwise from north.
    pub compass: f32,
    /// Its height above the horizon, in degrees.
    pub height: f32,
}

impl Document {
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
    pub fn save_view(&mut self, view: SavedView) {
        match self
            .views
            .iter_mut()
            .find(|held| held.name.eq_ignore_ascii_case(&view.name))
        {
            Some(held) => *held = view,
            None => self.views.push(view),
        }
    }

    /// Forgets a saved view. Returns false if there was none with that name.
    pub fn delete_view(&mut self, name: &str) -> bool {
        let before = self.views.len();
        self.views
            .retain(|view| !view.name.eq_ignore_ascii_case(name));
        self.views.len() != before
    }

    /// Copies a saved view under a name of its own: `Name 2`, or the first of `Name 3`, `Name 4`...
    /// that no view has. The copy keeps the camera or cut, style, layers, sun, lock, scale and
    /// folder, and is independent of the view it came from. Returns the copy's name, or `None` if
    /// there is no view called `name`.
    pub fn duplicate_view(&mut self, name: &str) -> Option<String> {
        let source = self.saved_view(name)?.clone();
        let copy_name = (2..)
            .map(|n| format!("{} {n}", source.name))
            .find(|candidate| self.saved_view(candidate).is_none())?;
        let mut copy = source;
        copy.name.clone_from(&copy_name);
        self.views.push(copy);
        Some(copy_name)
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

    fn view(name: &str, distance: f64) -> SavedView {
        SavedView {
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
            folder: None,
            scale: None,
            locked: false,
            hidden_layers: Vec::new(),
            sun: None,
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

    #[test]
    fn a_view_saved_before_the_panel_fields_opens_with_them_empty() {
        let old = r#"{"name":"A","kind":"Top","target":[0,0,0],"yaw":0,"pitch":0,"distance":5,"axes":null,"parallel":true}"#;
        let view: SavedView = serde_json::from_str(old).unwrap();
        assert_eq!(view.folder, None);
        assert_eq!(view.scale, None);
        assert!(!view.locked);
        assert!(view.hidden_layers.is_empty());
        assert_eq!(view.sun, None);
    }

    #[test]
    fn a_view_keeps_its_folder_scale_lock_layers_and_sun_in_the_file() {
        let folder = std::env::temp_dir().join(format!("curva-view-fields-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("fields.curva");
        let mut plan = view("Ground plan", 30.0);
        plan.folder = Some("Submission".to_owned());
        plan.scale = Some(0.02);
        plan.locked = true;
        plan.hidden_layers = vec![3, 7];
        plan.sun = Some(ViewSun {
            compass: 135.0,
            height: 40.0,
        });
        let mut doc = Document::default();
        doc.save_view(plan.clone());
        doc.save(&path).unwrap();
        assert_eq!(
            Document::open(&path).unwrap().saved_view("GROUND PLAN"),
            Some(&plan)
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_copy_of_a_view_takes_the_next_free_number_and_keeps_its_settings() {
        let mut doc = Document::default();
        let mut top = view("Top", 30.0);
        top.folder = Some("Plans".to_owned());
        top.scale = Some(0.02);
        top.locked = true;
        top.hidden_layers = vec![4];
        top.sun = Some(ViewSun {
            compass: 90.0,
            height: 20.0,
        });
        doc.save_view(top.clone());
        assert_eq!(doc.duplicate_view("TOP").as_deref(), Some("Top 2"));
        assert_eq!(doc.duplicate_view("Top").as_deref(), Some("Top 3"));
        assert_eq!(doc.duplicate_view("top 2").as_deref(), Some("Top 2 2"));
        assert_eq!(doc.views().len(), 4);
        let mut expected = top.clone();
        expected.name = "Top 2".to_owned();
        assert_eq!(doc.saved_view("Top 2"), Some(&expected));
        assert_eq!(doc.duplicate_view("Missing"), None);
        assert_eq!(doc.views().len(), 4);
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
            folder: None,
            scale: None,
            locked: false,
            hidden_layers: Vec::new(),
            sun: None,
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
