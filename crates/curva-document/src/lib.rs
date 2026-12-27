//! The model: objects, selection, undo and redo, and saving.

use curva_kernel::{Body, Curve, Point, Similarity};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The ids given, as a set, so that a long list is matched in one lookup per object (#913).
fn id_set(ids: &[u64]) -> BTreeSet<u64> {
    ids.iter().copied().collect()
}

#[cfg(test)]
mod bulk_tests;

mod edges;
pub mod find_text;
pub use edges::{EdgePick, FacePick};
mod mesh_picks;
pub use mesh_picks::{MeshPart, MeshPick};
mod borrowed;
mod part_moves;
pub use part_moves::CornerPick;
mod drag_steps;
mod extrude;
mod extrude_height;
mod grips;
pub mod history;
mod identity;
mod network;
mod patch_record;
mod record_surfaces;
mod undo_budget;
mod undo_steps;
mod used_by;
pub use drag_steps::DragSteps;
pub use grips::Grip;
pub use undo_budget::UndoLimits;
pub mod blocks;
pub mod object_styles;
pub use blocks::{BlockDefinition, BlockEdit, Instance, PLACED_AS_IS, Placement};
pub use object_styles::{ObjectLayer, ObjectSize, ObjectStyle};
mod disk;
mod layer_states;
mod reading;
pub use disk::DiskState;
mod layers;
mod live;
mod migrate;
mod package;
pub use live::{LiveBoolean, LiveHow};
pub mod annotation;
pub mod clipping;
pub mod cutting;
pub mod drawing;
pub mod fields;
pub mod floor_area;
pub mod follows_walls;
pub mod formats;
pub mod hatch;
pub mod layout_folders;
pub mod layouts;
pub mod levels;
pub mod measure;
mod outline_join;
mod storey_height;
pub use storey_height::{OPENING_SHOWN, keep_storey_height};
pub mod rooms;
pub mod wall_faces;
pub use measure::Measure;
pub mod log_file;
pub mod meshing;
pub mod opo;
pub use opening_flip::OpeningSide;
mod opening_flip;
mod opo_fit;
mod organise;
pub mod plan;
pub mod primitive_sizes;
mod purge;
pub use purge::{PurgeWhat, Purged};
pub mod progress;
pub mod quantities;
mod repairs;
pub mod section;
pub mod section_line;
pub mod shape;
pub mod shape_store;
pub mod sheet;
pub mod style;
pub mod tie;
pub mod units;
pub use shape::Shape;
mod file_error;
mod save_problem;
mod unsaved;
mod views;
pub use views::{SavedCPlane, SavedView, views_for_viewports};

pub use history::{
    ExtrudeOptions, HatchOptions, LoftInput, MeshOptions, MirrorOptions, OffsetOptions, Recipe,
    RevolveOptions, SweepOptions,
};
pub use network::network_families;
pub use patch_record::{PatchMethod, PatchOptions, make_patch, patch_body};

mod copying;
mod document_styles;
mod groups;
mod guarded;
mod linetype;
mod object;
mod opening_transform;
mod snapshot;
mod state;
pub use groups::numbered_group_name;
pub use layer_states::LayerState;
pub use layers::*;
pub use linetype::*;
pub use object::*;
pub use repairs::Repair;
pub use snapshot::Snapshot;
pub use state::*;

/// Marks files of this early format, so a later Curva can recognise and convert them.
const FORMAT: &str = "curva-first-slice";
/// The entry inside a `.curva` package that holds the model.
const MODEL_ENTRY: &str = "model.json";

#[derive(Serialize, Deserialize)]
struct FileContents {
    format: String,
    /// The version of the format, which `migrate` brings older files up to.
    version: u64,
    state: State,
    views: Vec<SavedView>,
    cplanes: Vec<SavedCPlane>,
    /// The model's own styles, each as its `.curvastyle` text; none in files saved before
    /// styles were kept.
    #[serde(default, with = "style::kept::as_text")]
    styles: Vec<style::ViewStyle>,
}

pub use file_error::FileError;
use save_problem::save_failure;
pub use save_problem::{
    SAVE_DISK_FULL, SAVE_IN_USE, SAVE_NETWORK_LOST, SAVE_READ_ONLY, save_problem_key,
};

/// How many of the latest undo steps the undo list shows.
const UNDO_LIST: usize = 20;

/// One undo or redo step: the state to go back to, the styles and the selection with it, and about
/// how many bytes it holds that the state next to it does not share.
#[derive(Debug)]
struct Step {
    state: State,
    styles: Vec<style::ViewStyle>,
    selection: BTreeSet<u64>,
    bytes: usize,
    /// The command that made the change, for the menu ("Undo Move"); empty when none.
    name: String,
}

/// An open model.
#[derive(Debug, Default)]
pub struct Document {
    /// How many objects the change path left alone, because they are hidden or locked, since the
    /// command began. The command runner reads and clears it.
    left_out: usize,
    /// The objects that could not be read when the file was opened, each named (kind, layer,
    /// id, and the reason). The first save asks before writing the model again.
    skipped_on_open: Vec<String>,
    /// The fields the file has that this Curva does not know, by their path. Kept aside, and
    /// dropped by the first save unless the user says otherwise.
    unknown_on_open: Vec<String>,
    state: State,
    selection: BTreeSet<u64>,
    /// Earlier states, each with the selection that came with it, newest last.
    undo: Vec<Step>,
    /// Undone states, each with its selection, newest last.
    redo: Vec<Step>,
    /// How many of the oldest undo steps were dropped to keep within `undo_limits`, so that
    /// marks from [`Self::undo_mark`] stay valid.
    undo_dropped: usize,
    /// What was last saved or opened, for [`Self::unsaved_changes`] (#996). Not saved.
    saved: Option<Box<unsaved::Saved>>,
    /// How much undo may keep. Not saved: the app sets it from the user's settings.
    undo_limits: UndoLimits,
    path: Option<PathBuf>,
    /// Tells this model from every other made in the run: a new or opened file gets a new one. Not saved.
    identity: identity::Identity,
    /// The file as Curva last read or wrote it, to notice a change made elsewhere. Not saved.
    disk: Option<disk::Stamp>,
    /// The X and Y directions of the plane being drawn on. Not saved, and not part of undo.
    work_plane: Option<[Point; 2]>,
    /// The origin of that plane. Not saved, and not part of undo.
    work_origin: Point,
    /// The view being drawn in, which a new clipping plane cuts (#813). Not saved.
    drawing_in: Option<clipping::ClipView>,
    /// Whether new results remember how they were made. Not saved, and not part of undo.
    recording_history: bool,
    /// For each object made with History: its inputs as they were and the object it made, so a
    /// refresh remakes only what changed since (#912). Not saved, and not part of undo.
    history_made: std::collections::BTreeMap<u64, history::Made>,
    /// Live results whose remake failed since the app last asked, so it can say so. Not saved.
    remake_failed: Vec<u64>,
    /// Live remakes running in the background, applied when they finish. Not saved.
    pending_remakes: Vec<live::PendingRemake>,
    /// How long a remake may take on the spot; `None` for [`live::REMAKE_WAIT`]. Not saved.
    remake_wait: Option<std::time::Duration>,
    /// Values commands keep between runs, such as the last offset distance. Not saved.
    remembered: std::collections::BTreeMap<String, f64>,
    /// Names commands keep for their next runs, like `remembered`.
    remembered_text: std::collections::BTreeMap<String, String>,
    /// The objects the last recorded change made or altered, for `SelLast`. Not saved.
    last_changed: Vec<u64>,
    /// The openings the last transform left where they were, as their new place is not along their
    /// wall (see `opening_transform`).
    openings_stayed: usize,
    /// The selection before it was last replaced, for `SelPrev`. Not saved.
    previous_selection: Vec<u64>,
    /// Views saved under a name. Saved in the file, but not part of undo.
    views: Vec<SavedView>,
    /// Construction planes saved under a name. Saved in the file, but not part of undo.
    cplanes: Vec<SavedCPlane>,
    /// The model's own styles (`style::kept`). Saved in the file, but not part of undo.
    styles: Vec<style::ViewStyle>,
    /// Objects showing their control points. Not saved, and not part of undo.
    showing_points: BTreeSet<u64>,
    /// The picked control points. Not saved, and not part of undo.
    grip_selection: BTreeSet<Grip>,
    /// Edges of bodies picked for a command. Not saved, and not part of undo.
    edge_selection: Vec<EdgePick>,
    /// Faces of bodies picked for a command. Not saved, and not part of undo.
    face_selection: Vec<FacePick>,
    /// Parts of meshes and SubDs picked for a command (#333). Not saved, and not part of undo.
    mesh_part_selection: Vec<MeshPick>,
    /// Corners of bodies picked with Ctrl+Shift. Not saved, and not part of undo.
    corner_selection: Vec<CornerPick>,
    /// Curves lent to the running command for picked edges (`borrowed`). Not saved, and not part
    /// of undo.
    lent: Vec<u64>,
    /// The tie that came with the point being clicked, for a command to keep. Not saved, and not
    /// part of undo.
    pick_tie: Option<tie::Tie>,
    /// The layout being worked on, or `None` for the model. Not saved, and not part of undo.
    space: Option<u64>,
    /// Where the last-used viewport looks from, for Make2D. Not saved, and not part of undo.
    view: Option<curva_kernel::hidden::View>,
    /// The file formats the file commands offer (spec `file-formats.md`). Not saved, and not part
    /// of undo; a model that replaces this one keeps them.
    formats: std::sync::Arc<formats::Formats>,
    /// Solids read quickly, waiting to be healed (#476). Not saved, and not part of undo.
    repairs: repairs::Repairs,
    /// Whether this model has just replaced another, as Open does, and the views have not yet been
    /// fitted to it (#479). Not saved, and not part of undo.
    just_opened: bool,
    /// How many times this model was replaced by another, counting on from the one before it.
    arrivals: u64,
    /// The views a file just opened was saved with, for the viewports to take up (#479). Not
    /// saved, and not part of undo.
    opened_views: Vec<views::SavedView>,
    /// Builds this document's OPO objects in place of the builder `opo::set_builder` set, as
    /// tests do. Not saved, and not part of undo.
    opo_builder: Option<opo::Builder>,
}

impl Document {
    /// The X and Y directions of the plane new flat objects go on, the ground unless set.
    #[must_use]
    pub fn work_plane(&self) -> [Point; 2] {
        self.work_plane
            .unwrap_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])
    }

    /// A value a command kept from an earlier run.
    #[must_use]
    pub fn remembered(&self, key: &str) -> Option<f64> {
        self.remembered.get(key).copied()
    }

    /// Keeps a value for later runs of a command.
    pub fn remember(&mut self, key: &str, value: f64) {
        self.remembered.insert(key.to_owned(), value);
    }

    /// A name kept for later runs of a command, such as a chosen hatch pattern.
    #[must_use]
    pub fn remembered_text(&self, key: &str) -> Option<&str> {
        self.remembered_text.get(key).map(String::as_str)
    }

    /// Keeps a name for later runs of a command.
    pub fn remember_text(&mut self, key: &str, value: &str) {
        self.remembered_text
            .insert(key.to_owned(), value.to_owned());
    }

    /// The origin and the X and Y directions that typed coordinates are measured on.
    #[must_use]
    pub fn work_frame(&self) -> (Point, [Point; 2]) {
        (self.work_origin, self.work_plane())
    }

    /// Sets the origin typed coordinates are measured from.
    pub fn set_work_origin(&mut self, origin: Point) {
        self.work_origin = origin;
    }

    /// Sets the plane new flat objects go on.
    pub fn set_work_plane(&mut self, axes: [Point; 2]) {
        self.work_plane = Some(axes);
    }

    /// Where the last-used viewport looks from; `None` until the interface says.
    #[must_use]
    pub fn view(&self) -> Option<curva_kernel::hidden::View> {
        self.view
    }

    /// Records where the last-used viewport looks from.
    pub fn set_view(&mut self, view: curva_kernel::hidden::View) {
        self.view = Some(view);
    }

    /// The objects and counters, for reading.
    #[must_use]
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Where the document was last saved or opened from.
    #[must_use]
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Adds a curve and returns its id.
    pub fn add(&mut self, curve: Curve) -> u64 {
        self.add_shape(Shape::Curve(curve))
    }

    /// Adds a surface or solid and returns its id.
    pub fn add_body(&mut self, body: Body) -> u64 {
        self.add_shape(Shape::Body(body))
    }

    /// Adds an object on the current layer and returns its id.
    pub fn add_shape(&mut self, shape: Shape) -> u64 {
        let id = self.state.next_id;
        self.state.next_id += 1;
        self.state.objects.push(std::sync::Arc::new(Object {
            id,
            shape,
            layer: self.state.current_layer,
            hidden: false,
            name: String::new(),
            recipe: None,
            print_width: PrintWidth::ByLayer,
            locked: false,
            group: None,
            live: None,
            input_of: None,
            colour: None,
            linetype: Linetype::ByLayer,
            user_text: std::collections::BTreeMap::new(),
            space: self.space,
            section: None,
            ties: Vec::new(),
        }));
        id
    }

    /// Adds a curve on a given layer, or the current one if `None`, and returns its id.
    pub fn add_on(&mut self, curve: Curve, layer: Option<u64>) -> u64 {
        self.add_shape_on(Shape::Curve(curve), layer)
    }

    /// Adds an object on a given layer, or the current one if `None`, and returns its id.
    pub fn add_shape_on(&mut self, shape: Shape, layer: Option<u64>) -> u64 {
        let id = self.add_shape(shape);
        if let (Some(layer), Some(object)) = (layer, self.state.objects.last_mut()) {
            std::sync::Arc::make_mut(object).layer = layer;
        }
        id
    }

    /// Replaces an object's curve, keeping its id and layer.
    pub fn replace(&mut self, id: u64, curve: Curve) {
        if self.count_left(&[id]).is_empty() {
            return;
        }
        if let Some(object) = self.state.object_mut(id) {
            let object = std::sync::Arc::make_mut(object);
            object.shape = Shape::Curve(curve);
            object.recipe = None;
        }
    }

    /// The objects that can be selected: not hidden, and not on a hidden or locked layer.
    #[must_use]
    pub fn selectable(&self) -> Vec<u64> {
        // Through the layer's parents (spec `sublayers.md` §1).
        let open = |layer: u64| self.state.layer_shown(layer) && !self.state.layer_locked(layer);
        self.state
            .objects
            .iter()
            .filter(|object| {
                !object.hidden && !object.locked && object.space == self.space && open(object.layer)
            })
            .map(|object| object.id)
            .collect()
    }

    /// Takes objects out of sight and out of the selection.
    pub fn hide(&mut self, ids: &[u64]) {
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                std::sync::Arc::make_mut(object).hidden = true;
            }
        }
        self.selection.retain(|id| !ids.contains(id));
    }

    /// Whether `object` is hidden and can be shown, as Rhino's ShowSelected offers: in this
    /// space, not on a layer that is off or locked, and not kept hidden by a live boolean.
    #[must_use]
    pub fn can_show(&self, object: &Object) -> bool {
        object.hidden
            && object.input_of.is_none()
            && object.space == self.space
            && self.state.layer_shown(object.layer)
            && !self.state.layer_locked(object.layer)
    }

    /// Shows those of these objects that [`Self::can_show`], leaving them unselected, and returns
    /// how many there were.
    pub fn show(&mut self, ids: &[u64]) -> usize {
        let showing: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id) && self.can_show(object))
            .map(|object| object.id)
            .collect();
        for object in &mut self.state.objects {
            if showing.contains(&object.id) {
                std::sync::Arc::make_mut(object).hidden = false;
            }
        }
        self.selection.retain(|id| !showing.contains(id));
        showing.len()
    }

    /// Brings back every hidden object and returns how many there were.
    pub fn show_all(&mut self) -> usize {
        let mut shown = 0;
        for object in &mut self.state.objects {
            if object.hidden && object.input_of.is_none() {
                std::sync::Arc::make_mut(object).hidden = false;
                shown += 1;
            }
        }
        shown
    }

    /// The live results whose remake failed since this was last asked. Each is reported once.
    pub fn take_remake_failures(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.remake_failed)
    }

    /// Whether there is a change to undo.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Where the undo history stands, for [`Self::squash_undo`].
    #[must_use]
    pub fn undo_mark(&self) -> usize {
        self.undo_dropped + self.undo.len()
    }

    /// How much undo may keep.
    #[must_use]
    pub fn undo_limits(&self) -> UndoLimits {
        self.undo_limits
    }

    /// Sets how much undo may keep, dropping the oldest steps if it now holds too much.
    pub fn set_undo_limits(&mut self, limits: UndoLimits) {
        self.undo_limits = limits;
        self.trim_undo();
    }

    /// How many steps undo holds, and about how many bytes they hold together.
    #[must_use]
    pub fn undo_held(&self) -> (usize, usize) {
        (self.undo.len(), self.undo.iter().map(|s| s.bytes).sum())
    }

    /// Drops the oldest undo steps while there are more than the least kept and they hold more
    /// than allowed.
    fn trim_undo(&mut self) {
        let mut held: usize = self.undo.iter().map(|s| s.bytes).sum();
        let mut drop = 0;
        while self.undo.len() - drop > self.undo_limits.min_steps
            && held > self.undo_limits.max_bytes
        {
            held -= self.undo[drop].bytes;
            drop += 1;
        }
        self.undo.drain(..drop);
        self.undo_dropped += drop;
    }

    /// Makes everything undoable since `mark` a single undo step back to `before`, so that a
    /// group of commands can be undone as one. Does nothing if the model did not change.
    pub fn squash_undo(&mut self, mark: usize, before: State) {
        let mark = mark.saturating_sub(self.undo_dropped);
        let (styles, selection, name) = match self.undo.get(mark) {
            Some(step) => (
                step.styles.clone(),
                step.selection.clone(),
                step.name.clone(),
            ),
            None => (self.styles.clone(), self.selection.clone(), String::new()),
        };
        if self.state == before && self.styles == styles {
            self.undo.truncate(mark);
            return;
        }
        self.undo.truncate(mark);
        let mut step = self.step(before, styles, selection);
        step.name = name;
        self.undo.push(step);
        self.trim_undo();
    }

    /// Sets how feet and inches are shown.
    pub fn set_length_display(&mut self, display: units::LengthDisplay) {
        self.state.length_display = display;
    }

    /// A length in the model's unit, as the model shows it.
    #[must_use]
    pub fn length_text(&self, value: f64) -> String {
        units::format_length(value, self.state.unit, self.state.length_display)
    }

    /// Names objects.
    pub fn rename(&mut self, ids: &[u64], name: &str) {
        for object in &mut self.state.objects {
            if ids.contains(&object.id) {
                name.clone_into(&mut std::sync::Arc::make_mut(object).name);
            }
        }
    }

    /// Replaces the selection, ignoring ids that do not exist.
    pub fn select(&mut self, ids: &[u64]) {
        let old = std::mem::take(&mut self.selection);
        let existing: BTreeSet<u64> = self.state.objects.iter().map(|object| object.id).collect();
        self.selection = ids
            .iter()
            .copied()
            .filter(|id| existing.contains(id))
            .collect();
        if !old.is_empty() && old != self.selection {
            self.previous_selection = old.into_iter().collect();
        }
    }

    /// How many doors and windows the last transform left where they were.
    #[must_use]
    pub fn openings_stayed(&self) -> usize {
        self.openings_stayed
    }

    /// How many doors and windows the last transform left where they were, and forgets it, so
    /// that a later command does not repeat the count.
    pub fn take_openings_stayed(&mut self) -> usize {
        std::mem::take(&mut self.openings_stayed)
    }

    /// The objects the last recorded change made or altered that still exist.
    #[must_use]
    pub fn last_changed(&self) -> Vec<u64> {
        self.existing(&self.last_changed)
    }

    /// The selection before it was last replaced, leaving out objects that are gone.
    #[must_use]
    pub fn previous_selection(&self) -> Vec<u64> {
        self.existing(&self.previous_selection)
    }

    fn existing(&self, ids: &[u64]) -> Vec<u64> {
        ids.iter()
            .copied()
            .filter(|id| self.state.objects.iter().any(|object| object.id == *id))
            .collect()
    }

    /// As [`Self::record_change`], with the selection there was before the change, which an undo
    /// brings back with the model.
    pub fn record_change_with(&mut self, before: State, selection: &[u64]) {
        self.record_change(before);
        if let Some(step) = self.undo.last_mut() {
            step.selection = selection.iter().copied().collect();
        }
    }

    /// Records `before` as one undo step, and clears anything that could be redone.
    pub fn record_change(&mut self, before: State) {
        let styles = self.styles.clone();
        self.record_before(before, styles);
    }

    /// Puts the state back to `state` without touching undo, as when a command is cancelled.
    pub fn restore(&mut self, state: State) {
        self.state = state;
        self.drop_missing_selection();
    }

    fn drop_missing_selection(&mut self) {
        let existing: BTreeSet<u64> = self.state.objects.iter().map(|o| o.id).collect();
        self.selection.retain(|id| existing.contains(id));
    }

    /// Steps back one change. Returns false when there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let Some(Step {
            state,
            styles,
            selection,
            name,
            ..
        }) = self.undo.pop()
        else {
            return false;
        };
        let now = std::mem::replace(&mut self.state, state);
        let now_styles = std::mem::replace(&mut self.styles, styles);
        let selection = std::mem::replace(&mut self.selection, selection);
        let mut step = self.step(now, now_styles, selection);
        step.name = name;
        self.redo.push(step);
        self.drop_missing_selection();
        true
    }

    /// Repeats one undone change. Returns false when there is nothing to redo.
    pub fn redo(&mut self) -> bool {
        let Some(Step {
            state,
            styles,
            selection,
            name,
            ..
        }) = self.redo.pop()
        else {
            return false;
        };
        let now = std::mem::replace(&mut self.state, state);
        let now_styles = std::mem::replace(&mut self.styles, styles);
        let selection = std::mem::replace(&mut self.selection, selection);
        let mut step = self.step(now, now_styles, selection);
        step.name = name;
        self.undo.push(step);
        self.trim_undo();
        self.drop_missing_selection();
        true
    }

    /// Writes the document to a file and remembers the location.
    pub fn save(&mut self, path: &Path) -> Result<(), FileError> {
        // A live remake still running gets a moment to finish; otherwise its last good shape is saved.
        self.finish_remakes_for_save();
        self.write_copy(path)?;
        self.path = Some(path.to_owned());
        self.disk = disk::Stamp::of_file(path);
        self.skipped_on_open.clear();
        self.unknown_on_open.clear();
        self.mark_saved();
        Ok(())
    }

    /// Writes the document to a file without making it the document's location, as autosave
    /// does. A half-written file never replaces a whole one: it is written beside and renamed.
    pub fn write_copy(&self, path: &Path) -> Result<(), FileError> {
        let contents = FileContents {
            format: FORMAT.to_owned(),
            version: crate::migrate::CURRENT,
            state: self.state.clone(),
            views: self.views.clone(),
            cplanes: self.cplanes.clone(),
            styles: self.styles.clone(),
        };
        let failed = |e: &dyn std::fmt::Display| FileError(e.to_string());
        let json = serde_json::to_vec(&contents).map_err(|e| failed(&e))?;
        let mut partial = path.as_os_str().to_owned();
        partial.push(".partial");
        let partial = std::path::PathBuf::from(partial);
        // A zip package holding the model as JSON (decision 0015). Fast compression: the file is
        // about 13 times smaller than the JSON, and saving stays as quick.
        // Any failure leaves the user's file as it was and removes the half-written copy, so a
        // full disk or a read-only folder never leaves junk beside the model.
        let result = package::write(&partial, &json)
            .map_err(|e| save_failure(&e))
            .and_then(|()| {
                std::fs::rename(&partial, path).map_err(|e| {
                    // Windows refuses to replace a file another program has open.
                    if e.kind() == std::io::ErrorKind::PermissionDenied && path.exists() {
                        FileError(SAVE_IN_USE.to_owned())
                    } else {
                        save_failure(&e)
                    }
                })
            });
        if result.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        result
    }

    /// The objects that were left out when this model was opened, each named by its kind, layer,
    /// id and the reason. Empty for a model read whole, and once it has been saved.
    #[must_use]
    pub fn skipped_on_open(&self) -> &[String] {
        &self.skipped_on_open
    }

    /// The fields in the file that this Curva does not know, by their path, as read on opening.
    #[must_use]
    pub fn unknown_on_open(&self) -> &[String] {
        &self.unknown_on_open
    }

    /// Whether a save would drop something the file had: an object left out, or a field this
    /// Curva does not know.
    #[must_use]
    pub fn left_out_on_open(&self) -> bool {
        !self.skipped_on_open.is_empty() || !self.unknown_on_open.is_empty()
    }

    /// Reads a document from a file. The undo history starts empty.
    pub fn open(path: &Path) -> Result<Self, FileError> {
        let failed = |e: &dyn std::fmt::Display| FileError(e.to_string());
        let bytes = std::fs::read(path).map_err(|e| failed(&e))?;
        // A zip package since decision 0015; before that, the JSON text on its own.
        let json = if bytes.starts_with(b"PK\x03\x04") {
            let mut package =
                zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| failed(&e))?;
            let mut entry = package.by_name(MODEL_ENTRY).map_err(|e| failed(&e))?;
            let mut json = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut json).map_err(|e| failed(&e))?;
            json
        } else {
            bytes
        };
        let mut file: serde_json::Value = serde_json::from_slice(&json).map_err(|e| failed(&e))?;
        let format = file.get("format").and_then(serde_json::Value::as_str);
        if format != Some(FORMAT) {
            return Err(FileError(format!(
                "unknown format {}",
                format.unwrap_or("(none)")
            )));
        }
        crate::migrate::upgrade(&mut file).map_err(FileError)?;
        let (contents, skipped_on_open, unknown_on_open) = reading::read_contents(&mut file)?;
        let mut doc = Self {
            skipped_on_open,
            unknown_on_open,
            state: contents.state,
            views: contents.views,
            cplanes: contents.cplanes,
            styles: contents.styles,
            path: Some(path.to_owned()),
            disk: disk::Stamp::of_file(path),
            ..Self::default()
        };
        // Built copies a file from before them lack (plan data, #987) are brought up to date now,
        // as an edit would bring them: no undo step is recorded and the file is not marked changed.
        doc.refresh_opo();
        // A result whose inputs changed after its last remake (or was saved out of date) is remade here.
        doc.refresh_live();
        Ok(doc)
    }
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
