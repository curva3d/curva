//! The command framework (spec `docs/specs/command-framework.md`). A command written as a
//! [`Recipe`] states only what is its own: its options, the steps it asks for given the answers so
//! far, and what the answers make. Everything else is done here once for every command: asking,
//! options in Rhino's style and remembered between runs, typed input, the live preview (which is
//! always exactly the result), and adding the result to the model.
//!
//! Typed distances and angles for points, and sizes that follow the mouse, come from the
//! processor and [`Request::along`], so every recipe step gets them without asking.

use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

#[cfg(test)]
mod aim_tests;
#[cfg(test)]
mod choice_tests;
#[cfg(test)]
mod cursor_tests;
#[cfg(test)]
mod default_tests;
mod edits;
#[cfg(test)]
mod last_line_tests;
#[cfg(test)]
mod length_tests;
#[cfg(test)]
mod mesh_faces_tests;
mod options;
#[cfg(test)]
mod pick_tests;
mod run;
#[cfg(test)]
mod settings_tests;
mod steps;
pub use options::*;
pub use run::*;
pub use steps::*;

/// How far from a curve a picked point may be, in millimetres, to mean that curve.
pub const ON_CURVE: f64 = 1e-3;

/// An answer to a step.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A position.
    Point(Point),
    /// A number.
    Number(f64),
    /// Chosen objects.
    Objects(Vec<u64>),
    /// Picked edges of surfaces and solids.
    Edges(Vec<curva_document::EdgePick>),
    /// Picked faces of surfaces and solids.
    Faces(Vec<curva_document::FacePick>),
    /// Picked points, edges and faces of meshes and SubDs.
    MeshParts(Vec<curva_document::MeshPick>),
    /// An option chosen as an answer ([`OptionKind::Act`]), by its name.
    Word(&'static str),
    /// Enter on an optional step.
    Empty,
    /// Words typed at a step asking for them, such as a name or an id ([`StepDef::text`]).
    Text(String),
    /// The point given to an option that takes one ([`OptionKind::Aim`]), by its name. It is an
    /// answer like any other: Undo takes it back.
    Aim {
        /// The option it answers.
        option: &'static str,
        /// The point picked.
        at: Point,
    },
}

impl Value {
    /// The position, if it is one.
    #[must_use]
    pub fn point(&self) -> Option<Point> {
        match self {
            Self::Point(p) => Some(*p),
            _ => None,
        }
    }

    /// The number, if it is one.
    #[must_use]
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// The typed words, if they are some.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(words) => Some(words),
            _ => None,
        }
    }
}

/// What a recipe's answers make, for the model or for the preview.
#[derive(Clone, Debug, Default)]
pub struct Made {
    /// New objects.
    pub add: Vec<Shape>,
    /// Objects changed in place, keeping their ids and layers.
    pub replace: Vec<(u64, Shape)>,
    /// Objects taken away.
    pub remove: Vec<u64>,
    /// New objects made from existing ones, which go on their source's layer unless
    /// `output_layer` is set.
    pub derived: Vec<Derived>,
    /// The layer every object in `derived` goes on, instead of its source's: Rhino's
    /// `OutputLayer` set to Current. `None` keeps each source's layer.
    pub output_layer: Option<u64>,
    /// Lines that only guide while the command runs, such as from a centre to the pointer.
    pub guides: Vec<Curve>,
    /// What to report when done.
    pub message: Option<Message>,
    /// A live boolean: the one result made keeps these inputs, hidden, and follows them.
    pub live: Option<(curva_document::LiveHow, Vec<u64>, Vec<u64>)>,
    /// Changes to objects' state rather than their shapes, made after everything else.
    pub edits: Vec<Edit>,
    /// A change of view to ask the interface for when done, as Plan asks.
    pub view: Option<crate::ViewRequest>,
}

impl Made {
    /// Everything it adds or changes, for the preview.
    fn shapes(&self) -> impl Iterator<Item = &Shape> {
        self.add
            .iter()
            .chain(self.replace.iter().map(|(_, s)| s))
            .chain(self.derived.iter().map(|d| &d.shape))
    }
}

/// A change to objects' state rather than their shapes.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// Sets a value under this key on these OPO objects, in one undo step.
    SetValues(Vec<u64>, String, serde_json::Value),
    /// Locks these objects.
    Lock(Vec<u64>),
    /// Unlocks every locked object.
    UnlockAll,
    /// Puts these objects in one new group.
    Group(Vec<u64>),
    /// Puts the objects just made in new groups: these many in each, in the order made.
    GroupNew(Vec<usize>),
    /// Breaks up the groups of these objects.
    Ungroup(Vec<u64>),
    /// Makes the groups of these objects one group with this name; a group already called that
    /// takes them in, as Rhino's SetGroupName does.
    NameGroups(Vec<u64>, String),
    /// Puts these objects in the group of this name, made if there is none (AddToGroup).
    AddToGroup(Vec<u64>, String),
    /// Takes these objects out of their groups, which keep the rest (RemoveFromGroup).
    LeaveGroups(Vec<u64>),
    /// Adds copies of these objects outside any group and selects them, leaving the objects in
    /// their groups (RemoveFromGroup's `Copy`).
    CopyOutOfGroups(Vec<u64>),
    /// Selects these objects, and only these.
    Select(Vec<u64>),
    /// Selects the pieces an object was split into, and only those: the objects the command adds
    /// and those it changes in place. Rhino 8 leaves the pieces of SplitDisjointMesh and Explode
    /// selected (curva3d/curva#869).
    SelectPieces,
    /// Shows these hidden objects (ShowSelected); others are left as they are.
    Show(Vec<u64>),
    /// Sets these objects' own section style, or clears it so they take their layer's; for a
    /// clipping plane's rectangle, sets the plane's.
    SectionStyle(Vec<u64>, Option<curva_document::section::SectionStyle>),
    /// Sets these layers' section style, or clears it.
    LayerSectionStyle(Vec<u64>, Option<curva_document::section::SectionStyle>),
    /// Takes away what nothing uses, of these kinds (Purge).
    Purge(curva_document::PurgeWhat),
    /// Sets a wall's path, as WallSetPath does; the wall rebuilds from it.
    WallPath(u64, Vec<curva_kernel::Point>),
    /// Puts the objects just made on the layer at this path, made if there is none (for
    /// VisualARQ's Sections layer).
    LayerNew(String),
    /// Sets this user text on the objects just made.
    UserTextNew(String, String),
    /// Defines a custom parameter for a class in the file.
    DefineParameter(curva_document::parameters::CustomDef),
    /// Renames a custom parameter of a class (class, old name, new name), with its values.
    RenameParameter(String, String, String),
    /// Deletes a custom parameter of a class (class, name), and the values of it.
    DeleteParameter(String, String),
    /// Makes the document's own profile from this draft, or changes the shape of the profile
    /// that has its name (a re-pick), as one step.
    OwnProfile(OwnProfileDraft),
}

/// A profile's name, outline, holes and base point, in millimetres in its plane, as an [`Edit`]
/// carries it.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnProfileDraft {
    /// The name the profile has in the lists.
    pub name: String,
    /// The outline, as the curve was picked.
    pub outline: curva_document::ProfileCurve,
    /// The holes, each as its curve was picked.
    pub holes: Vec<curva_document::ProfileCurve>,
    /// The base point, placed at a column's or beam's first point.
    pub base: [f64; 2],
}

/// A new object made from an existing one, such as an offset.
#[derive(Clone, Debug)]
pub struct Derived {
    /// The new object.
    pub shape: Shape,
    /// The object it was made from, whose layer it goes on.
    pub from: u64,
    /// How it follows its source when that changes, if it does (`History`).
    pub history: Option<curva_document::Recipe>,
}

/// The steps of a run of points ended by Enter, as Polyline and Curve take them: the first point,
/// then one more each time, which Enter may answer once `enough` points are placed. Each point is
/// measured from the one before, so typed distances and angles work. A run already ended by Enter
/// asks nothing more.
#[must_use]
pub fn point_run(
    cx: &Context<'_>,
    first: &'static str,
    next: &'static str,
    enough: usize,
) -> Vec<StepDef> {
    point_run_with(cx, first, next, next, enough)
}

/// As [`point_run`], with `more` as the prompt of the step that Enter can end, once `enough` corners
/// are in: that prompt says so.
pub fn point_run_with(
    cx: &Context<'_>,
    first: &'static str,
    next: &'static str,
    more: &'static str,
    enough: usize,
) -> Vec<StepDef> {
    let points: Vec<Point> = cx.values.iter().filter_map(Value::point).collect();
    let mut steps: Vec<StepDef> = cx
        .values
        .iter()
        .enumerate()
        .map(|(i, _)| StepDef::point(if i == 0 { first } else { next }))
        .collect();
    if cx.values.last() == Some(&Value::Empty) {
        return steps;
    }
    let mut step = StepDef::point(if points.is_empty() {
        first
    } else if points.len() >= enough {
        more
    } else {
        next
    });
    if let Some(last) = points.last() {
        step = step.from(*last);
    }
    if points.len() >= enough {
        step = step.optional();
    }
    steps.push(step);
    steps
}

/// The points of a run made by [`point_run`].
#[must_use]
pub fn run_points(cx: &Context<'_>) -> Vec<Point> {
    cx.values.iter().filter_map(Value::point).collect()
}

/// The option values, and the mode, as they stood when one answer was given (Rhino's per-point
/// settings): an option changed after a point does not change that point's record.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    /// The mode chosen then, if any.
    pub mode: Option<&'static str>,
    /// Each option's value then, as text: `Yes`/`No` for a toggle, the number for a number.
    pub options: Vec<(&'static str, String)>,
}

/// What a recipe sees: the model, the answers so far, the mode chosen, and its options' values.
pub struct Context<'a> {
    /// The settings each answer was given with, one for each of `values`.
    pub(crate) settings: &'a [Settings],
    /// The model.
    pub doc: &'a Document,
    /// The answers so far, first step first.
    pub values: &'a [Value],
    /// The way of making chosen for this run, if any.
    pub mode: Option<&'static str>,
    command: &'static str,
    options: &'static [OptionDef],
    /// The construction plane when the first answer came, which the command keeps.
    plane: Option<[Point; 2]>,
    /// For the preview: a number being typed for an option, standing in for its value.
    held: Option<(&'static str, f64)>,
    /// Whether this is for the preview rather than the result, so a recipe can show less of a
    /// heavy change.
    pub previewing: bool,
    /// How many of `values` are real answers; for the preview, the rest stand in for the step
    /// being asked.
    pub answered: usize,
    /// Where the pointer is: in the preview, as it moves, also while a number is typed; for the
    /// result, where it was when the latest answer was given. `None` off the views, or for an
    /// answer given without it, as in a script.
    cursor: Option<Point>,
    /// The selection set aside by a step that a selection made beforehand does not answer.
    set_aside: &'a [u64],
    /// The options for this run only ([`OptionKind::ThisRun`]) flipped so far in it.
    flipped: &'a [&'static str],
    /// The names typed or chosen in this run only, for a recipe that does not remember them
    /// ([`Recipe::REMEMBER_NAME`]).
    names: &'a [(&'static str, String)],
    /// Whether the recipe keeps names for the document's later runs ([`Recipe::REMEMBER_NAME`]).
    remembers_names: bool,
    /// The recipe's starting value for a number option, from the model and the answers so far
    /// ([`Recipe::default_number`]).
    default_number: fn(&Document, &[Value], &str) -> Option<f64>,
    /// The recipe's starting name for a name option, from the model ([`Recipe::default_name`]).
    default_name: fn(&Document, &str) -> Option<String>,
    /// The recipe's starting value for a toggle ([`Recipe::default_toggle`]).
    default_toggle: fn(&Document, &str) -> Option<bool>,
}

impl Context<'_> {
    /// The selection made before the command, set aside while a step that it does not answer
    /// was asked ([`StepDef::setting_selection_aside`]); empty otherwise.
    #[must_use]
    pub fn set_aside(&self) -> &[u64] {
        self.set_aside
    }

    /// Where the pointer is, or was when the latest answer was given, snaps and typed
    /// constraints applied: so a typed amount can go on the side the pointer is on, as Rhino puts
    /// it. See the `cursor` field.
    #[must_use]
    pub fn cursor(&self) -> Option<Point> {
        self.cursor
    }

    /// A yes-or-no option's value.
    #[must_use]
    pub fn toggle(&self, name: &str) -> bool {
        match self.options.iter().find(|o| o.name == name).map(|o| o.kind) {
            Some(OptionKind::Toggle(default)) => {
                let default = (self.default_toggle)(self.doc, name).unwrap_or(default);
                self.doc
                    .remembered(&key(self.command, name))
                    .map_or(default, |v| v != 0.0)
            }
            Some(OptionKind::ThisRun(default)) => default != self.flipped.contains(&name),
            _ => false,
        }
    }

    /// A name option's value, or which of its two a flipped one holds.
    #[must_use]
    pub fn name(&self, name: &str) -> String {
        match self.options.iter().find(|o| o.name == name).map(|o| o.kind) {
            Some(OptionKind::Name(default) | OptionKind::Flip(default, _)) => self
                .typed_this_run(name)
                .or_else(|| self.remembered_name(name))
                .or_else(|| (self.default_name)(self.doc, name))
                .unwrap_or_else(|| default.to_owned()),
            _ => String::new(),
        }
    }

    /// The name typed or chosen for `name` in this run, when the recipe does not remember names.
    fn typed_this_run(&self, name: &str) -> Option<String> {
        self.names
            .iter()
            .find(|(option, _)| *option == name)
            .map(|(_, value)| value.clone())
    }

    /// The name kept for `name` in the document by an earlier run, if the recipe keeps names.
    fn remembered_name(&self, name: &str) -> Option<String> {
        if !self.remembers_names {
            return None;
        }
        self.doc
            .remembered_text(&key(self.command, name))
            .map(str::to_owned)
    }

    /// Whether a name option has been typed or chosen before, so its value is not the default.
    #[must_use]
    /// The point given to the option `name` ([`OptionKind::Aim`]), the last one given.
    pub fn aim(&self, name: &str) -> Option<Point> {
        self.values.iter().rev().find_map(|value| match value {
            Value::Aim { option, at } if *option == name => Some(*at),
            _ => None,
        })
    }

    /// Whether the option `name` was typed for this recipe and remembered.
    pub fn typed(&self, name: &str) -> bool {
        self.typed_now(name) || self.kept(name)
    }

    /// Whether the option was typed or picked in this run, and not only kept from an earlier one.
    /// The order a value wins in is: typed now, then a style picked, then a value kept, then the
    /// default; a style is checked by the command that has one.
    #[must_use]
    pub fn typed_now(&self, name: &str) -> bool {
        self.typed_this_run(name).is_some()
    }

    /// Whether a name or a number for the option was kept in the document by an earlier run.
    fn kept(&self, name: &str) -> bool {
        self.remembered_name(name).is_some()
            || self.doc.remembered(&key(self.command, name)).is_some()
    }

    /// An option's value as it stood when answer `index` was given: `Yes`/`No` for a toggle, the
    /// number for a number. `None` for an option with no record, or an answer with none.
    #[must_use]
    pub fn setting_at(&self, index: usize, option: &str) -> Option<&str> {
        self.settings
            .get(index)?
            .options
            .iter()
            .find(|(name, _)| *name == option)
            .map(|(_, value)| value.as_str())
    }

    /// The mode chosen when answer `index` was given.
    #[must_use]
    pub fn mode_at(&self, index: usize) -> Option<&'static str> {
        self.settings.get(index)?.mode
    }

    /// A number option's value.
    #[must_use]
    pub fn number(&self, name: &str) -> f64 {
        if let Some((held, value)) = self.held
            && held == name
        {
            return value;
        }
        let Some(option) = self.options.iter().find(|o| o.name == name) else {
            return 0.0;
        };
        let default = match option.kind {
            OptionKind::Distance {
                default,
                millimetres: true,
                ..
            } => default / self.doc.state().unit.millimetres(),
            OptionKind::Number(default)
            | OptionKind::Area(default)
            | OptionKind::Distance { default, .. }
            | OptionKind::SignedDistance { default }
            | OptionKind::Distances(default) => default,
            OptionKind::Whole { default, .. } => f64::from(default),
            OptionKind::Tolerance => self.doc.state().unit.tolerance(),
            _ => return 0.0,
        };
        // The recipe's starting value from the model, if it gives one, else the option's own.
        let default = (self.default_number)(self.doc, self.values, name).unwrap_or(default);
        // Remembered for each value of another option, each with its own start, if it says so.
        let starting = option.per.map_or(default, |per| {
            let by = self.name(per.by);
            per.starting
                .iter()
                .find(|(value, _)| value.eq_ignore_ascii_case(&by))
                .map_or(default, |(_, start)| *start)
        });
        let key = self.memory_key(option);
        kept_for(self.doc, &key, &option.kind).unwrap_or(starting)
    }

    /// The second of a two-length option's values ([`OptionKind::Distances`]).
    #[must_use]
    pub fn second_number(&self, name: &str) -> f64 {
        let Some(option) = self.options.iter().find(|o| o.name == name) else {
            return 0.0;
        };
        let OptionKind::Distances(default) = option.kind else {
            return 0.0;
        };
        self.doc
            .remembered_length(&second_key(&self.memory_key(option)))
            .unwrap_or(default)
    }

    /// The key a number option's value is remembered under: the command's and the option's
    /// names, and the other option's value when it is remembered for each of them.
    pub(super) fn memory_key(&self, option: &OptionDef) -> String {
        match option.per {
            Some(per) => {
                format!("{}.{}", key(self.command, option.name), self.name(per.by)).to_lowercase()
            }
            None => key(self.command, option.name),
        }
    }

    /// The construction plane's X and Y directions: the one in use when the first answer came,
    /// kept for the rest of the command, as in Rhino, even if another viewport is used later.
    #[must_use]
    pub fn plane(&self) -> [Point; 2] {
        self.plane.unwrap_or_else(|| self.doc.work_plane())
    }
}

/// Where an option's value is remembered.
fn key(command: &str, option: &str) -> String {
    format!("{command}.{option}").to_lowercase()
}

/// The number kept under `key`, as a length in the model's unit when `length` is set (kept in
/// millimetres, see [`Document::remembered_length`]), else as it is kept. The one place that
/// reads a remembered value for a step or an option.
pub(super) fn kept_number(doc: &Document, key: &str, length: bool) -> Option<f64> {
    if length {
        doc.remembered_length(key)
    } else {
        doc.remembered(key)
    }
}

/// Keeps `value` under `key`: a length given in the model's unit is kept in millimetres (see
/// [`Document::remember_length`]), anything else as it is. The one place that writes one.
pub(super) fn keep_number(doc: &mut Document, key: &str, value: f64, length: bool) {
    if length {
        doc.remember_length(key, value);
    } else {
        doc.remember(key, value);
    }
}

/// The number kept under `key` for an option of `kind`: an area in the model's unit squared, a
/// length in the model's unit, anything else as it is kept.
pub(super) fn kept_for(doc: &Document, key: &str, kind: &OptionKind) -> Option<f64> {
    match kind {
        OptionKind::Area(_) => doc.remembered_area(key),
        _ if kind.is_length() => doc.remembered_length(key),
        _ => doc.remembered(key),
    }
}

/// Keeps `value` under `key` for an option of `kind`, as [`kept_for`] reads it back.
pub(super) fn keep_for(doc: &mut Document, key: &str, value: f64, kind: &OptionKind) {
    match kind {
        OptionKind::Area(_) => doc.remember_area(key, value),
        _ if kind.is_length() => doc.remember_length(key, value),
        _ => doc.remember(key, value),
    }
}

/// Where the second of a two-length option's values is remembered.
fn second_key(key: &str) -> String {
    format!("{key}.second")
}

/// The point remembered under `key`, kept as its three coordinates ([`OptionKind::Last`]).
fn remembered_point(doc: &Document, key: &str) -> Option<Point> {
    let [x, y, z] = ["x", "y", "z"].map(|axis| doc.remembered(&format!("{key}.{axis}")));
    Some([x?, y?, z?])
}

/// The line remembered under `key`: the points of its two steps ([`OptionKind::LastLine`]).
fn remembered_line(doc: &Document, key: &str) -> Option<[Point; 2]> {
    Some([
        remembered_point(doc, key)?,
        remembered_point(doc, &second_key(key))?,
    ])
}

/// Remembers `point` under `key`, for [`remembered_point`].
fn remember_point(doc: &mut Document, key: &str, point: Point) {
    for (axis, value) in ["x", "y", "z"].into_iter().zip(point) {
        doc.remember(&format!("{key}.{axis}"), value);
    }
}

/// A command stated as its options, its steps and what it makes.
pub trait Recipe: Default + 'static {
    /// Its name, which also keys its remembered options.
    const NAME: &'static str;
    /// Its options; none by default.
    const OPTIONS: &'static [OptionDef] = &[];
    /// Whether what the answers make goes into the model after each answer, as Rhino's Copy
    /// places each copy at once, so later answers can snap to it. Off by default.
    const PLACES_AS_IT_GOES: bool = false;
    /// Whether what each answer makes goes into the model for good as soon as it is given, as
    /// Rhino's Trim cuts at each click. `make` then makes only what the last answer changes, from
    /// the model as it now is; the run stays one undo step and Escape keeps what was done. Off by
    /// default.
    const APPLIES_EACH_ANSWER: bool = false;
    /// Whether a name typed or chosen for a name option is kept for the document's later runs, as
    /// a number is. Off, the name holds for this run only, and the next run starts from
    /// [`Recipe::default_name`] again.
    const REMEMBER_NAME: bool = true;

    /// The steps to ask, given the answers and mode so far. The list may change as they come in,
    /// and the command finishes once every step in it is answered.
    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef>;

    /// Checks the answers so far, after each one, so a command stops as soon as it cannot go on
    /// (a flat base, points in a line). Nothing to check by default.
    ///
    /// # Errors
    /// A message saying why the command cannot go on.
    fn check(&self, _cx: &Context<'_>) -> Result<(), Message> {
        Ok(())
    }

    /// The number a pick gives to the option it fills (see [`OptionKind::Pick`]): `picked` is the
    /// object's id and the part picked on its mesh. `None` (the default) when the pick gives none,
    /// and the pick is asked again.
    fn value_of_pick(
        &self,
        _cx: &Context<'_>,
        _option: &'static str,
        _picked: (u64, curva_document::MeshPart),
    ) -> Option<f64> {
        None
    }

    /// The names a name option may take, such as the document's hatch patterns; `None` (the
    /// default) takes any. A typed name matches one of them whatever its capitals.
    fn choices(&self, _cx: &Context<'_>, _option: &str) -> Option<Vec<String>> {
        None
    }

    /// Whether the answer just given can be taken. If not, it is dropped and the step asked
    /// again, with the reason as its prompt, so the person sees why and can answer afresh. Every
    /// answer is taken by default.
    ///
    /// # Errors
    /// A message saying why the answer cannot be taken.
    fn accepts(&self, _cx: &Context<'_>) -> Result<(), Message> {
        Ok(())
    }

    /// Checks the answers once the person has ended the points with Enter. A reason keeps the
    /// command open: the step is asked again with it as the prompt. Asked only then, never for
    /// previews. Nothing to check by default.
    ///
    /// # Errors
    /// A message saying why the command cannot end yet.
    fn finish_check(&self, _cx: &Context<'_>) -> Result<(), Message> {
        Ok(())
    }

    /// Why the answer just given cannot be taken, when `accepts` refuses it: the step is asked
    /// again with this message as its prompt, so the user sees the reason. `None` (the default)
    /// keeps the step's own prompt.
    fn refusal(&self, _cx: &Context<'_>) -> Option<Message> {
        None
    }

    /// A number option's starting value, taken from the model and the answers so far, which it
    /// has until a value is typed: as Rhino starts ExtractMeshFacesByArea's limits from the mesh's
    /// faces. A value remembered for the document still wins over it, as a typed value wins in
    /// Rhino (Rhino keeps typed values for the profile, across documents). `None` (the default)
    /// keeps the option's own starting value.
    fn default_number(_doc: &Document, _values: &[Value], _option: &str) -> Option<f64> {
        None
    }

    /// A name option's starting value, computed from the model when the prompt is shown, so it
    /// can be the next free name of a kind. A name typed before still wins over it. `None` (the
    /// default) keeps the option's own starting value.
    fn default_name(_doc: &Document, _option: &str) -> Option<String> {
        None
    }

    /// A toggle's starting value, taken from the model, which it has until it is flipped, as a
    /// window's sill boards start as the bundled object's own default says. A value remembered for
    /// the document still wins over it. `None` (the default) keeps the option's own starting value.
    fn default_toggle(_doc: &Document, _option: &str) -> Option<bool> {
        None
    }

    /// What the answers make. For the preview, `cx.values` may stop short, with the pointer or
    /// typed number standing in for the step being asked; return what can be shown so far.
    ///
    /// # Errors
    /// A message saying why nothing can be made from these answers.
    fn make(&self, cx: &Context<'_>) -> Result<Made, Message>;

    /// The same work as [`Recipe::make`], for a slow recipe to run on its own thread against a
    /// copy of the model (see [`Background`]). The copy is checked against the model when the
    /// result comes back: a result is only put in if the model has not changed since. `None`, the
    /// default, keeps the work on the main thread.
    fn background(&self, _cx: &Context<'_>) -> Option<Background> {
        None
    }
}

/// Work a recipe's `make` for a copy of the model, on its own thread. It gets the context built
/// from the copy, with the answers, and must not depend on anything else. It gets a check for
/// whether the work was stopped (Escape), to end early between its steps; a stopped result is
/// dropped anyway, so it may simply finish.
pub type Background =
    Box<dyn FnOnce(&Context<'_>, &dyn Fn() -> bool) -> Result<Made, Message> + Send>;

/// What a run carries from one answer to the next, for its context: the selection set aside, the
/// options flipped for this run, and the names typed for this run.
#[derive(Clone, Copy)]
pub(crate) struct Carried<'a> {
    /// The selection set aside ([`Context::set_aside`]).
    pub(crate) set_aside: &'a [u64],
    /// The options for this run only flipped so far.
    pub(crate) flipped: &'a [&'static str],
    /// The names typed for this run only, when the recipe does not remember them.
    pub(crate) names: &'a [(&'static str, String)],
}

/// The context a recipe makes from, for the answers and the run's settings.
fn context_of<'a, R: Recipe>(
    doc: &'a Document,
    values: &'a [Value],
    settings: &'a [Settings],
    mode: Option<&'static str>,
    plane: Option<[Point; 2]>,
    cursor: Option<Point>,
    carried: Carried<'a>,
) -> Context<'a> {
    Context {
        doc,
        values,
        settings,
        mode,
        command: R::NAME,
        options: R::OPTIONS,
        plane,
        held: None,
        previewing: false,
        answered: values.len(),
        cursor,
        set_aside: carried.set_aside,
        flipped: carried.flipped,
        names: carried.names,
        remembers_names: R::REMEMBER_NAME,
        default_number: R::default_number,
        default_name: R::default_name,
        default_toggle: R::default_toggle,
    }
}
