//! Views and construction planes saved under a name. They are kept in the file. A view's creation,
//! deletion, rename, folder, cut and scale are undo steps, as the model's own changes are, so
//! undo brings a deleted view back and takes a created one away. Construction planes are not yet.
//!
//! Turning a viewport's camera (orbiting in it) is not an undo step: it changes only what the
//! viewport shows, and a view keeps what it saved until the user saves it again. The one exception
//! is a detail that shows a view and is worked in: its orbit writes the view's camera back, as one
//! undo step ([`Document::set_view_camera`]).

use crate::Document;
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// A rectangle in a view's own plane, in millimetres: `min` is its lower left and `max` its upper
/// right, as across and up.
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
    /// Whether a plan from this view shows what lies above its cut (the switch "Show what is above").
    /// Files from before the switch read as not shown, as their plans looked before it.
    #[serde(default)]
    pub shows_above: bool,
    /// The level whose plan this view is, when it is a level's plan (the Floor plan button sets it).
    /// `None` for an ordinary view, and for files from before it.
    #[serde(default)]
    pub level: Option<u64>,
    /// The part of the view shown, in its own plane, in millimetres; `None` shows the whole view,
    /// as before crops were kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<ViewCrop>,
    /// The folder it is listed in on the Views panel (spec `layouts-and-views-panels.md` §2.1);
    /// `None` puts it in the kind's default folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// For a flat view, paper length per model length, as a detail's scale is (1:50 is 0.02);
    /// `None` for a perspective view, and for one saved before scales were kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// For a section view, its cut as it was last worked out: kept for when its line has gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section_cut: Option<crate::section_view::SectionCut>,
    /// The view this one is a crop of, when it is a dependent view (spec `layouts-and-views-panels.md`
    /// §5.6). It takes its camera, style, scale and layers from that view, read through it
    /// ([`Document::effective_view`]); its own fields are its name, folder, crop and lock. `None` for
    /// an ordinary view, and for files from before dependent views.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<u64>,
}

/// Whether an annotation drawn in a view (`object_view` set) shows where `view` is shown: only
/// where that same view is shown. An annotation not drawn in a view (`object_view` `None`) shows
/// everywhere. The one rule for the screen, the picks and snaps, and the printed page, so a sheet
/// on screen and its PDF agree.
#[must_use]
pub fn annotation_shows_in(object_view: Option<u64>, view: Option<u64>) -> bool {
    object_view.is_none() || object_view == view
}

/// The default for a view that does not say: its plan shows what lies above the cut.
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

    /// The saved view with this id.
    #[must_use]
    pub fn view_by_id(&self, id: u64) -> Option<&SavedView> {
        self.views.iter().find(|view| view.id == id)
    }

    /// Whether the saved view with this name is locked, ignoring case. False if there is none.
    #[must_use]
    pub fn view_locked(&self, name: &str) -> bool {
        self.saved_view(name).is_some_and(|view| view.locked)
    }

    /// Whether the saved view with this id is locked. False if there is none.
    #[must_use]
    pub fn view_id_locked(&self, id: u64) -> bool {
        self.view_by_id(id).is_some_and(|view| view.locked)
    }

    /// The view with this id as it is drawn. An ordinary view is as it is saved. A dependent view
    /// (`depends_on`) is its parent's camera, style, scale, layers and sun, with its own name, folder,
    /// crop, lock and link kept, so a change to the parent changes it. If the parent is gone, the
    /// dependent is as it was saved. `None` if there is no view with that id.
    #[must_use]
    pub fn effective_view(&self, id: u64) -> Option<SavedView> {
        let own = self.view_by_id(id)?;
        let Some(parent) = own.depends_on.and_then(|parent| self.view_by_id(parent)) else {
            return Some(own.clone());
        };
        Some(SavedView {
            id: own.id,
            name: own.name.clone(),
            folder: own.folder.clone(),
            crop: own.crop,
            locked: own.locked,
            depends_on: own.depends_on,
            ..parent.clone()
        })
    }

    /// The view a change to view `id` is made on: the parent of a dependent view, which has the
    /// camera, style and scale a dependent shows; any other view is its own. A dependent whose
    /// parent is gone is its own.
    #[must_use]
    pub fn dependency_root(&self, id: u64) -> u64 {
        self.view_by_id(id)
            .and_then(|view| view.depends_on)
            .filter(|parent| self.view_by_id(*parent).is_some())
            .unwrap_or(id)
    }

    /// The ids of the dependent views of the view with this id, oldest first.
    #[must_use]
    pub fn dependents_of(&self, id: u64) -> Vec<u64> {
        self.views
            .iter()
            .filter(|view| view.depends_on == Some(id))
            .map(|view| view.id)
            .collect()
    }

    /// Makes a dependent view of the view with id `parent`, named `name`, as one undo step (spec
    /// `layouts-and-views-panels.md` §5.6): a crop of the parent that follows it, in the parent's
    /// folder, with no crop yet (so it shows all of the parent) and not locked. Refused, with `None`
    /// and nothing changed, when there is no such parent, the parent is itself a dependent (one level
    /// only), or the name is in use. The parent may be locked. Returns the new view's id.
    pub fn add_dependent_view(&mut self, parent: u64, name: &str) -> Option<u64> {
        let source = self.view_by_id(parent)?.clone();
        if source.depends_on.is_some() || self.saved_view(name).is_some() {
            return None;
        }
        self.styles_edit(|doc| {
            let mut dependent = source;
            dependent.id = 0;
            dependent.name = name.to_owned();
            dependent.crop = None;
            dependent.locked = false;
            dependent.depends_on = Some(parent);
            doc.put_view(dependent);
            doc.saved_view(name).map(|view| view.id)
        })
    }

    /// Whether `object` is drawn in a place showing saved view `view` (`None` for the plain model,
    /// or a sheet's own drawing). An annotation drawn in a view (`object.view` is set) belongs to
    /// that view and shows only where `view` is that same view; an annotation or object not drawn
    /// in a view (`object.view` is `None`) shows everywhere. Changing a view later retags nothing.
    #[must_use]
    pub fn shows_in_view(&self, object: &crate::Object, view: Option<u64>) -> bool {
        annotation_shows_in(object.view, view)
    }

    /// The saved views grouped by the level whose plan each is, as (level id, view ids). The levels
    /// come from the lowest up; a level no longer in the model follows them, by id; views with no
    /// level come last. Each group's views are oldest first. One call gives the Views panel every
    /// group.
    #[must_use]
    pub fn views_by_level(&self) -> Vec<(Option<u64>, Vec<u64>)> {
        let mut groups: Vec<(Option<u64>, Vec<u64>)> = Vec::new();
        for view in &self.views {
            match groups.iter_mut().find(|(level, _)| *level == view.level) {
                Some((_, ids)) => ids.push(view.id),
                None => groups.push((view.level, vec![view.id])),
            }
        }
        groups.sort_by(|(a, _), (b, _)| {
            let (rank_a, elevation_a, id_a) = self.level_sort_key(*a);
            let (rank_b, elevation_b, id_b) = self.level_sort_key(*b);
            rank_a
                .cmp(&rank_b)
                .then(elevation_a.total_cmp(&elevation_b))
                .then(id_a.cmp(&id_b))
        });
        groups
    }

    /// Where a level's group sorts: a level in the model by its elevation (rank 0), a level no
    /// longer in it by id (rank 1), and no level last (rank 2).
    fn level_sort_key(&self, level: Option<u64>) -> (u8, f64, u64) {
        match level {
            Some(id) => match self.state.levels.get(id) {
                Some(found) => (0, found.elevation, id),
                None => (1, 0.0, id),
            },
            None => (2, 0.0, 0),
        }
    }

    /// `base` if no saved view has that name, else `base 2`, `base 3` and so on: the first one
    /// that is free, as a copy or a new view takes its default name.
    #[must_use]
    pub fn unused_view_name(&self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut number = 2;
        while self.saved_view(&name).is_some() {
            name = format!("{base} {number}");
            number += 1;
        }
        name
    }

    /// A view id no saved view has had this session, so a reference to a view never comes to point
    /// at another one.
    fn new_view_id(&mut self) -> u64 {
        let highest = self.views.iter().map(|view| view.id).max().unwrap_or(0);
        self.next_view_id = self.next_view_id.max(highest) + 1;
        self.next_view_id
    }

    /// Saves a view, replacing one with the same name, as one undo step. A view replaced keeps its
    /// id, so a reference to it still finds it; a new view keeps the id it carries if no other view
    /// has that id. A locked view is not replaced: false, and nothing changes.
    pub fn save_view(&mut self, view: SavedView) -> bool {
        if self.view_locked(&view.name) {
            return false;
        }
        self.styles_edit(|doc| doc.put_view(view));
        true
    }

    /// Copies the saved view with this id under `name`, as `DuplicateView` does, and copies with it
    /// the annotation drawn in that view (the objects whose `view` is it): each copy gets an id of
    /// its own, the same shape and layer, and is drawn in the copy. Model objects are not copied.
    /// One undo step. `None` if there is no view with that id or the name is in use.
    pub fn duplicate_view_with_annotation(&mut self, view: u64, name: &str) -> Option<u64> {
        let source = self.view_by_id(view)?.clone();
        if self.saved_view(name).is_some() {
            return None;
        }
        self.styles_edit(|doc| {
            let mut copy = source;
            copy.id = 0;
            copy.name = name.to_owned();
            doc.put_view(copy);
            let new_view = doc.saved_view(name)?.id;
            let drawn: Vec<crate::Object> = doc
                .state
                .objects
                .iter()
                .filter(|object| object.view == Some(view))
                .map(|object| crate::Object {
                    group: None,
                    recipe: None,
                    live: None,
                    input_of: None,
                    view: Some(new_view),
                    ..(**object).clone()
                })
                .collect();
            for mut object in drawn {
                object.id = doc.state.next_id;
                doc.state.next_id += 1;
                doc.state.objects.push(std::sync::Arc::new(object));
            }
            Some(new_view)
        })
    }

    /// Locks or unlocks the saved view with this name, as one undo step. False if there is none
    /// with that name. Locking is not refused by the lock.
    pub fn set_view_locked(&mut self, name: &str, locked: bool) -> bool {
        let mut found = false;
        self.styles_edit(|doc| {
            if let Some(view) = doc
                .views
                .iter_mut()
                .find(|view| view.name.eq_ignore_ascii_case(name))
            {
                view.locked = locked;
                found = true;
            }
        });
        found
    }

    /// Saves a view as [`Self::save_view`] does, without an undo step: for a file's views brought
    /// in with the file, and inside an edit that is already one undo step.
    pub fn put_view(&mut self, mut view: SavedView) {
        let held = self
            .views
            .iter()
            .position(|held| held.name.eq_ignore_ascii_case(&view.name));
        view.id = match held {
            Some(at) => self.views[at].id,
            None if view.id != 0 && !self.views.iter().any(|held| held.id == view.id) => view.id,
            None => self.new_view_id(),
        };
        let replaced = held.is_some();
        let id = view.id;
        match held {
            Some(at) => self.views[at] = view,
            None => self.views.push(view),
        }
        if replaced {
            self.follow_set_up(id);
        }
    }

    /// Sets or clears the crop of the saved view with this id, as one undo step. False if no view
    /// has that id.
    pub fn set_view_crop_by_id(&mut self, id: u64, crop: Option<ViewCrop>) -> bool {
        if self.view_id_locked(id) {
            return false;
        }
        let mut found = false;
        self.styles_edit(|doc| {
            if let Some(held) = doc.views.iter_mut().find(|held| held.id == id) {
                held.crop = crop;
                found = true;
            }
        });
        found
    }

    /// Sets or clears the scale of the saved view with this id, as one undo step. False if no view
    /// has that id.
    pub fn set_view_scale(&mut self, id: u64, scale: Option<f64>) -> bool {
        // A dependent view's scale is its parent's: the change is made on the parent.
        let id = self.dependency_root(id);
        if self.view_id_locked(id) {
            return false;
        }
        let mut found = false;
        self.styles_edit(|doc| {
            let before = doc.view_by_id(id).map(|view| view.scale);
            if let Some(held) = doc.views.iter_mut().find(|held| held.id == id) {
                held.scale = scale;
                found = true;
            }
            // A detail that follows the view's scale keeps its model extent: its frame is resized
            // about its centre by the change of scale, so the frame stays where it was. The same
            // goes for the details that show a dependent view of it.
            if let Some(before) = before {
                doc.resize_following_frames(id, before, scale);
                for dependent in doc.dependents_of(id) {
                    doc.resize_following_frames(dependent, before, scale);
                }
            }
            doc.follow_set_up(id);
        });
        found
    }

    /// Sets the camera of the saved view with this id (its target, yaw, pitch, distance, fixed axes,
    /// projection and lens; its name, kind, style, layers and crop stay), as one undo step. The
    /// detail with frame `frame` is changed by `framing` in the same step, so a detail that shows
    /// the view keeps its own framing. False, and nothing changes, if there is no view with that id
    /// or the view is locked.
    pub fn set_view_camera(
        &mut self,
        id: u64,
        camera: &SavedView,
        frame: u64,
        framing: impl FnOnce(&mut crate::layouts::Detail),
    ) -> bool {
        // A dependent view has no camera of its own: the camera is its parent's.
        let id = self.dependency_root(id);
        if self.view_id_locked(id) || self.view_by_id(id).is_none() {
            return false;
        }
        let mut framing = Some(framing);
        self.styles_edit(|doc| {
            if let Some(held) = doc.views.iter_mut().find(|held| held.id == id) {
                held.target = camera.target;
                held.yaw = camera.yaw;
                held.pitch = camera.pitch;
                held.distance = camera.distance;
                held.axes = camera.axes;
                held.parallel = camera.parallel;
                held.lens = camera.lens;
            }
            if let Some(change) = framing.take() {
                if let Some(detail) = doc
                    .state
                    .layouts
                    .iter_mut()
                    .flat_map(|layout| layout.details.iter_mut())
                    .find(|detail| detail.frame == frame)
                {
                    change(detail);
                }
            }
        });
        true
    }

    /// Makes a plan view for each level in `levels`, copied from the Top view `from`: the same
    /// camera, cut, scale, style and folder, looking down at the level's cut plane, and named
    /// `Plan, <level>` (the next free name). All of them are one undo step. `None` if no view has
    /// the id `from`, or it is not a Top view; otherwise the new views' ids, in the order given.
    /// A level not in the model is skipped.
    pub fn add_plan_views(&mut self, from: u64, levels: &[u64]) -> Option<Vec<u64>> {
        let base = self.view_by_id(from)?.clone();
        if base.kind != "Top" {
            return None;
        }
        let plans: Vec<(String, f64)> = levels
            .iter()
            .filter_map(|id| self.state.levels.get(*id))
            .map(|level| (level.name.clone(), level.elevation + level.cut_height))
            .collect();
        let mut ids = Vec::new();
        self.styles_edit(|doc| {
            for (level, height) in plans {
                let name = doc.unused_view_name(&format!("Plan, {level}"));
                let mut view = base.clone();
                view.id = 0;
                view.target[2] = height;
                view.name.clone_from(&name);
                doc.put_view(view);
                if let Some(id) = doc.saved_view(&name).map(|view| view.id) {
                    ids.push(id);
                }
            }
        });
        Some(ids)
    }

    /// Makes an elevation view looking at the model from one of the four flat directions (`Front`,
    /// `Right`, `Back`, `Left`), in the Elevation folder, under a name made unique from the
    /// direction. Its kind is the direction, as a flat view's is. One undo step. None for any other
    /// direction.
    pub fn add_elevation_view(&mut self, direction: &str) -> Option<u64> {
        let (_, looking, _) = *crate::layouts::FLAT_VIEWS
            .iter()
            .find(|(key, _, _)| *key == direction && *key != "Top" && *key != "Bottom")?;
        let name = self.unused_view_name(direction);
        let mut id = None;
        self.styles_edit(|doc| {
            doc.put_view(SavedView {
                id: 0,
                name: name.clone(),
                kind: direction.to_owned(),
                target: [0.0; 3],
                yaw: (-looking[1]).atan2(-looking[0]),
                pitch: (-looking[2]).clamp(-1.0, 1.0).asin(),
                distance: 10.0,
                axes: None,
                parallel: true,
                lens: None,
                style: None,
                hidden_layers: None,
                sun: None,
                locked: false,
                crop: None,
                folder: Some("Elevation".to_owned()),
                scale: None,
                section_cut: None,
                depends_on: None,
                shows_above: false,
                level: None,
            });
            id = doc.saved_view(&name).map(|view| view.id);
        });
        id
    }

    /// Brings a plan or section view up to date with its model, as one undo step: a section view
    /// that has a section line takes the cut the line makes now; a plan view (a Top view with a
    /// level) looks down at the level's cut plane at its current height. False for a view with
    /// neither, a locked view, or a line that makes no cut.
    pub fn update_view(&mut self, view: u64) -> bool {
        let view = self.dependency_root(view);
        let Some(saved) = self.view_by_id(view).cloned() else {
            return false;
        };
        if saved.locked {
            return false;
        }
        let line = saved
            .section_cut
            .as_ref()
            .map(|cut| cut.line)
            .filter(|line| *line != 0);
        if let Some(line) = line {
            let Some(cut) = self.section_cut_of_line(line) else {
                return false;
            };
            self.styles_edit(|doc| {
                if let Some(held) = doc.views.iter_mut().find(|held| held.id == view) {
                    held.section_cut = Some(cut);
                }
            });
            return true;
        }
        let height = saved
            .level
            .and_then(|id| self.state.levels.get(id))
            .map(|level| level.elevation + level.cut_height);
        match height {
            Some(height) if saved.kind == "Top" => {
                self.styles_edit(|doc| {
                    if let Some(held) = doc.views.iter_mut().find(|held| held.id == view) {
                        held.target[2] = height;
                    }
                });
                true
            }
            _ => false,
        }
    }

    /// Gives every saved view an id, as files saved before ids were kept have none. Not an undo
    /// step: it is done on opening, before any change.
    pub fn give_missing_view_ids(&mut self) {
        for index in 0..self.views.len() {
            if self.views[index].id == 0 {
                let id = self.new_view_id();
                self.views[index].id = id;
            }
        }
    }

    /// Gives each detail that shows no saved view one made from its own camera, in a folder named
    /// after its layout, and makes the detail show it (spec `layouts-and-views-panels.md` §4), so an
    /// older file keeps its sheets as they were. Not an undo step: it is done on opening, before any
    /// change, and the file is not marked changed. A detail that shows a view is left as it is.
    pub fn give_details_views(&mut self) {
        for layout_index in 0..self.state.layouts.len() {
            let layout_name = self.state.layouts[layout_index].name.clone();
            for detail_index in 0..self.state.layouts[layout_index].details.len() {
                let detail = self.state.layouts[layout_index].details[detail_index].clone();
                if detail.view.is_some() {
                    continue;
                }
                let name =
                    self.unused_view_name(&format!("{layout_name}, detail {}", detail_index + 1));
                let mut view = view_from_detail(&detail, &name, &layout_name);
                view.id = self.new_view_id();
                let id = view.id;
                self.views.push(view);
                self.state.layouts[layout_index].details[detail_index].view = Some(id);
            }
        }
    }

    /// Makes a saved view from the detail framed by `frame` on sheet `layout`, as it is set up:
    /// named `name` (the next free name), listed in the folder named after its sheet, and the detail
    /// shows it (spec `layouts-and-views-panels.md` §4). One undo step. The new view's id, or `None`
    /// when no detail on that sheet has that frame.
    pub fn view_for_detail(&mut self, layout: u64, frame: u64, name: &str) -> Option<u64> {
        let sheet = self.layout(layout)?;
        let detail = sheet.details.iter().find(|d| d.frame == frame)?.clone();
        let folder = sheet.name.clone();
        let name = self.unused_view_name(name);
        self.styles_edit(|doc| {
            doc.put_view(view_from_detail(&detail, &name, &folder));
            let made = doc.saved_view(&name)?.id;
            if let Some(held) = doc
                .state
                .layouts
                .iter_mut()
                .filter(|l| l.id == layout)
                .flat_map(|l| l.details.iter_mut())
                .find(|d| d.frame == frame)
            {
                held.view = Some(made);
            }
            Some(made)
        })
    }

    /// Forgets a saved view, as one undo step. Returns false if there was none with that name. A
    /// detail that shows it keeps its picture (frame, target, scale, display, look and hidden
    /// layers) and loses the link. A dependent view of it keeps what it showed: it takes the
    /// deleted view's camera, style, scale, layers and sun, and loses its link.
    pub fn delete_view(&mut self, name: &str) -> bool {
        if self.view_locked(name) {
            return false;
        }
        let mut removed = false;
        self.styles_edit(|doc| {
            let gone: Vec<u64> = doc
                .views
                .iter()
                .filter(|view| view.name.eq_ignore_ascii_case(name))
                .map(|view| view.id)
                .collect();
            for detail in doc
                .state
                .layouts
                .iter_mut()
                .flat_map(|l| l.details.iter_mut())
            {
                if detail.view.is_some_and(|id| gone.contains(&id)) {
                    detail.view = None;
                }
            }
            // A clone view folder's record of the view goes with it, so no record points to a
            // missing view. Undo restores both, as one step.
            for folder in doc.state.clone_view_folders.iter_mut() {
                folder.views.retain(|cv| !gone.contains(&cv.view));
                folder.lost_level_views.retain(|id| !gone.contains(id));
            }
            // A dependent view of a deleted view takes the deleted view's camera, style, scale, layers
            // and sun (as `effective_view` reads them) and stops following anything, so it shows what
            // it showed before. Its own name, folder, crop and lock are kept. One undo step.
            let parents: Vec<SavedView> = doc
                .views
                .iter()
                .filter(|view| gone.contains(&view.id))
                .cloned()
                .collect();
            for dependent in doc.views.iter_mut() {
                let Some(parent) = dependent
                    .depends_on
                    .and_then(|id| parents.iter().find(|view| view.id == id))
                else {
                    continue;
                };
                *dependent = SavedView {
                    id: dependent.id,
                    name: dependent.name.clone(),
                    folder: dependent.folder.clone(),
                    crop: dependent.crop,
                    locked: dependent.locked,
                    depends_on: None,
                    ..parent.clone()
                };
            }
            let before = doc.views.len();
            doc.views
                .retain(|view| !view.name.eq_ignore_ascii_case(name));
            removed = doc.views.len() != before;
        });
        removed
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

    /// Renames a saved view, as one undo step. False if there was none called `old`, or `new` is
    /// another one's name (#776).
    pub fn rename_view(&mut self, old: &str, new: &str) -> bool {
        if self.view_locked(old) {
            return false;
        }
        let mut renamed = false;
        self.styles_edit(|doc| {
            let taken = doc
                .views
                .iter()
                .any(|v| v.name.eq_ignore_ascii_case(new) && !v.name.eq_ignore_ascii_case(old));
            if let Some(view) = doc
                .views
                .iter_mut()
                .find(|v| v.name.eq_ignore_ascii_case(old))
                .filter(|_| !taken)
            {
                new.clone_into(&mut view.name);
                renamed = true;
            }
        });
        renamed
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

    /// A view saved before the level field has no level: it is an ordinary view, not a level's plan.
    #[test]
    fn a_view_from_before_the_level_field_is_no_level() {
        let mut json = serde_json::to_value(view("Top", 1.0)).unwrap();
        json.as_object_mut().unwrap().remove("level");
        let back: SavedView = serde_json::from_value(json).unwrap();
        assert_eq!(back.level, None);
        // A view from before the switch reads as not showing what is above, as it looked.
        let mut old_json = serde_json::to_value(view("Top", 1.0)).unwrap();
        old_json.as_object_mut().unwrap().remove("shows_above");
        let old: SavedView = serde_json::from_value(old_json).unwrap();
        assert!(!old.shows_above, "an old view does not show what is above");
        let plan = SavedView {
            level: Some(7),
            ..view("Plan, 1", 1.0)
        };
        let round: SavedView =
            serde_json::from_value(serde_json::to_value(&plan).unwrap()).unwrap();
        assert_eq!(round.level, Some(7));
    }

    fn view(name: &str, distance: f64) -> SavedView {
        SavedView {
            shows_above: true,
            level: None,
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
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn an_unused_view_name_counts_up_from_the_base() {
        let mut doc = Document::default();
        assert_eq!(doc.unused_view_name("Top"), "Top");
        doc.save_view(view("Top", 10.0));
        assert_eq!(doc.unused_view_name("Top"), "Top 2");
        doc.save_view(view("Top 2", 10.0));
        assert_eq!(doc.unused_view_name("Top"), "Top 3");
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
    fn creating_a_view_is_an_undo_step_and_undo_takes_it_away_redo_brings_it_back() {
        let folder = std::env::temp_dir().join(format!("curva-views-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("views.curva");
        let mut doc = Document::default();
        let before = doc.state().clone();
        doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.record_change(before);
        doc.save_view(view("Corner", 5.0));
        doc.undo();
        assert!(doc.views().is_empty());
        assert_eq!(doc.state().objects.len(), 1);
        assert!(doc.redo());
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
    fn a_new_view_is_gone_after_undo_and_a_deleted_one_comes_back_with_its_id() {
        let mut doc = Document::default();
        doc.save_view(view("Entrance", 10.0));
        let id = doc.saved_view("Entrance").unwrap().id;
        assert!(doc.delete_view("Entrance"));
        assert!(doc.views().is_empty());
        assert!(doc.undo());
        assert_eq!(doc.view_by_id(id).map(|v| v.distance), Some(10.0));
        assert!(doc.undo());
        assert!(doc.views().is_empty());
    }

    #[test]
    fn a_rename_is_one_undo_step_and_undo_brings_the_old_name_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 5.0));
        assert!(doc.rename_view("Plan", "Ground"));
        assert!(doc.saved_view("Plan").is_none());
        assert!(doc.undo());
        assert!(doc.saved_view("Plan").is_some());
        assert!(doc.saved_view("Ground").is_none());
    }

    #[test]
    fn a_scale_change_is_one_undo_step_and_undo_brings_the_old_scale_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 5.0));
        let id = doc.saved_view("Plan").unwrap().id;
        assert!(doc.set_view_scale(id, Some(0.02)));
        assert!(doc.set_view_scale(id, Some(0.01)));
        assert_eq!(doc.view_by_id(id).unwrap().scale, Some(0.01));
        assert!(doc.undo());
        assert_eq!(doc.view_by_id(id).unwrap().scale, Some(0.02));
    }

    #[test]
    fn a_command_and_a_panel_edit_are_each_one_step_and_redo_brings_each_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 5.0));
        assert!(doc.rename_view("Plan", "Ground plan"));
        let id = doc.saved_view("Ground plan").unwrap().id;
        let before = doc.view_by_id(id).unwrap().scale;
        assert!(doc.set_view_scale(id, Some(0.01)));
        assert!(doc.undo());
        assert_eq!(doc.view_by_id(id).unwrap().scale, before);
        assert!(doc.undo());
        assert!(doc.saved_view("Plan").is_some());
        assert!(doc.redo());
        assert!(doc.saved_view("Ground plan").is_some());
        assert!(doc.redo());
        assert_eq!(doc.view_by_id(id).unwrap().scale, Some(0.01));
    }

    #[test]
    fn a_locked_view_refuses_rename_delete_and_scale_and_the_undo_stack_is_unchanged() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 5.0));
        let id = doc.saved_view("Plan").unwrap().id;
        assert!(doc.set_view_locked("Plan", true));
        let locked = doc.views().to_vec();
        assert!(!doc.rename_view("Plan", "Ground"));
        assert!(!doc.delete_view("Plan"));
        assert!(!doc.set_view_scale(id, Some(0.02)));
        assert!(!doc.set_view_crop_by_id(id, None));
        assert_eq!(doc.views(), locked.as_slice());
        // The refusals made no undo step: undo takes back only the lock, then the view's saving.
        assert!(doc.undo());
        assert!(!doc.saved_view("Plan").unwrap().locked);
        assert!(doc.undo());
        assert!(doc.views().is_empty());
        assert!(!doc.undo());
    }

    /// A locked view of a level's clone view folder keeps the level: its name is the blocker, and
    /// the removal is refused with the level left in the model.
    #[test]
    fn a_locked_clone_view_names_the_level_it_keeps_and_the_removal_is_refused() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 5.0));
        let set_up = doc.saved_view("Plan").unwrap().id;
        let ground = doc.add_level("Ground", 0.0).unwrap();
        assert_eq!(
            doc.add_clone_view_folder("Floors", set_up, &[ground], false),
            Ok(())
        );
        let cloned = doc.clone_view_folder("Floors").unwrap().views[0].view;
        let name = doc.view_by_id(cloned).unwrap().name.clone();
        assert!(doc.set_view_locked(&name, true));
        assert_eq!(doc.level_removal_blocker(ground), Some(name));
        assert!(!doc.remove_level(ground));
        assert!(doc.state().levels.get(ground).is_some());
    }

    #[test]
    fn unlocking_lets_a_rename_through_and_a_locked_view_is_not_saved_over() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", 5.0));
        assert!(doc.set_view_locked("PLAN", true));
        assert!(!doc.save_view(view("Plan", 9.0)));
        assert_eq!(doc.saved_view("Plan").unwrap().distance, 5.0);
        assert!(doc.set_view_locked("Plan", false));
        assert!(doc.rename_view("Plan", "Ground"));
        assert!(doc.saved_view("Ground").is_some());
    }

    #[test]
    fn views_are_grouped_by_level_with_the_views_of_no_level_last() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        doc.save_view(SavedView {
            level: Some(ground),
            ..view("Ground plan", 5.0)
        });
        doc.save_view(view("Entrance", 5.0));
        doc.save_view(SavedView {
            level: Some(ground),
            ..view("Ground plan 2", 5.0)
        });
        let id = |name: &str| doc.saved_view(name).expect("the view").id;
        let expected = vec![
            (Some(ground), vec![id("Ground plan"), id("Ground plan 2")]),
            (None, vec![id("Entrance")]),
        ];
        assert_eq!(doc.views_by_level(), expected);
    }

    #[test]
    fn a_view_of_a_level_no_longer_in_the_model_groups_under_its_id() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3000.0).expect("a level");
        doc.save_view(SavedView {
            level: Some(first),
            ..view("First plan", 5.0)
        });
        doc.save_view(SavedView {
            level: Some(999),
            ..view("Gone plan", 5.0)
        });
        doc.save_view(SavedView {
            level: Some(ground),
            ..view("Ground plan", 5.0)
        });
        doc.save_view(view("Entrance", 5.0));
        let id = |name: &str| doc.saved_view(name).expect("the view").id;
        let groups = doc.views_by_level();
        assert_eq!(
            groups,
            vec![
                (Some(ground), vec![id("Ground plan")]),
                (Some(first), vec![id("First plan")]),
                (Some(999), vec![id("Gone plan")]),
                (None, vec![id("Entrance")]),
            ]
        );
    }

    fn cut() -> crate::section_view::SectionCut {
        crate::section_view::SectionCut {
            origin: [0.0, 0.0, 0.0],
            along: [1.0, 0.0, 0.0],
            keep: [0.0, 1.0, 0.0],
            stretches: vec![crate::section_view::Stretch {
                from: 0.0,
                to: 4.0,
                offset: 0.0,
            }],
            depth: 3.0,
            line: 0,
        }
    }

    #[test]
    fn a_view_keeps_its_id_crop_folder_scale_and_cut_in_the_file() {
        let folder = std::env::temp_dir().join(format!("curva-view-fields-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("fields.curva");
        let mut doc = Document::default();
        let mut section = view("Section A", 10.0);
        section.kind = "Section".to_owned();
        section.crop = Some(ViewCrop {
            min: [-1.0, -2.0],
            max: [3.0, 4.0],
        });
        section.folder = Some("Sections".to_owned());
        section.scale = Some(0.02);
        section.section_cut = Some(cut());
        doc.save_view(section);
        // The first view given out this session has id 1.
        assert_eq!(doc.saved_view("section a").unwrap().id, 1);
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.views(), doc.views());
        let back = opened.view_by_id(1).unwrap();
        assert_eq!(back.name, "Section A");
        assert_eq!(back.folder.as_deref(), Some("Sections"));
        assert_eq!(back.scale, Some(0.02));
        assert_eq!(back.section_cut, Some(cut()));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_view_saved_again_is_changed_for_every_reader_under_one_id() {
        let mut doc = Document::default();
        doc.save_view(view("Entrance", 10.0));
        let id = doc.saved_view("Entrance").unwrap().id;
        assert_eq!(id, 1);
        // Saved again under the same name (in another case), with no id given: it keeps id 1.
        doc.save_view(view("ENTRANCE", 20.0));
        assert_eq!(doc.views().len(), 1);
        assert_eq!(doc.view_by_id(id).unwrap().distance, 20.0);
        assert_eq!(doc.saved_view("Entrance").unwrap().distance, 20.0);
        let crop = ViewCrop {
            min: [0.0, 0.0],
            max: [1.0, 1.0],
        };
        assert!(doc.set_view_crop_by_id(id, Some(crop)));
        assert!(doc.set_view_scale(id, Some(0.01)));
        let seen = doc.saved_view("entrance").unwrap();
        assert_eq!(seen.crop, Some(crop));
        assert_eq!(seen.scale, Some(0.01));
        assert!(!doc.set_view_scale(99, None));
    }

    #[test]
    fn a_view_saved_before_its_new_fields_opens_with_none_of_them() {
        let old = r#"{"name":"A","kind":"Top","target":[0,0,0],"yaw":0,"pitch":0,"distance":5,"axes":null,"parallel":true}"#;
        let view: SavedView = serde_json::from_str(old).unwrap();
        assert_eq!(view.id, 0);
        assert_eq!(view.crop, None);
        assert_eq!(view.folder, None);
        assert_eq!(view.scale, None);
        assert_eq!(view.section_cut, None);
    }

    #[test]
    fn views_in_an_older_file_open_as_views_with_ids() {
        let folder = std::env::temp_dir().join(format!("curva-old-views-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("old-views.curva");
        let contents = crate::FileContents {
            format: crate::FORMAT.to_owned(),
            version: crate::migrate::CURRENT,
            state: Document::default().state().clone(),
            views: Vec::new(),
            cplanes: Vec::new(),
            styles: Vec::new(),
        };
        let old = r#"{"name":"Old","kind":"Top","target":[0,0,0],"yaw":0,"pitch":0,"distance":5,"axes":null,"parallel":true}"#;
        let text = serde_json::to_string(&contents).unwrap().replace(
            "\"views\":[],\"cplanes\":[]",
            &format!("\"views\":[{old}],\"cplanes\":[]"),
        );
        assert!(text.contains("\"name\":\"Old\""));
        std::fs::write(&path, text).unwrap();
        let mut opened = Document::open(&path).unwrap();
        let found = opened.saved_view("old").unwrap();
        assert_eq!(found.id, 1);
        assert_eq!(found.distance, 5.0);
        assert_eq!(found.crop, None);
        assert_eq!(opened.view_by_id(1).map(|v| v.name.as_str()), Some("Old"));
        // A view made after opening takes the next id, not one the file's views hold.
        opened.save_view(view("New", 2.0));
        assert_eq!(opened.saved_view("New").unwrap().id, 2);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

/// The saved view that draws a detail exactly as the detail draws itself (see
/// [`Document::give_details_views`]): its kind and look, its style (the detail's display), its hidden
/// layers, its scale and its lock. Its camera (target, distance and direction) is the detail's own.
/// A flat detail with no look of its own gets no axes, as a standard flat view has none.
#[must_use]
pub fn view_from_detail(detail: &crate::layouts::Detail, name: &str, folder: &str) -> SavedView {
    let (direction, up) = detail.line_of_sight();
    let axes =
        if detail.look.is_none() && crate::layouts::flat_view_axes(&detail.projection).is_some() {
            None
        } else {
            let right = [
                direction[1] * up[2] - direction[2] * up[1],
                direction[2] * up[0] - direction[0] * up[2],
                direction[0] * up[1] - direction[1] * up[0],
            ];
            Some([direction, right, up])
        };
    SavedView {
        id: 0,
        name: name.to_owned(),
        kind: detail.projection.clone(),
        target: detail.target,
        yaw: (-direction[1]).atan2(-direction[0]),
        pitch: (-direction[2]).clamp(-1.0, 1.0).asin(),
        distance: detail.distance,
        axes,
        parallel: detail.is_flat(),
        lens: detail.look.and_then(|look| look.lens),
        style: Some(detail.display.clone()),
        hidden_layers: Some(detail.hidden_layers.clone()),
        sun: None,
        locked: detail.locked,
        shows_above: false,
        level: None,
        crop: None,
        folder: Some(folder.to_owned()),
        scale: detail.scale,
        section_cut: None,
        depends_on: None,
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
mod annotation_copy_tests {
    use super::*;
    use crate::annotation::{Annotation, Dimension, DimensionKind};
    use curva_kernel::Curve;

    fn plan() -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: "Plan".to_owned(),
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
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
            depends_on: None,
        }
    }

    fn dimension(x: f64) -> Annotation {
        Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [x, 0.0, 0.0],
            second: [x + 1000.0, 0.0, 0.0],
            line: [0.0, 300.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
            text_offset: None,
        })
    }

    /// Draws the object in the view (not an undo step: the tests set up the file, not an edit).
    fn draw_in(doc: &mut Document, id: u64, view: u64) {
        let object = doc.state.objects.iter_mut().find(|o| o.id == id).unwrap();
        std::sync::Arc::make_mut(object).view = Some(view);
    }

    /// The ids of the objects drawn in the view, in file order.
    fn drawn_in(doc: &Document, view: u64) -> Vec<u64> {
        doc.state
            .objects
            .iter()
            .filter(|o| o.view == Some(view))
            .map(|o| o.id)
            .collect()
    }

    fn shape_of(doc: &Document, id: u64) -> crate::Shape {
        doc.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
            .clone()
    }

    /// A plan with two dimensions drawn in it and one model curve.
    fn setup() -> (Document, u64, u64, u64, u64) {
        let mut doc = Document::default();
        doc.save_view(plan());
        let plan_id = doc.saved_view("Plan").unwrap().id;
        let a = doc.add_annotation(dimension(0.0));
        let b = doc.add_annotation(dimension(2000.0));
        let model = doc.add(Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap());
        draw_in(&mut doc, a, plan_id);
        draw_in(&mut doc, b, plan_id);
        (doc, plan_id, a, b, model)
    }

    #[test]
    fn a_plain_duplicate_copies_no_annotation_and_the_duplicate_with_annotation_copies_the_two() {
        let (mut doc, plan_id, a, b, _model) = setup();
        let objects = doc.state.objects.len();
        // A plain Duplicate saves a copy of the view as `DuplicateView` does, and no object.
        let mut plain = doc.saved_view("Plan").unwrap().clone();
        plain.id = 0;
        plain.name = "Plain".to_owned();
        doc.save_view(plain);
        let plain_id = doc.saved_view("Plain").unwrap().id;
        assert!(drawn_in(&doc, plain_id).is_empty());
        assert_eq!(doc.state.objects.len(), objects);

        let with = doc.duplicate_view_with_annotation(plan_id, "Copy").unwrap();
        assert_eq!(doc.saved_view("Copy").unwrap().id, with);
        let copies = drawn_in(&doc, with);
        assert_eq!(copies.len(), 2);
        assert!(!copies.contains(&a) && !copies.contains(&b));
        // The copies have the same shapes; the model curve is not copied.
        assert_eq!(shape_of(&doc, copies[0]), shape_of(&doc, a));
        assert_eq!(shape_of(&doc, copies[1]), shape_of(&doc, b));
        assert_eq!(doc.state.objects.len(), objects + 2);
    }

    #[test]
    fn one_undo_removes_the_duplicate_view_and_its_copies_together() {
        let (mut doc, plan_id, _, _, _) = setup();
        let objects = doc.state.objects.len();
        let before = doc.views().len();
        let with = doc.duplicate_view_with_annotation(plan_id, "Copy").unwrap();
        assert_eq!(drawn_in(&doc, with).len(), 2);
        assert!(doc.undo());
        assert!(doc.saved_view("Copy").is_none());
        assert_eq!(doc.views().len(), before);
        assert_eq!(doc.state.objects.len(), objects);
        assert!(drawn_in(&doc, with).is_empty());
    }

    #[test]
    fn the_original_view_and_its_annotation_are_unchanged() {
        let (mut doc, plan_id, a, b, _) = setup();
        let original = doc.saved_view("Plan").unwrap().clone();
        doc.duplicate_view_with_annotation(plan_id, "Copy").unwrap();
        assert_eq!(doc.saved_view("Plan").unwrap(), &original);
        assert_eq!(drawn_in(&doc, plan_id), vec![a, b]);
    }
}

#[cfg(test)]
mod opened_tests {
    use super::*;

    fn view(name: &str, kind: &str) -> SavedView {
        SavedView {
            shows_above: true,
            level: None,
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
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
            depends_on: None,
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
mod annotation_tag_tests {
    use crate::annotation::{Annotation, Text, TextAlign};
    use crate::{Document, Shape};
    use curva_kernel::Curve;

    fn note() -> Annotation {
        Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: "note".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::default(),
            style: 0,
        })
    }

    fn model() -> Shape {
        Shape::Curve(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap())
    }

    fn view_of(doc: &Document, id: u64) -> Option<u64> {
        doc.state()
            .objects
            .iter()
            .find(|object| object.id == id)
            .and_then(|object| object.view)
    }

    #[test]
    fn a_drawing_command_tags_what_it_adds_with_its_view_and_a_model_object_is_not_tagged() {
        let mut doc = Document::default();
        let first = doc.next_object_id();
        let note_id = doc.add_annotation(note());
        let model_id = doc.add_shape(model());
        doc.tag_annotations_since(first, Some(7));
        assert_eq!(view_of(&doc, note_id), Some(7));
        assert_eq!(view_of(&doc, model_id), None);
    }

    #[test]
    fn an_annotation_added_with_no_tagging_is_not_tagged_even_after_another_view_was_drawn_in() {
        let mut doc = Document::default();
        let first = doc.next_object_id();
        let drawn = doc.add_annotation(note());
        doc.tag_annotations_since(first, Some(7));
        let plain = doc.add_annotation(note());
        assert_eq!(view_of(&doc, drawn), Some(7));
        assert_eq!(view_of(&doc, plain), None);
    }

    #[test]
    fn a_later_drawing_does_not_retag_an_earlier_annotation() {
        let mut doc = Document::default();
        let first = doc.next_object_id();
        let early = doc.add_annotation(note());
        doc.tag_annotations_since(first, Some(7));
        let second_first = doc.next_object_id();
        let late = doc.add_annotation(note());
        doc.tag_annotations_since(second_first, Some(9));
        assert_eq!(view_of(&doc, early), Some(7));
        assert_eq!(view_of(&doc, late), Some(9));
    }

    #[test]
    fn an_annotation_drawn_in_a_view_shows_only_in_that_view() {
        let mut doc = Document::default();
        let plain_note = doc.add_annotation(note());
        let first = doc.next_object_id();
        let tagged_note = doc.add_annotation(note());
        doc.tag_annotations_since(first, Some(7));
        let model_id = doc.add_shape(model());
        let get = |doc: &Document, id: u64| {
            doc.state()
                .objects
                .iter()
                .find(|object| object.id == id)
                .unwrap()
                .clone()
        };
        let tagged = get(&doc, tagged_note);
        // (a) Shown in view 7 only: not in another view (8) nor on the plain model (None).
        assert!(doc.shows_in_view(&tagged, Some(7)));
        assert!(!doc.shows_in_view(&tagged, Some(8)));
        assert!(!doc.shows_in_view(&tagged, None));
        // (b) Untagged annotation and model objects are shown in every view and the plain model.
        for object in [get(&doc, plain_note), get(&doc, model_id)] {
            for view in [None, Some(7), Some(8)] {
                assert!(doc.shows_in_view(&object, view));
            }
        }
    }

    #[test]
    fn the_rule_shows_a_tagged_annotation_only_in_its_own_view() {
        // (a) Drawn in view 7: shown in 7 only, never in another view (8) nor on the plain model.
        assert!(annotation_shows_in(Some(7), Some(7)));
        assert!(!annotation_shows_in(Some(7), Some(8)));
        assert!(!annotation_shows_in(Some(7), None));
        // (b) Not drawn in a view: shown everywhere.
        for view in [None, Some(7), Some(8)] {
            assert!(annotation_shows_in(None, view));
        }
    }
}

#[cfg(test)]
mod detail_view_conversion_tests {
    use super::*;
    use crate::layouts::{Detail, DetailLook, paper_size};

    fn same_look(a: Option<DetailLook>, b: Option<DetailLook>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                let close = |p: Point, q: Point| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-9);
                let lens_close = match (a.lens, b.lens) {
                    (None, None) => true,
                    (Some(x), Some(y)) => (x - y).abs() < 1e-9,
                    _ => false,
                };
                close(a.direction, b.direction) && close(a.up, b.up) && lens_close
            }
            _ => false,
        }
    }

    /// A sheet named "Plan" with three details that show no view: a flat Top with the standard
    /// look, a perspective with a lens and hidden layers, and a scaled Front turned a little.
    fn sheet_with_details() -> (Document, u64, Vec<Detail>) {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        let frame = |doc: &mut Document, x: f64| {
            doc.add(
                curva_kernel::Curve::polyline(
                    vec![
                        [x, 10.0, 0.0],
                        [x + 90.0, 10.0, 0.0],
                        [x + 90.0, 80.0, 0.0],
                        [x, 80.0, 0.0],
                    ],
                    true,
                )
                .unwrap(),
            )
        };
        let details = vec![
            Detail {
                frame: frame(&mut doc, 10.0),
                projection: "Top".to_owned(),
                target: [1.0, 2.0, 3.0],
                distance: 100.0,
                scale: Some(0.02),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
                view: None,
            },
            Detail {
                frame: frame(&mut doc, 120.0),
                projection: "Perspective".to_owned(),
                target: [4.0, 5.0, 6.0],
                distance: 40.0,
                scale: None,
                display: "Shaded".to_owned(),
                locked: true,
                hidden_layers: vec![7],
                look: DetailLook::new([-1.0, -0.5, -0.4], [0.0, 0.0, 1.0], Some(35.0)),
                view: None,
            },
            Detail {
                frame: frame(&mut doc, 230.0),
                projection: "Front".to_owned(),
                target: [0.5, 0.0, 2.0],
                distance: 10.0,
                scale: Some(0.05),
                display: "Ghosted".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: DetailLook::new([0.0, 1.0, -0.2], [0.0, 0.0, 1.0], None),
                view: None,
            },
        ];
        for detail in &details {
            doc.add_detail(sheet, detail.clone());
        }
        (doc, sheet, details)
    }

    fn assert_draws_as_before(doc: &Document, sheet: u64, before: &[Detail]) {
        let after = doc.layout(sheet).unwrap().details.clone();
        assert_eq!(after.len(), before.len());
        for (old, new) in before.iter().zip(&after) {
            let view = doc
                .view_by_id(new.view.expect("the detail shows a view"))
                .unwrap();
            assert_eq!(view.folder.as_deref(), Some("Plan"));
            assert_eq!(new.frame, old.frame);
            assert_eq!(new.scale, old.scale);
            assert_eq!(new.target, old.target);
            assert_eq!(new.distance, old.distance);
            let drawn = doc.detail_as_drawn(new);
            assert_eq!(drawn.projection, old.projection);
            assert!(
                same_look(drawn.look, old.look),
                "look {:?} vs {:?}",
                drawn.look,
                old.look
            );
            assert_eq!(drawn.display, old.display);
            assert_eq!(drawn.hidden_layers, old.hidden_layers);
        }
    }

    #[test]
    fn an_old_detail_gets_a_view_of_its_own_camera_and_draws_the_same() {
        let (mut doc, sheet, before) = sheet_with_details();
        doc.give_details_views();
        assert_eq!(doc.views().len(), 3);
        assert_draws_as_before(&doc, sheet, &before);
        // Done again, nothing more is made: each detail already shows a view.
        doc.give_details_views();
        assert_eq!(doc.views().len(), 3);
        assert_draws_as_before(&doc, sheet, &before);
    }

    #[test]
    fn a_file_whose_details_show_no_view_opens_with_a_view_each_and_is_not_rewritten() {
        let folder =
            std::env::temp_dir().join(format!("curva-detail-views-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("old.curva");
        let (mut doc, sheet, before) = sheet_with_details();
        doc.save(&path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        // Opening writes nothing: the file keeps its bytes until the user saves.
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(opened.views().len(), 3);
        assert_draws_as_before(&opened, sheet, &before);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

#[cfg(test)]
mod dependent_view_tests {
    use super::*;

    fn plan(name: &str) -> SavedView {
        SavedView {
            id: 0,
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
            shows_above: false,
            level: None,
            crop: None,
            folder: Some("Plans".to_owned()),
            scale: Some(0.02),
            section_cut: None,
            depends_on: None,
        }
    }

    /// A dependent reads its parent's scale through `effective_view`, follows a change to it, and
    /// the change is one undo step.
    #[test]
    fn a_dependent_view_follows_its_parent_scale_and_undo_restores_it() {
        let mut doc = Document::default();
        doc.save_view(plan("Plan"));
        let parent = doc.saved_view("Plan").unwrap().id;
        let dependent = doc.add_dependent_view(parent, "Crop").unwrap();
        assert!(doc.set_view_scale(parent, Some(0.01)));
        assert_eq!(doc.effective_view(dependent).unwrap().scale, Some(0.01));
        assert_eq!(doc.dependents_of(parent), vec![dependent]);
        assert!(doc.undo());
        assert_eq!(doc.effective_view(dependent).unwrap().scale, Some(0.02));
    }

    /// A scale set on a dependent is the parent's, so the dependent and the parent stay one view.
    #[test]
    fn a_scale_set_on_a_dependent_is_made_on_its_parent() {
        let mut doc = Document::default();
        doc.save_view(plan("Plan"));
        let parent = doc.saved_view("Plan").unwrap().id;
        let dependent = doc.add_dependent_view(parent, "Crop").unwrap();
        assert!(doc.set_view_scale(dependent, Some(0.05)));
        assert_eq!(doc.view_by_id(parent).unwrap().scale, Some(0.05));
        assert_eq!(doc.effective_view(dependent).unwrap().scale, Some(0.05));
    }

    /// Deleting the parent leaves the dependent as it was saved, no longer linked.
    #[test]
    fn deleting_the_parent_leaves_its_dependent_unlinked_with_its_picture() {
        let mut doc = Document::default();
        doc.save_view(plan("Plan"));
        let parent = doc.saved_view("Plan").unwrap().id;
        let dependent = doc.add_dependent_view(parent, "Crop").unwrap();
        assert!(doc.delete_view("Plan"));
        let kept = doc.effective_view(dependent).unwrap();
        assert_eq!(kept.depends_on, None);
        assert_eq!(kept.scale, Some(0.02));
    }

    /// A dependent of a dependent is refused, and a locked parent takes a dependent.
    #[test]
    fn one_level_only_and_a_locked_parent_is_fine() {
        let mut doc = Document::default();
        doc.save_view(plan("Plan"));
        let parent = doc.saved_view("Plan").unwrap().id;
        assert!(doc.set_view_locked("Plan", true));
        let dependent = doc.add_dependent_view(parent, "Crop").unwrap();
        assert!(!doc.view_id_locked(dependent));
        assert_eq!(doc.add_dependent_view(dependent, "Deeper"), None);
    }
}
