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
pub use blocks::{BlockDefinition, BlockEdit, Instance, PLACED_AS_IS, Placement};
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
mod detail_move;
pub mod drawing;
pub mod fields;
pub mod floor_area;
pub mod follows_walls;
pub mod formats;
pub mod hatch;
pub mod layout_folders;
pub mod layout_margins;
pub mod layouts;
pub mod levels;
pub mod measure;
mod outline_join;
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
pub mod section_view;
pub mod shape;
pub mod shape_store;
pub mod sheet;
pub mod style;
pub mod tie;
pub mod units;
pub use shape::Shape;
pub mod clone_sheets;
pub mod print_fingerprint;
mod file_error;
mod save_problem;
mod sheet_stamp;
mod unsaved;
pub use clone_sheets::{CloneSheetError, CloneSheetFolder, ClonedSheet};
mod view_folders;
pub use view_folders::{DEFAULT_VIEW_FOLDERS, default_view_folder};
mod views;
pub use views::{SavedCPlane, SavedView, ViewCrop, views_for_viewports};

pub use history::{
    ExtrudeOptions, HatchOptions, LoftInput, MeshOptions, MirrorOptions, OffsetOptions, Recipe,
    RevolveOptions, SweepOptions,
};
pub use network::network_families;
pub use patch_record::{PatchMethod, PatchOptions, make_patch, patch_body};

mod copying;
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

/// One undo or redo step: the state to go back to, the styles and the views with it, the selection
/// with it, and about how many bytes it holds that the state next to it does not share. The styles
/// and the views are kept only when the step changed them; `None` leaves them as they are.
#[derive(Debug)]
struct Step {
    state: State,
    styles: Option<Vec<style::ViewStyle>>,
    views: Option<Vec<SavedView>>,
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
    /// Set by the command processor while a command that records undo runs. Then the document's own
    /// edits record nothing, and the processor records the whole run as one step. Not saved.
    command_running: bool,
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
    /// Each sheet's stamp at its last print, by sheet id. Not saved, and not part of undo.
    print_marks: std::collections::BTreeMap<u64, u64>,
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
    /// The last view id given out this session, so a new view never takes one already used. Not
    /// saved, and not part of undo.
    next_view_id: u64,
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
        // A step keeps the styles and views its change replaced, when it replaced any: walking back
        // from now through the group finds what they were at its start.
        let (styles, views, selection, name) = match self.undo.get(mark) {
            Some(first) => {
                let group = &self.undo[mark..];
                let styles = group.iter().rev().fold(self.styles.clone(), |now, step| {
                    step.styles.clone().unwrap_or(now)
                });
                let views = group.iter().rev().fold(self.views.clone(), |now, step| {
                    step.views.clone().unwrap_or(now)
                });
                (styles, views, first.selection.clone(), first.name.clone())
            }
            None => (
                self.styles.clone(),
                self.views.clone(),
                self.selection.clone(),
                String::new(),
            ),
        };
        if self.state == before && self.styles == styles && self.views == views {
            self.undo.truncate(mark);
            return;
        }
        self.undo.truncate(mark);
        let styles = self.kept_styles(styles);
        let views = self.kept_views(views);
        let mut step = self.step(before, styles, views, selection);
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
        if self.command_running {
            return;
        }
        self.record_change(before);
        if let Some(step) = self.undo.last_mut() {
            step.selection = selection.iter().copied().collect();
        }
    }

    /// The view styles, as a command's undo keeps them.
    #[must_use]
    pub fn view_styles(&self) -> &[style::ViewStyle] {
        &self.styles
    }

    /// Whether the state, the view styles or the saved views differ from those kept at a command's start.
    #[must_use]
    pub fn changed_since(
        &self,
        state: &State,
        styles: &[style::ViewStyle],
        views: &[SavedView],
    ) -> bool {
        self.state() != state || self.styles != styles || self.views != views
    }

    /// Records `before`, with the view styles and saved views kept at its start, as one undo step, and
    /// gives it `selection`. A command whose changes went beyond the objects undoes them all.
    pub fn record_change_with_views(
        &mut self,
        before: State,
        styles: Vec<style::ViewStyle>,
        views: Vec<SavedView>,
        selection: &[u64],
    ) {
        let styles = self.kept_styles(styles);
        let views = self.kept_views(views);
        self.record_before(before, styles, views);
        if let Some(step) = self.undo.last_mut() {
            step.selection = selection.iter().copied().collect();
        }
    }

    /// Sets whether a command that records undo is running, and returns the value before, which the
    /// processor puts back when the command's code is done. While it is set, the document's own
    /// edits record nothing: the processor records the whole run as one step.
    pub fn set_command_running(&mut self, running: bool) -> bool {
        std::mem::replace(&mut self.command_running, running)
    }

    /// Puts the state, the view styles and the saved views back as they were at a command's start,
    /// without touching undo.
    pub fn restore_with_views(
        &mut self,
        state: State,
        styles: Vec<style::ViewStyle>,
        views: Vec<SavedView>,
    ) {
        self.styles = styles;
        self.views = views;
        self.restore(state);
    }

    /// Records `before` as one undo step, and clears anything that could be redone. Nothing is
    /// recorded while a command runs: the processor records its whole run.
    pub fn record_change(&mut self, before: State) {
        if self.command_running {
            return;
        }
        // An object change leaves the view styles and the views as they are, so neither is kept.
        self.record_before(before, None, None);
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
            views,
            selection,
            name,
            ..
        }) = self.undo.pop()
        else {
            return false;
        };
        let now = std::mem::replace(&mut self.state, state);
        let (now_styles, now_views) = self.swap_view_kept(styles, views);
        let selection = std::mem::replace(&mut self.selection, selection);
        let mut step = self.step(now, now_styles, now_views, selection);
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
            views,
            selection,
            name,
            ..
        }) = self.redo.pop()
        else {
            return false;
        };
        let now = std::mem::replace(&mut self.state, state);
        let (now_styles, now_views) = self.swap_view_kept(styles, views);
        let selection = std::mem::replace(&mut self.selection, selection);
        let mut step = self.step(now, now_styles, now_views, selection);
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
        // Views saved before ids were kept are given theirs, so details and references find them.
        doc.give_missing_view_ids();
        // Built copies a file from before them lack (plan data, #987) are brought up to date now,
        // as an edit would bring them: no undo step is recorded and the file is not marked changed.
        doc.refresh_opo();
        // A result whose inputs changed after its last remake (or was saved out of date) is remade here.
        doc.refresh_live();
        Ok(doc)
    }
}

/// Set once the model has been drawn for the first time (#1190): background repairs then use the
/// cores the opening does not need.
pub static OPENING_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A wall that reaches the storey above keeps its height, which its storeys give: a change moves
/// its path only. Any other shape is as `mapped` left it.
pub fn keep_storey_height(before: &Shape, mapped: Shape) -> Shape {
    match (before, mapped) {
        (Shape::Opo(old), Shape::Opo(mut new))
            if old.level.is_some_and(|level| level.reaches_above) =>
        {
            if let Some(height) = old.values.get("unconnected_height") {
                new.values
                    .insert("unconnected_height".to_owned(), height.clone());
            }
            Shape::Opo(new)
        }
        (_, mapped) => mapped,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(x: f64) -> Curve {
        Curve::line([0.0; 3], [x, 0.0, 0.0]).unwrap()
    }

    /// Undo brings back a locked and a hidden object exactly as they were, after a user's edit
    /// that left them alone.
    #[test]
    fn undo_restores_hidden_and_locked_objects_as_they_were() {
        let mut doc = Document::default();
        let hidden = doc.add(line(1.0));
        std::sync::Arc::make_mut(doc.state.object_mut(hidden).unwrap()).hidden = true;
        let before = doc.state().clone();
        doc.translate(&[hidden], [0.0, 5.0, 0.0]);
        doc.record_change(before.clone());
        assert!(doc.undo());
        assert_eq!(doc.state(), &before);
    }

    /// A unit change that resizes the model resizes a hidden and a locked object too: it is the
    /// document's own change, not an edit.
    #[test]
    fn a_unit_change_resizes_hidden_and_locked_objects() {
        let mut doc = Document::default();
        let hidden = doc.add(line(1.0));
        std::sync::Arc::make_mut(doc.state.object_mut(hidden).unwrap()).hidden = true;
        let layer = doc.add_layer("Locked".to_owned());
        let locked = doc.add(line(2.0));
        std::sync::Arc::make_mut(doc.state.object_mut(locked).unwrap()).layer = layer;
        doc.set_layer_locked(layer, true);
        doc.set_unit(Unit::Metres, true);
        for id in [hidden, locked] {
            let end = doc
                .state()
                .objects
                .iter()
                .find(|object| object.id == id)
                .unwrap()
                .curve()
                .unwrap()
                .sample()
                .unwrap()[1];
            assert!(end[0] != 1.0 && end[0] != 2.0, "{end:?}");
        }
    }

    /// A hidden and a locked object: a user's move leaves both where they are, while a change the
    /// document makes itself (a level moving, a unit change) reaches both.
    #[test]
    fn locked_and_hidden_objects_stay_for_an_edit_but_not_for_the_document() {
        let mut doc = Document::default();
        let hidden = doc.add(line(1.0));
        let locked = doc.add(line(2.0));
        let shown = doc.add(line(3.0));
        std::sync::Arc::make_mut(doc.state.object_mut(hidden).unwrap()).hidden = true;
        let layer = doc.add_layer("Locked".to_owned());
        std::sync::Arc::make_mut(doc.state.object_mut(locked).unwrap()).layer = layer;
        doc.set_layer_locked(layer, true);
        let ids = [hidden, locked, shown];
        doc.translate(&ids, [0.0, 5.0, 0.0]);
        assert_eq!(doc.movable_of(&ids), vec![shown]);
        doc.translate_all(&ids, [0.0, 5.0, 0.0]);
        let moved = doc
            .state()
            .objects
            .iter()
            .find(|object| object.id == hidden)
            .unwrap()
            .curve()
            .unwrap()
            .sample()
            .unwrap();
        assert!((moved[0][1] - 5.0).abs() < 1e-9, "{moved:?}");
    }

    #[test]
    fn a_failed_save_leaves_no_partial_copy_behind() {
        let folder = std::env::temp_dir().join(format!("curva-save-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        // A folder where the file should go makes the final rename fail, as a full or locked
        // disk would make the write fail.
        let target = folder.join("model.curva");
        std::fs::create_dir_all(&target).unwrap();
        let doc = Document::default();
        assert!(doc.write_copy(&target).is_err());
        let mut partial = target.as_os_str().to_owned();
        partial.push(".partial");
        assert!(!std::path::Path::new(&partial).exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Adds an object as one undoable change, the way the command layer does.
    fn add_undoably(doc: &mut Document, curve: Curve) -> u64 {
        let before = doc.state().clone();
        let id = doc.add(curve);
        doc.record_change(before);
        id
    }

    #[test]
    fn undo_restores_exactly_and_redo_repeats() {
        let mut doc = Document::default();
        add_undoably(&mut doc, line(1.0));
        let one = doc.state().clone();
        add_undoably(&mut doc, line(2.0));
        let two = doc.state().clone();
        assert!(doc.undo());
        assert_eq!(doc.state(), &one);
        assert!(doc.redo());
        assert_eq!(doc.state(), &two);
    }

    #[test]
    fn nothing_to_undo_or_redo_says_so() {
        let mut doc = Document::default();
        assert!(!doc.undo());
        assert!(!doc.redo());
    }

    #[test]
    fn a_new_change_clears_redo() {
        let mut doc = Document::default();
        add_undoably(&mut doc, line(1.0));
        doc.undo();
        add_undoably(&mut doc, line(2.0));
        assert!(!doc.redo());
    }

    #[test]
    fn an_undo_step_shares_the_objects_a_change_left_alone() {
        let mut doc = Document::default();
        let kept = doc.add(line(1.0));
        let moved = doc.add(line(2.0));
        let before = doc.state().clone();
        doc.translate(&[moved], [0.0, 1.0, 0.0]);
        doc.record_change(before);
        doc.undo();
        doc.redo();
        let now = &doc.state().objects;
        let earlier = &doc.undo.last().unwrap().state.objects;
        let find = |list: &[std::sync::Arc<Object>], id: u64| {
            std::sync::Arc::clone(list.iter().find(|o| o.id == id).unwrap())
        };
        assert!(std::sync::Arc::ptr_eq(
            &find(now, kept),
            &find(earlier, kept)
        ));
        assert!(!std::sync::Arc::ptr_eq(
            &find(now, moved),
            &find(earlier, moved)
        ));
    }

    #[test]
    fn undo_drops_the_oldest_steps_beyond_its_budget_but_keeps_the_least() {
        let mut doc = Document::default();
        doc.set_undo_limits(UndoLimits {
            min_steps: 3,
            max_bytes: 0,
        });
        for x in 1..=8 {
            add_undoably(&mut doc, line(f64::from(x)));
        }
        assert_eq!(doc.undo_held().0, 3);
        assert_eq!(doc.undo_mark(), 8);
        assert!(doc.undo() && doc.undo() && doc.undo());
        assert!(!doc.undo());
        assert_eq!(doc.state().objects.len(), 5);
    }

    #[test]
    fn a_roomy_budget_keeps_every_step() {
        let mut doc = Document::default();
        for x in 1..=30 {
            add_undoably(&mut doc, line(f64::from(x)));
        }
        let (steps, bytes) = doc.undo_held();
        assert_eq!(steps, 30);
        assert!(bytes > 0 && bytes < UndoLimits::default().max_bytes);
    }

    #[test]
    fn grouped_changes_still_undo_as_one_after_old_steps_are_dropped() {
        let mut doc = Document::default();
        doc.set_undo_limits(UndoLimits {
            min_steps: 2,
            max_bytes: 0,
        });
        add_undoably(&mut doc, line(1.0));
        add_undoably(&mut doc, line(2.0));
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        for x in 3..=6 {
            add_undoably(&mut doc, line(f64::from(x)));
        }
        doc.squash_undo(mark, before);
        assert_eq!(doc.state().objects.len(), 6);
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn ids_are_not_reused_after_a_removal() {
        let mut doc = Document::default();
        let first = doc.add(line(1.0));
        doc.remove(&[first]);
        assert_ne!(doc.add(line(2.0)), first);
    }

    #[test]
    fn selection_loses_objects_that_undo_removes() {
        let mut doc = Document::default();
        let id = add_undoably(&mut doc, line(1.0));
        doc.select(&[id]);
        doc.undo();
        assert!(doc.selection().is_empty());
    }

    #[test]
    fn print_widths_follow_the_layer_unless_set_and_are_saved() {
        let mut doc = Document::default();
        let a = doc.add(line(1.0));
        let b = doc.add(line(2.0));
        let c = doc.add(line(3.0));
        assert_eq!(doc.print_width_of(a), None);
        doc.set_layer_print_width(0, Some(0.35));
        doc.set_print_width(&[b], PrintWidth::Millimetres(1.4));
        doc.set_print_width(&[c], PrintWidth::Default);
        assert_eq!(doc.print_width_of(a), Some(0.35));
        assert_eq!(doc.print_width_of(b), Some(1.4));
        assert_eq!(doc.print_width_of(c), None);
        // Kept within what can be set, to two decimals.
        doc.set_print_width(&[a], PrintWidth::Millimetres(9.123));
        assert_eq!(doc.print_width_of(a), Some(PrintWidth::MOST));
        let folder = std::env::temp_dir().join(format!("curva-widths-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("widths.curva");
        doc.save(&path).unwrap();
        assert_eq!(Document::open(&path).unwrap().state(), doc.state());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn objects_and_layers_from_before_widths_open_with_the_default_line() {
        let object: Object =
            serde_json::from_str(r#"{"id":3,"curve":{"Line":{"start":[0,0,0],"end":[1,0,0]}}}"#)
                .unwrap();
        assert_eq!(object.print_width, PrintWidth::ByLayer);
        assert!(!object.locked);
        assert_eq!(object.group, None);
        let layer: Layer = serde_json::from_str(
            r#"{"id":0,"name":"Default","colour":[1,1,1],"visible":true,"locked":false}"#,
        )
        .unwrap();
        assert_eq!(layer.print_width, None);
    }

    #[test]
    fn saved_files_reopen_with_the_same_objects() {
        let folder = std::env::temp_dir().join(format!("curva-doc-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("model.curva");
        let mut doc = Document::default();
        doc.add(line(7.0));
        doc.add(Curve::circle([1.0, 2.0, 3.0], 4.0).unwrap());
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.state(), doc.state());
        assert_eq!(opened.path(), Some(path.as_path()));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn files_are_zip_packages_and_older_json_files_still_open() {
        let folder = std::env::temp_dir().join(format!("curva-zip-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut doc = Document::default();
        for i in 0..200 {
            doc.add(Curve::circle([f64::from(i) * 30.0, 0.0, 0.0], 10.0).unwrap());
        }
        let package = folder.join("new.curva");
        doc.save(&package).unwrap();
        let bytes = std::fs::read(&package).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"), "not a zip package");
        assert_eq!(Document::open(&package).unwrap().state(), doc.state());
        // The same model as the JSON text files were before.
        let old = folder.join("old.curva");
        let text = serde_json::to_string_pretty(&FileContents {
            format: FORMAT.to_owned(),
            version: 0,
            state: doc.state().clone(),
            views: Vec::new(),
            cplanes: Vec::new(),
            styles: Vec::new(),
        })
        .unwrap();
        std::fs::write(&old, &text).unwrap();
        assert_eq!(Document::open(&old).unwrap().state(), doc.state());
        assert!(
            bytes.len() * 5 < text.len(),
            "{} vs {}",
            bytes.len(),
            text.len()
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_copy_is_written_whole_without_becoming_the_location() {
        let folder = std::env::temp_dir().join(format!("curva-copy-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut doc = Document::default();
        doc.add(line(5.0));
        let copy = folder.join("copy.curva");
        doc.write_copy(&copy).unwrap();
        // Written twice, the second replaces the first; no partial file is left beside it.
        doc.write_copy(&copy).unwrap();
        assert_eq!(doc.path(), None);
        assert_eq!(Document::open(&copy).unwrap().state(), doc.state());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn solids_save_and_reopen_exactly() {
        let folder = std::env::temp_dir().join(format!("curva-body-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("solids.curva");
        let mut doc = Document::default();
        let id = doc.add_body(Body::cuboid([1.0, 2.0, 3.0], [4.0, 5.0, 6.0]).unwrap());
        doc.transform(&[id], &Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], 0.3));
        doc.add(line(2.0));
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.state(), doc.state());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn files_from_before_solids_still_open() {
        let folder = std::env::temp_dir().join(format!("curva-old-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("old.curva");
        std::fs::write(
            &path,
            r#"{"format":"curva-first-slice","state":{"objects":[{"id":0,"curve":{"Line":{"start":[0,0,0],"end":[3,0,0]}}}],"next_id":1}}"#,
        )
        .unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.state().objects[0].curve(), Some(&line(3.0)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_in_another_format_is_refused() {
        let folder = std::env::temp_dir().join(format!("curva-bad-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("other.curva");
        std::fs::write(
            &path,
            r#"{"format":"other","state":{"objects":[],"next_id":0}}"#,
        )
        .unwrap();
        assert!(Document::open(&path).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn undo_brings_back_the_selection_that_came_with_the_change() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        let before = doc.state().clone();
        doc.remove(&[line]);
        doc.record_change_with(before, &[line]);
        assert!(doc.selection().is_empty());
        assert!(doc.undo());
        assert_eq!(doc.selection(), vec![line]);
        assert!(doc.redo());
        assert!(doc.selection().is_empty());
    }

    #[test]
    fn the_undo_and_redo_steps_name_themselves_and_several_can_be_undone_at_once() {
        let mut doc = Document::default();
        let before = doc.state().clone();
        doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.record_change(before);
        doc.name_undo_step("Move");
        assert_eq!(doc.undo_name(), Some("Move"));
        assert!(doc.undo());
        assert_eq!(doc.redo_name(), Some("Move"));
        assert_eq!(doc.undo_steps(5), 0, "only what there was is undone");
        assert_eq!(doc.undo_names(), Vec::<String>::new());
    }

    #[test]
    fn a_plain_change_never_leaves_undo_selecting_what_it_removed() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        let before = doc.state().clone();
        let added = doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        doc.select(&[added]);
        doc.record_change(before);
        assert!(doc.undo());
        assert!(
            !doc.selection().contains(&added),
            "an undone object is not selected"
        );
        assert!(doc.redo());
        assert_eq!(
            doc.selection(),
            vec![added],
            "redo selects what was there after"
        );
    }

    #[test]
    fn the_unit_is_kept_in_the_file_and_scaling_keeps_real_sizes() {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        doc.set_unit(Unit::Metres, true);
        let length = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((length - 1.0).abs() < 1e-12);
        doc.set_unit(Unit::Millimetres, false);
        let kept = doc.state().objects[0].curve().unwrap().length().unwrap();
        assert!((kept - 1.0).abs() < 1e-12);
        doc.set_unit(Unit::Metres, false);
        let folder = std::env::temp_dir().join(format!("curva-unit-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("unit.curva");
        doc.save(&file).unwrap();
        assert_eq!(Document::open(&file).unwrap().state().unit, Unit::Metres);
        let _ = std::fs::remove_dir_all(&folder);
    }
}

#[cfg(test)]
mod undo_with_views_tests {
    use super::*;

    fn a_view(name: &str) -> SavedView {
        SavedView {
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
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
        }
    }

    #[test]
    fn a_step_that_only_adds_a_view_is_one_undo_step_and_redo_brings_it_back() {
        let mut doc = Document::default();
        let before = doc.state().clone();
        let styles = doc.view_styles().to_vec();
        let views = doc.views().to_vec();
        doc.put_view(a_view("Plan"));
        assert!(doc.changed_since(&before, &styles, &views));
        doc.record_change_with_views(before, styles, views, &[]);
        assert!(doc.undo());
        assert!(doc.views().is_empty(), "undo takes the view back");
        assert!(doc.redo());
        assert_eq!(doc.views().len(), 1, "redo brings it back");
    }

    #[test]
    fn a_panel_rename_of_a_view_is_one_undo_step_and_redo_brings_the_new_name_back() {
        let mut doc = Document::default();
        doc.save_view(a_view("Plan"));
        assert!(doc.rename_view("Plan", "Ground plan"));
        assert_eq!(doc.views()[0].name, "Ground plan");
        assert!(doc.undo());
        assert_eq!(
            doc.views()[0].name,
            "Plan",
            "one undo brings the old name back"
        );
        assert!(doc.undo(), "the step that saved the view is still there");
        assert!(doc.views().is_empty());
        assert!(doc.redo());
        assert!(doc.redo());
        assert_eq!(
            doc.views()[0].name,
            "Ground plan",
            "redo brings the new name back"
        );
    }
}
