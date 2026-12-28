//! The model: objects, selection, undo and redo, and saving.

use curva_kernel::{Body, Curve, Point, Similarity};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod bulk_tests;
mod remembered;

mod edges;
pub mod file_templates;
pub mod find_text;
mod plan_above;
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
mod revision;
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
pub mod room_finding;
pub mod rooms;
mod storey_height;
pub mod wall_faces;
pub use measure::Measure;
pub mod log_file;
pub mod meshing;
pub mod multi_edit;
pub mod opo;
pub use opening_flip::OpeningSide;
mod opening_flip;
mod opo_fit;
mod organise;
pub mod plan;
pub mod primitive_sizes;
mod purge;
pub mod templates;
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
mod file_error;
mod save_problem;
mod unsaved;
pub use clone_sheets::{CloneSheetError, CloneSheetFolder, ClonedSheet};
pub mod clone_views;
pub use clone_views::{CloneViewError, CloneViewFolder, ClonedView};
mod view_folders;
pub use view_folders::{DEFAULT_VIEW_FOLDERS, default_view_folder};
mod views;
pub use views::{SavedCPlane, SavedView, ViewCrop, annotation_shows_in, views_for_viewports};
pub mod viewpoints;
pub use viewpoints::{Viewpoint, ViewpointKind};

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

mod file_format;
pub(crate) use file_format::{FORMAT, FileContents, MODEL_ENTRY};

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
    /// This model's revision: see [`Document::revision`].
    revision: revision::Revision,
    /// The objects that could not be read when the file was opened, each named (kind, layer,
    /// id, and the reason). The first save asks before writing the model again.
    skipped_on_open: Vec<String>,
    /// The fields the file has that this Curva does not know, by their path. Kept aside, and
    /// dropped by the first save unless the user says otherwise.
    unknown_on_open: Vec<String>,
    state: State,
    selection: BTreeSet<u64>,
    /// The objects no open pane shows, set by the app (see [`Document::set_unshown`]). Not saved.
    unshown: BTreeSet<u64>,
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
    /// Live results whose remake failed since the app last asked, so it can say so. Not saved.
    remake_failed: Vec<u64>,
    /// Objects that became out of date since the app last asked, with why. Not saved.
    out_of_date_new: Vec<(u64, object::OutOfDate)>,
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
            out_of_date: None,
            view: None,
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

    /// Tags each annotation added from `first_id` on with the saved view `view` (`None` for the
    /// plain model). Only a drawing command calls it, for what it has just drawn in its pane; a
    /// change made later never retags.
    pub fn tag_annotations_since(&mut self, first_id: u64, view: Option<u64>) {
        for object in &mut self.state.objects {
            if object.id >= first_id && matches!(object.shape, Shape::Annotation(_)) {
                std::sync::Arc::make_mut(object).view = view;
            }
        }
    }

    /// The id the next object added will take.
    #[must_use]
    pub fn next_object_id(&self) -> u64 {
        self.state.next_id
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

    /// Sets the objects no open pane shows, as the app found them from the panes' hidden lists.
    /// A view change, not a model change: it does not bump the revision, and is not saved.
    pub fn set_unshown(&mut self, ids: BTreeSet<u64>) {
        self.unshown = ids;
    }

    /// The objects no open pane shows (see [`Self::set_unshown`]).
    #[must_use]
    pub fn unshown(&self) -> &BTreeSet<u64> {
        &self.unshown
    }

    /// The objects that can be selected: not hidden, not on a hidden or locked layer, and shown by
    /// an open pane (not in [`Self::unshown`]). Select All, Invert, the by-type selectors and their
    /// counts all take what this gives.
    #[must_use]
    pub fn selectable(&self) -> Vec<u64> {
        // Through the layer's parents (spec `sublayers.md` §1).
        let open = |layer: u64| self.state.layer_shown(layer) && !self.state.layer_locked(layer);
        self.state
            .objects
            .iter()
            .filter(|object| {
                !object.hidden
                    && !object.locked
                    && object.space == self.space
                    && open(object.layer)
                    && !self.unshown.contains(&object.id)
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

    /// The objects that became out of date since the last call, with why (see `OutOfDate`).
    pub fn take_out_of_date(&mut self) -> Vec<(u64, object::OutOfDate)> {
        std::mem::take(&mut self.out_of_date_new)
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
        self.revision.bump();
        self.state = state;
        self.drop_missing_selection();
    }

    fn drop_missing_selection(&mut self) {
        let existing: BTreeSet<u64> = self.state.objects.iter().map(|o| o.id).collect();
        self.selection.retain(|id| existing.contains(id));
    }

    /// Steps back one change. Returns false when there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        self.revision.bump();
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
        self.revision.bump();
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

pub use storey_height::keep_storey_height;
#[cfg(test)]
mod tests;
