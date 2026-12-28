//! History: objects that remember how they were made and follow the object they came from: a
//! curve from a curve (mirror, offset), a mesh from a surface or solid (Rhino's `Mesh`, #335).

use crate::network::network_families;
use crate::record_surfaces::{curves_in, linked};
use crate::{Document, OutOfDate, Shape};
use curva_kernel::{Body, Curve, Point, Similarity, sub, unit};
use serde::{Deserialize, Serialize};

pub use crate::extrude::ExtrudeOptions;
mod hatch;
pub use hatch::{HATCH, HatchOptions};

/// How an object was made from another.
/// The maker of a mirror image of a curve, and the options it takes (`MirrorOptions`).
pub const MIRROR: &str = "mirror";
/// The maker of an offset of a curve (`OffsetOptions`).
pub const OFFSET: &str = "offset";
/// The maker of a mesh of a surface or solid (`MeshOptions`).
pub const MESH_OF: &str = "mesh-of";
/// The maker of a loft through curves; it takes no options.
pub const LOFT: &str = "loft";

/// The solids an object keeps: the solids added to it and cut from it, in order, each in the
/// object's own coordinates, so they move with it (spec `architecture-solids.md`). Not a maker:
/// nothing remakes an object from it, so an object with this record is kept as it is.
pub const SOLIDS: &str = "solids";
/// The maker of a surface or solid spun from a curve about an axis (`RevolveOptions`).
pub const REVOLVE: &str = "revolve";
/// The maker of a surface or solid swept along one rail through cross sections (`SweepOptions`).
pub const SWEEP1: &str = "sweep1";
/// The maker of a surface or solid pulled from curves in a straight line (`ExtrudeOptions`).
pub const EXTRUDE: &str = "extrude";
/// The maker of a surface patched through a closed boundary (`PatchOptions`).
pub const PATCH: &str = "patch";
/// The maker of a surface swept along two rails through cross sections; it takes no options.
pub const SWEEP2: &str = "sweep2";
/// The maker of a planar surface or solid from closed curves, with the curves inside them as
/// holes; it takes no options.
pub const PLANAR: &str = "planar";
/// The maker of a network surface through two families of curves; it takes no options.
pub const NETWORK: &str = "network";
/// A whole turn, in degrees: a revolve turned through less than this is capped at its ends if
/// its curve is closed.
const FULL_TURN_DEGREES: f64 = 360.0;

/// The version of the record each maker writes now. A record of a later version is kept as it
/// was read, and is never made or followed.
const VERSION: u32 = 1;

/// The options of a mirror: the mirror it is made with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorOptions {
    /// The mirror.
    pub change: Similarity,
}

/// The options of an offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OffsetOptions {
    /// The direction straight out of the plane it was offset on.
    pub normal: Point,
    /// How far away it is.
    pub distance: f64,
    /// Which side it is on: `1.0` for the left looking along the source.
    pub side: f64,
    /// How its outside corners are filled; sharp in files from before #849.
    #[serde(default)]
    pub corner: curva_kernel::OffsetCorner,
    /// Which of the offset's curves it is, when the offset falls apart into several (#885).
    #[serde(default)]
    pub piece: usize,
    /// Rhino's `Loose` (#514): each vertex moved along its segment, not the offset of the curve.
    #[serde(default)]
    pub loose: bool,
    /// Rhino's `Trim` (#514): the loops an open curve's offset crosses itself with are taken
    /// away.
    #[serde(default)]
    pub trim: bool,
}

/// The options of a revolve: the axis it turns about, from `start` to `end`, the angle it starts
/// at (`start_angle`, 0 when not asked) and the degrees it turns through (`degrees`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RevolveOptions {
    /// The start of the axis.
    pub start: Point,
    /// The end of the axis.
    pub end: Point,
    /// How far round the axis from the curve the turn starts, in degrees.
    #[serde(default)]
    pub start_angle: f64,
    /// How far it turns, in degrees, up to a whole turn.
    pub degrees: f64,
}

/// The options of a sweep: whether the shape blends straight from one cross section to the next
/// (`GlobalShapeBlending`), instead of along an S.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SweepOptions {
    /// The surface closes from the last cross section back to the first (`Closed`).
    #[serde(default)]
    pub closed: bool,
    /// Blend straight from one cross section to the next.
    #[serde(default)]
    pub global_shape_blending: bool,
}

/// The options of a mesh: how fine, from 0 (coarse) to 1 (fine), as Rhino's slider
/// (`curva_mesh::density_tolerances`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeshOptions {
    /// How fine the mesh is.
    pub density: f64,
}

/// How an object was made from others (spec `object-memory.md` §2): the maker, the version of
/// the record that maker wrote, its options as data, and its inputs in order. A record names
/// its maker as text, so a file from a build that knows another maker keeps that record as it
/// was read (#general record).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    /// The maker: one of [`MIRROR`], [`OFFSET`], [`MESH_OF`] or [`LOFT`], or a name this build
    /// does not know.
    maker: String,
    /// The version of the record the maker wrote.
    version: u32,
    /// The maker's options, as data; `null` for a maker with none.
    #[serde(default)]
    options: serde_json::Value,
    /// The objects it is made from, in order: objects still in the model, or copies the record
    /// keeps.
    inputs: Vec<LoftInput>,
}

/// One input of a loft: a curve object still in the model, or the record's own copy of a curve
/// that was deleted, or copied on its own (#loft memory).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LoftInput {
    /// The curve object with this id.
    Linked(u64),
    /// The record's own copy of the curve.
    Copied(Curve),
    /// A solid kept for an object: added to it or cut from it, in its own coordinates (see
    /// [`SOLIDS`]). A kept body is unchanged by anything else in the model.
    Solid {
        /// Whether it is added or cut.
        role: SolidRole,
        /// The solid.
        body: Body,
    },
}

/// Whether a kept solid is added to its object or cut from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SolidRole {
    /// Joined to the object.
    Added,
    /// Taken away from the object.
    Cut,
    /// Taken away from the object by an interference (`AddInterferences`): the solid stays where it
    /// is in the model. Kept apart from `Cut` so that `RemoveInterferences` takes back only these.
    Interference,
}

impl Recipe {
    /// A mirror image of the curve `source`.
    #[must_use]
    pub fn mirror(source: u64, change: Similarity) -> Self {
        Self::new(
            MIRROR,
            &MirrorOptions { change },
            vec![LoftInput::Linked(source)],
        )
    }

    /// An offset of the curve `source`.
    #[must_use]
    pub fn offset(source: u64, options: &OffsetOptions) -> Self {
        Self::new(OFFSET, options, vec![LoftInput::Linked(source)])
    }

    /// A mesh of the surface or solid `source`.
    #[must_use]
    pub fn mesh_of(source: u64, density: f64) -> Self {
        Self::new(
            MESH_OF,
            &MeshOptions { density },
            vec![LoftInput::Linked(source)],
        )
    }

    /// A surface or solid spun from the curve `source` about an axis.
    #[must_use]
    pub fn revolve(source: u64, options: &RevolveOptions) -> Self {
        Self::new(REVOLVE, options, vec![LoftInput::Linked(source)])
    }

    /// A surface swept along the rail `inputs[0]` through the cross sections `inputs[1..]`.
    #[must_use]
    pub fn sweep1(inputs: &[u64], options: &SweepOptions) -> Self {
        Self::new(SWEEP1, options, linked(inputs))
    }

    /// A loft through `inputs`, in order.
    #[must_use]
    pub fn loft(inputs: Vec<LoftInput>) -> Self {
        Self::new(LOFT, &serde_json::Value::Null, inputs)
    }

    /// The solids kept for an object, in order (see [`SOLIDS`]).
    #[must_use]
    pub fn solids(inputs: Vec<LoftInput>) -> Self {
        Self::new(SOLIDS, &serde_json::Value::Null, inputs)
    }

    /// Whether it keeps solids for an object (see [`SOLIDS`]).
    #[must_use]
    pub fn is_solids(&self) -> bool {
        self.maker == SOLIDS
    }

    /// Whether it is memory a copy of its object takes with it: a loft's curves or a solids record.
    #[must_use]
    pub fn is_memory(&self) -> bool {
        self.is_loft() || self.is_solids()
    }

    /// The same solids record with each kept solid mapped by `f`: how a move, turn or mirror of
    /// the object moves what it keeps (see [`SOLIDS`]).
    pub(crate) fn with_solids_mapped(&self, f: &dyn Fn(&Body) -> Body) -> Self {
        let inputs = self
            .inputs
            .iter()
            .map(|input| match input {
                LoftInput::Solid { role, body } => LoftInput::Solid {
                    role: *role,
                    body: f(body),
                },
                other => other.clone(),
            })
            .collect();
        Self {
            inputs,
            ..self.clone()
        }
    }

    pub(crate) fn new<T: Serialize>(maker: &str, options: &T, inputs: Vec<LoftInput>) -> Self {
        Self {
            maker: maker.to_string(),
            version: VERSION,
            options: serde_json::to_value(options).unwrap_or_default(),
            inputs,
        }
    }

    /// The maker's name.
    #[must_use]
    pub fn maker(&self) -> &str {
        &self.maker
    }

    /// The version of the record.
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The objects it is made from, in order.
    #[must_use]
    pub fn inputs(&self) -> &[LoftInput] {
        &self.inputs
    }

    /// Whether it is a loft.
    #[must_use]
    pub fn is_loft(&self) -> bool {
        self.maker == LOFT
    }

    /// Whether this build knows its maker and can read its version, so it can be made and
    /// followed. Any other record is kept as it is.
    #[must_use]
    pub fn is_known(&self) -> bool {
        matches!(
            self.maker.as_str(),
            MIRROR
                | OFFSET
                | MESH_OF
                | LOFT
                | REVOLVE
                | SWEEP1
                | EXTRUDE
                | SWEEP2
                | PLANAR
                | NETWORK
                | PATCH
                | HATCH
        ) && self.version <= VERSION
    }

    pub(crate) fn options_as<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_value(self.options.clone()).ok()
    }

    /// The same recipe with other inputs, for a loft; other recipes are unchanged.
    pub(crate) fn with_inputs(&self, inputs: Vec<LoftInput>) -> Self {
        if self.is_memory() {
            Self {
                inputs,
                ..self.clone()
            }
        } else {
            self.clone()
        }
    }

    /// Whether it can be made from `source`'s kind of shape: a curve for a mirror, offset or
    /// loft, a surface or solid for a mesh.
    fn takes(&self, source: &Shape) -> bool {
        if !self.is_known() {
            return false;
        }
        match self.maker.as_str() {
            MIRROR | OFFSET => source.curve().is_some(),
            REVOLVE => source
                .curve()
                .is_some_and(|c| !matches!(c, Curve::Point { .. })),
            LOFT | SWEEP1 | EXTRUDE | SWEEP2 | PLANAR | NETWORK | PATCH | HATCH => source
                .curve()
                .is_some_and(|c| !matches!(c, Curve::Point { .. })),
            _ => source.body().is_some(),
        }
    }

    /// The object made from its sources, in order, if it can be made.
    pub(crate) fn make(&self, inputs: &[&Shape]) -> Option<Shape> {
        if !self.is_known() {
            return None;
        }
        if matches!(
            self.maker.as_str(),
            LOFT | SWEEP1 | EXTRUDE | REVOLVE | SWEEP2 | PLANAR | NETWORK | HATCH
        ) {
            return self.make_from_curves(inputs);
        }
        if self.maker == PATCH {
            return self.make_patch_from(inputs);
        }
        let source = inputs.first()?;
        match self.maker.as_str() {
            MIRROR => {
                let options: MirrorOptions = self.options_as()?;
                Some(Shape::Curve(source.curve()?.mapped(&options.change)))
            }
            OFFSET => {
                let o: OffsetOptions = self.options_as()?;
                let curve = source.curve()?;
                if o.loose {
                    return curve
                        .offset_loose(o.normal, o.distance, o.side)
                        .ok()
                        .map(Shape::Curve);
                }
                let copy = curve
                    .offset_pieces(o.normal, o.distance, o.side, o.corner)
                    .ok()?
                    .into_iter()
                    .nth(o.piece)?;
                let copy = if o.trim {
                    copy.without_loops().ok()?
                } else {
                    copy
                };
                Some(Shape::Curve(copy))
            }
            MESH_OF => {
                let options: MeshOptions = self.options_as()?;
                let body = source.body()?;
                let (low, high) = body.bounds().ok()?;
                let size = (0..3)
                    .map(|k| (high[k] - low[k]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                let (chord, angle) = curva_mesh::density_tolerances(options.density, size);
                let made = body.mesh_with(chord, Some(angle)).ok()?;
                Some(Shape::Mesh(curva_mesh::Mesh::from_body_mesh(&made)))
            }
            _ => None,
        }
    }
    /// The surface or solid made from curves: a loft, a sweep, an extrusion or a revolve.
    fn make_from_curves(&self, inputs: &[&Shape]) -> Option<Shape> {
        let source = inputs.first()?;
        match self.maker.as_str() {
            LOFT => {
                let curves = curves_in(inputs)?;
                let body = curva_kernel::Body::lofted(&curves, false).ok()?;
                Some(Shape::Body(body))
            }
            EXTRUDE => {
                let o: ExtrudeOptions = self.options_as()?;
                let curves = curves_in(inputs)?;
                Some(Shape::Body(o.body(&curves).ok()?))
            }
            NETWORK => {
                let curves = curves_in(inputs)?;
                let (us, vs) = network_families(&curves)?;
                Some(Shape::Body(Body::from_network(&us, &vs).ok()?.0))
            }
            PLANAR => {
                let curves = curves_in(inputs)?;
                Some(Shape::Body(Body::planar(&curves).ok()?))
            }
            HATCH => Some(hatch::made(curves_in(inputs)?, &self.options_as()?)),
            SWEEP2 => {
                let curves = curves_in(inputs)?;
                let (rail_a, rest) = curves.split_first()?;
                let (rail_b, sections) = rest.split_first()?;
                Some(Shape::Body(
                    Body::swept_along_rails(rail_a, rail_b, sections).ok()?,
                ))
            }
            SWEEP1 => {
                let o: SweepOptions = self.options_as()?;
                let curves = curves_in(inputs)?;
                let (rail, sections) = curves.split_first()?;
                let body =
                    Body::swept_along_options(sections, rail, o.closed, o.global_shape_blending);
                Some(Shape::Body(body.ok()?))
            }
            REVOLVE => {
                let o: RevolveOptions = self.options_as()?;
                let curve = source.curve()?;
                if matches!(curve, Curve::Point { .. }) {
                    return None;
                }
                let axis = sub(o.end, o.start);
                let turned = match unit(axis) {
                    Some(a) if o.start_angle != 0.0 => curve.mapped(&Similarity::rotation(
                        o.start,
                        a,
                        o.start_angle.to_radians(),
                    )),
                    _ => curve.clone(),
                };
                let cap = o.degrees < FULL_TURN_DEGREES && curve.is_closed().unwrap_or(false);
                let body =
                    Body::revolved(&[turned], o.start, axis, o.degrees.to_radians(), cap).ok()?;
                Some(Shape::Body(body))
            }
            _ => None,
        }
    }
}

impl Document {
    /// Whether new results should remember how they were made.
    #[must_use]
    pub fn recording_history(&self) -> bool {
        self.recording_history
    }

    /// Turns history recording on or off.
    pub fn set_recording_history(&mut self, on: bool) {
        self.recording_history = on;
    }

    /// Makes an object remember how it was made, if recording is on.
    /// Keeps `recipe`, a solids record, for wall `id`, and marks the wall as changed so that it is
    /// built again with its solids. The count of solids is set as a value, as any changed value is.
    pub fn set_solids(&mut self, id: u64, recipe: Recipe) {
        let count = recipe.inputs().len();
        self.record_recipe(id, recipe);
        self.edit_opo(id, |o| {
            o.values
                .insert("solids".to_owned(), serde_json::Value::from(count));
        });
    }

    /// Records the recipe an object was made by, so a later change can make it again.
    pub fn record_recipe(&mut self, id: u64, recipe: Recipe) {
        if !self.recording_history {
            return;
        }
        let Some(kept) = self.inputs_now(&recipe) else {
            return;
        };
        if let Some(object) = self.state.object_mut(id) {
            std::sync::Arc::make_mut(object).recipe = Some(recipe);
            let result = std::sync::Arc::downgrade(object);
            self.history_made.insert(
                id,
                Made {
                    inputs: kept,
                    result,
                },
            );
        }
    }

    /// The objects a recipe's linked inputs are now: one entry per input, `None` for a copied
    /// curve. `None` if a linked input is missing.
    fn inputs_now(&self, recipe: &Recipe) -> Option<Vec<Option<std::sync::Arc<crate::Object>>>> {
        recipe
            .inputs()
            .iter()
            .map(|input| match input {
                LoftInput::Linked(id) => self
                    .state
                    .objects
                    .iter()
                    .find(|o| o.id == *id)
                    .cloned()
                    .map(Some),
                LoftInput::Copied(_) | LoftInput::Solid { .. } => Some(None),
            })
            .collect()
    }

    /// Gives the copies of lofts their memory (#loft memory). A loft copied with its curves is
    /// linked to the copies; one copied alone keeps its own copies of the curves, transformed
    /// like the copy, and so is independent of the original.
    pub(crate) fn copy_memory(
        &mut self,
        originals: &[u64],
        copies: &[u64],
        change: &dyn Fn(&Shape) -> Shape,
    ) {
        for (&original, &copy) in originals.iter().zip(copies) {
            let Some(recipe) = self
                .state
                .objects
                .iter()
                .find(|o| o.id == original)
                .and_then(|o| o.recipe.clone())
                .filter(Recipe::is_memory)
            else {
                continue;
            };
            let inputs: Vec<LoftInput> = recipe
                .inputs()
                .iter()
                .map(|input| match input {
                    LoftInput::Linked(id) => match originals.iter().position(|o| o == id) {
                        Some(k) => LoftInput::Linked(copies[k]),
                        None => self
                            .state
                            .objects
                            .iter()
                            .find(|o| o.id == *id)
                            .and_then(|o| change(&o.shape).curve().cloned())
                            .map_or_else(|| input.clone(), LoftInput::Copied),
                    },
                    LoftInput::Solid { role, body } => change(&Shape::Body(body.clone()))
                        .body()
                        .cloned()
                        .map_or_else(
                            || input.clone(),
                            |body| LoftInput::Solid { role: *role, body },
                        ),
                    LoftInput::Copied(curve) => change(&Shape::Curve(curve.clone()))
                        .curve()
                        .cloned()
                        .map_or_else(|| input.clone(), LoftInput::Copied),
                })
                .collect();
            let recipe = recipe.with_inputs(inputs);
            let Some(kept) = self.inputs_now(&recipe) else {
                continue;
            };
            if let Some(object) = self.state.objects.iter_mut().find(|o| o.id == copy) {
                std::sync::Arc::make_mut(object).recipe = Some(recipe);
                let result = std::sync::Arc::downgrade(object);
                self.history_made.insert(
                    copy,
                    Made {
                        inputs: kept,
                        result,
                    },
                );
            }
        }
    }

    /// The memory a copy of object `id` takes, when it is a loft: its curves as its own copies,
    /// so the copy is independent of the original (#loft memory).
    #[must_use]
    pub fn copy_memory_of(&self, id: u64) -> Option<Recipe> {
        let recipe = self.recipe_of(id).filter(Recipe::is_memory)?;
        let inputs = recipe
            .inputs()
            .iter()
            .map(|input| match input {
                LoftInput::Linked(source) => self
                    .state
                    .objects
                    .iter()
                    .find(|o| o.id == *source)
                    .and_then(|o| o.shape.curve().cloned())
                    .map(LoftInput::Copied),
                LoftInput::Copied(curve) => Some(LoftInput::Copied(curve.clone())),
                LoftInput::Solid { .. } => Some(input.clone()),
            })
            .collect::<Option<Vec<_>>>()?;
        Some(recipe.with_inputs(inputs))
    }

    /// Adds a shape that takes the memory a copy took from [`Self::copy_memory_of`] (#loft memory).
    pub fn add_shape_with_memory(
        &mut self,
        shape: Shape,
        layer: Option<u64>,
        memory: Option<Recipe>,
    ) -> u64 {
        let id = self.add_shape_on(shape, layer);
        if let Some(recipe) = memory
            && let Some(kept) = self.inputs_now(&recipe)
            && let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id)
        {
            std::sync::Arc::make_mut(object).recipe = Some(recipe);
            let result = std::sync::Arc::downgrade(object);
            self.history_made.insert(
                id,
                Made {
                    inputs: kept,
                    result,
                },
            );
        }
        id
    }

    /// What object `id` is made from, if it remembers: the ids of its curves that are still
    /// objects, and how many of its curves are kept copies in the record (#loft memory).
    #[must_use]
    pub fn made_from_of(&self, id: u64) -> Option<(Vec<u64>, usize)> {
        let recipe = self.recipe_of(id)?;
        let mut linked = Vec::new();
        let mut copies = 0;
        for input in recipe.inputs() {
            match input {
                LoftInput::Linked(source) => linked.push(*source),
                LoftInput::Copied(_) => copies += 1,
                LoftInput::Solid { .. } => {}
            }
        }
        Some((linked, copies))
    }

    /// The recipe an object remembers, if any.
    #[must_use]
    pub fn recipe_of(&self, id: u64) -> Option<Recipe> {
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.recipe.clone())
    }

    /// Remakes every object whose source has changed, then moves dimensions tied to objects that
    /// changed (`tie`). An object whose source has gone forgets its recipe and stays as it is. A
    /// source that can no longer give a result leaves the object as it was. Objects are in order
    /// of making, so a chain of recipes updates in one pass.
    /// Doors and windows then follow their walls, and OPO objects out of date are rebuilt
    /// (`opo`).
    pub fn refresh_history(&mut self) {
        self.refresh_curve_history();
        self.refresh_live();
        self.refresh_opo();
        self.refresh_ties();
    }

    /// Keeps the inputs of every remembered object as they are now, for a model that was just
    /// read from a file, so that opening it remakes nothing (#912, #loft memory).
    pub(crate) fn remember_inputs(&mut self) {
        self.history_made.clear();
        let by_id: std::collections::HashMap<u64, std::sync::Arc<crate::Object>> = self
            .state
            .objects
            .iter()
            .map(|o| (o.id, std::sync::Arc::clone(o)))
            .collect();
        for index in 0..self.state.objects.len() {
            let object = &self.state.objects[index];
            let Some(recipe) = &object.recipe else {
                continue;
            };
            let kept: Option<Vec<_>> = recipe
                .inputs()
                .iter()
                .map(|input| match input {
                    LoftInput::Linked(id) => by_id.get(id).cloned().map(Some),
                    LoftInput::Copied(_) | LoftInput::Solid { .. } => Some(None),
                })
                .collect();
            if let Some(kept) = kept {
                let result = std::sync::Arc::downgrade(object);
                self.history_made.insert(
                    object.id,
                    Made {
                        inputs: kept,
                        result,
                    },
                );
            }
        }
    }

    /// Remakes the objects made with History from their inputs, but only those whose inputs
    /// changed since they were last made (#912). An input is unchanged while it is the same
    /// allocation as the one kept when the object was made: a weak reference to the made object
    /// makes any later change to it a new allocation too. A loft whose curve was deleted keeps a
    /// copy of that curve, taken from the last shape it was made from (#loft memory); any other
    /// object whose source is gone forgets its recipe.
    fn refresh_curve_history(&mut self) {
        self.history_made
            .retain(|_, made| made.result.strong_count() > 0);
        for index in 0..self.state.objects.len() {
            self.refresh_object(index);
        }
    }

    /// Remakes the object at `index` if one of its inputs changed (see [`Self::refresh_curve_history`]).
    fn refresh_object(&mut self, index: usize) {
        let Some(recipe) = self.state.objects[index].recipe.clone() else {
            return;
        };
        let id = self.state.objects[index].id;
        let previous = self.history_made.get(&id).cloned();
        let kept = previous
            .as_ref()
            .map(|made| made.inputs.clone())
            .unwrap_or_default();
        let Some((inputs, held, converted)) = resolve_inputs(&self.state, &recipe, &kept) else {
            // The recipe stays, so the object can be remade once its inputs come back (#913).
            self.history_made.remove(&id);
            self.set_out_of_date(index, Some(OutOfDate::InputMissing));
            return;
        };
        let result = std::sync::Arc::downgrade(&self.state.objects[index]);
        let unchanged = previous
            .is_some_and(|made| made.result.ptr_eq(&result) && same_inputs(&made.inputs, &held));
        if unchanged {
            if converted {
                std::sync::Arc::make_mut(&mut self.state.objects[index]).recipe =
                    Some(recipe.with_inputs(inputs));
            }
            self.history_made.insert(
                id,
                Made {
                    inputs: held,
                    result,
                },
            );
            return;
        }
        let made_recipe = recipe.with_inputs(inputs);
        let made = input_shapes(&made_recipe, &held).and_then(|shapes| {
            let refs: Vec<&Shape> = shapes.iter().collect();
            made_recipe.make(&refs)
        });
        // A failed remake keeps the old shape, but the object says so rather than passing for current.
        let remade = made.is_some();
        let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
        if let Some(shape) = made {
            object.shape = shape;
        }
        if converted {
            object.recipe = Some(made_recipe);
        }
        let reason = (!remade).then_some(OutOfDate::CannotRemake);
        self.set_out_of_date(index, reason);
        let result = std::sync::Arc::downgrade(&self.state.objects[index]);
        self.history_made.insert(
            id,
            Made {
                inputs: held,
                result,
            },
        );
    }
}

/// Where a remembered object's inputs were as it was last made, and the object it made (#912).
#[derive(Clone, Debug)]
pub(crate) struct Made {
    /// The linked input objects as they were; `None` for a copied curve.
    pub(crate) inputs: Vec<Option<std::sync::Arc<crate::Object>>>,
    /// The object made, weakly: a later change to it is a new allocation.
    pub(crate) result: std::sync::Weak<crate::Object>,
}

/// The inputs a recipe was resolved to, the objects they are now, and whether a curve was kept.
type Resolved = (
    Vec<LoftInput>,
    Vec<Option<std::sync::Arc<crate::Object>>>,
    bool,
);

/// The inputs of a recipe as they are now: the linked objects still in the model (`held`), and
/// for a deleted loft curve, the copy kept from the last shape it was made from (`converted`).
/// `None` when a linked input is gone and cannot be kept.
pub(crate) fn resolve_inputs(
    state: &crate::State,
    recipe: &Recipe,
    kept: &[Option<std::sync::Arc<crate::Object>>],
) -> Option<Resolved> {
    let mut inputs = recipe.inputs().to_vec();
    let mut held = Vec::with_capacity(inputs.len());
    let mut converted = false;
    for (k, input) in inputs.iter_mut().enumerate() {
        let LoftInput::Linked(source) = input else {
            held.push(None);
            continue;
        };
        let found = state
            .objects
            .iter()
            .find(|o| o.id == *source)
            .filter(|o| recipe.takes(&o.shape))
            .cloned();
        if found.is_some() {
            held.push(found);
            continue;
        }
        let curve = kept
            .get(k)
            .cloned()
            .flatten()
            .and_then(|o| o.shape.curve().cloned());
        match curve {
            Some(curve) if recipe.is_loft() => {
                *input = LoftInput::Copied(curve);
                converted = true;
                held.push(None);
            }
            _ => return None,
        }
    }
    Some((inputs, held, converted))
}

/// Whether every linked input is the allocation kept when the object was made (a copied curve
/// never changes).
fn same_inputs(
    kept: &[Option<std::sync::Arc<crate::Object>>],
    held: &[Option<std::sync::Arc<crate::Object>>],
) -> bool {
    kept.len() == held.len()
        && held.iter().zip(kept).all(|(new, old)| match (new, old) {
            (Some(new), Some(old)) => std::sync::Arc::ptr_eq(new, old),
            (None, _) => true,
            (Some(_), None) => false,
        })
}

/// The shapes a recipe is made from: the held objects' shapes, and the copies of deleted curves.
pub(crate) fn input_shapes(
    recipe: &Recipe,
    held: &[Option<std::sync::Arc<crate::Object>>],
) -> Option<Vec<Shape>> {
    recipe
        .inputs()
        .iter()
        .zip(held)
        .map(|(input, object)| match (input, object) {
            (_, Some(object)) => Some(object.shape.clone()),
            (LoftInput::Copied(curve), None) => Some(Shape::Curve(curve.clone())),
            // A kept solid is its own body: no object holds it.
            (LoftInput::Solid { body, .. }, None) => Some(Shape::Body(body.clone())),
            (LoftInput::Linked(_), None) => None,
        })
        .collect()
}

#[cfg(test)]
mod record_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_record_of_an_unknown_maker_is_kept_as_it_was_written() {
        let written = json!({
            "maker": "gear",
            "version": 1,
            "options": {"teeth": 12, "module": 2.5, "later": [1, 2]},
            "inputs": [{"Linked": 4}]
        });
        let read: Recipe = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(read.maker(), "gear");
        assert!(!read.is_known());
        assert_eq!(serde_json::to_value(&read).unwrap(), written);
    }

    #[test]
    fn an_unknown_record_is_never_made_or_followed() {
        let gear = Recipe::new("gear", &json!({"teeth": 12}), vec![LoftInput::Linked(4)]);
        let circle = Shape::Curve(Curve::circle([0.0; 3], 1.0).unwrap());
        assert!(!gear.takes(&circle));
        assert!(gear.make(&[&circle]).is_none());
    }

    #[test]
    fn a_record_of_a_later_version_is_kept_and_not_made() {
        let mut loft = Recipe::loft(vec![LoftInput::Linked(1), LoftInput::Linked(2)]);
        loft.version = VERSION + 1;
        assert!(!loft.is_known());
        let circle = Shape::Curve(Curve::circle([0.0; 3], 1.0).unwrap());
        assert!(loft.make(&[&circle, &circle]).is_none());
    }

    #[test]
    fn a_loft_record_reads_back_as_it_was_written() {
        let loft = Recipe::loft(vec![LoftInput::Linked(4)]);
        let json = serde_json::to_value(&loft).unwrap();
        let back: Recipe = serde_json::from_value(json).unwrap();
        assert_eq!(back, loft);
        assert!(back.is_loft() && back.is_known());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::{Body, Curve};

    const X: Point = [1.0, 0.0, 0.0];

    fn line() -> Curve {
        Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap()
    }

    fn mirror() -> Similarity {
        Similarity::mirror([0.0; 3], X)
    }

    /// A line and its mirror image, with history on.
    fn with_child() -> (Document, u64, u64) {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let source = doc.add(line());
        let child = doc.copy_transformed(&[source], &mirror())[0];
        doc.record_recipe(child, Recipe::mirror(source, mirror()));
        (doc, source, child)
    }

    fn start_of(doc: &Document, id: u64) -> Point {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.curve().unwrap().sample().unwrap()[0]
    }

    #[test]
    fn a_child_follows_its_source() {
        let (mut doc, source, child) = with_child();
        doc.translate(&[source], [3.0, 1.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, child), [-4.0, 1.0, 0.0]);
    }

    /// Each object as it is now, held weakly so that a change to it shows as a new allocation.
    fn snapshot(doc: &Document) -> Vec<std::sync::Weak<crate::Object>> {
        doc.state()
            .objects
            .iter()
            .map(std::sync::Arc::downgrade)
            .collect()
    }

    /// How many objects are not the allocation the snapshot holds for them.
    fn replaced(doc: &Document, before: &[std::sync::Weak<crate::Object>]) -> usize {
        doc.state()
            .objects
            .iter()
            .zip(before)
            .filter(|(now, was)| !was.ptr_eq(&std::sync::Arc::downgrade(now)))
            .count()
    }

    #[test]
    fn a_refresh_remakes_only_what_changed() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let mut sources = Vec::new();
        for i in 0..20 {
            let x = f64::from(i) * 3.0;
            let source = doc.add(Curve::line([x, 0.0, 0.0], [x + 1.0, 0.0, 0.0]).unwrap());
            let child = doc.copy_transformed(&[source], &mirror())[0];
            doc.record_recipe(child, Recipe::mirror(source, mirror()));
            sources.push(source);
        }
        doc.refresh_history();
        let before = snapshot(&doc);
        doc.refresh_history();
        assert_eq!(
            replaced(&doc, &before),
            0,
            "nothing changed, so nothing is remade"
        );

        // Moving one source changes it and the one mirror image that follows it, and no other.
        let before = snapshot(&doc);
        doc.translate(&[sources[7]], [0.0, 2.0, 0.0]);
        doc.refresh_history();
        assert_eq!(replaced(&doc, &before), 2);
    }

    #[test]
    fn nothing_is_remembered_with_recording_off() {
        let mut doc = Document::default();
        let source = doc.add(line());
        let child = doc.copy_transformed(&[source], &mirror())[0];
        doc.record_recipe(child, Recipe::mirror(source, mirror()));
        assert_eq!(doc.recipe_of(child), None);
    }

    #[test]
    fn deleting_the_source_leaves_the_child_and_keeps_its_recipe_marked_out_of_date() {
        let (mut doc, source, child) = with_child();
        doc.remove(&[source]);
        doc.refresh_history();
        assert!(doc.recipe_of(child).is_some(), "the recipe is kept (#913)");
        assert_eq!(start_of(&doc, child), [-1.0, 0.0, 0.0]);
    }

    #[test]
    fn undoing_the_deletion_of_a_source_links_the_child_to_it_again() {
        let (mut doc, source, child) = with_child();
        let before = doc.state().clone();
        doc.remove(&[source]);
        doc.record_change(before);
        doc.refresh_history();
        assert!(doc.recipe_of(child).is_some());
        assert!(doc.undo());
        assert!(doc.recipe_of(child).is_some());
        doc.translate(&[source], [3.0, 1.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, child), [-4.0, 1.0, 0.0]);
    }

    #[test]
    fn editing_the_child_breaks_its_history() {
        let (mut doc, source, child) = with_child();
        doc.translate(&[child], [0.0, 5.0, 0.0]);
        assert_eq!(doc.recipe_of(child), None);
        doc.translate(&[source], [9.0, 0.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, child), [-1.0, 5.0, 0.0]);
    }

    #[test]
    fn moving_source_and_child_together_keeps_the_child_where_it_was_moved() {
        let (mut doc, source, child) = with_child();
        let both = [source, child];
        doc.translate(&both, [0.0, 5.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, source), [1.0, 5.0, 0.0]);
        assert_eq!(start_of(&doc, child), [-1.0, 5.0, 0.0]);
    }

    #[test]
    fn a_chain_of_children_updates_in_one_pass() {
        let (mut doc, source, child) = with_child();
        let shift = Similarity::mirror([10.0, 0.0, 0.0], X);
        let grandchild = doc.copy_transformed(&[child], &shift)[0];
        doc.record_recipe(grandchild, Recipe::mirror(child, shift));
        doc.translate(&[source], [1.0, 0.0, 0.0]);
        doc.refresh_history();
        assert_eq!(start_of(&doc, grandchild), [22.0, 0.0, 0.0]);
    }

    #[test]
    fn recipes_are_kept_in_files() {
        let (doc, _, child) = with_child();
        let text = serde_json::to_string(doc.state()).unwrap();
        let back: crate::State = serde_json::from_str(&text).unwrap();
        assert_eq!(&back, doc.state());
        assert!(
            back.objects
                .iter()
                .any(|o| o.id == child && o.recipe.is_some())
        );
    }

    #[test]
    fn a_mesh_made_with_history_follows_its_solid() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let source = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        let recipe = Recipe::mesh_of(source, 0.5);
        let made = recipe
            .make(&[&doc.state().objects[0].shape.clone()])
            .unwrap();
        let mesh = doc.add_shape(made);
        doc.record_recipe(mesh, recipe);
        let bounds = |doc: &Document| {
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == mesh)
                .and_then(|o| o.shape.mesh())
                .and_then(curva_mesh::Mesh::bounds)
                .unwrap()
        };
        assert_eq!(bounds(&doc), ([0.0; 3], [10.0, 10.0, 10.0]));
        // The solid grows; the mesh follows it.
        doc.replace_shape(
            source,
            Shape::Body(Body::cuboid([0.0; 3], [20.0, 10.0, 5.0]).unwrap()),
        );
        doc.refresh_history();
        assert_eq!(bounds(&doc), ([0.0; 3], [20.0, 10.0, 5.0]));
        assert!(doc.recipe_of(mesh).is_some());
        // A curve in the solid's place cannot be meshed: the mesh keeps its recipe, out of date.
        doc.replace_shape(source, Shape::Curve(line()));
        doc.refresh_history();
        assert!(doc.recipe_of(mesh).is_some());
        assert_eq!(bounds(&doc), ([0.0; 3], [20.0, 10.0, 5.0]));
    }

    fn shape_of(doc: &Document, id: u64) -> Shape {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
            .clone()
    }

    /// Two circles and a loft through them, remembered, with history on.
    fn with_loft() -> (Document, u64, u64, u64) {
        use curva_kernel::Body;
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap());
        let body = Body::lofted(
            &[
                Curve::circle([0.0; 3], 2.0).unwrap(),
                Curve::circle([0.0, 0.0, 3.0], 2.0).unwrap(),
            ],
            false,
        )
        .unwrap();
        let loft = doc.add_shape(Shape::Body(body));
        doc.record_recipe(
            loft,
            Recipe::loft(vec![LoftInput::Linked(a), LoftInput::Linked(b)]),
        );
        doc.refresh_history();
        (doc, a, b, loft)
    }

    fn area_of(doc: &Document, id: u64) -> f64 {
        shape_of(doc, id).body().unwrap().area().unwrap()
    }

    #[test]
    fn deleting_a_loft_curve_keeps_a_copy_and_the_loft_still_follows_the_rest() {
        let (mut doc, a, b, loft) = with_loft();
        let before = area_of(&doc, loft);
        doc.remove(&[b]);
        doc.refresh_history();
        assert!(doc.recipe_of(loft).is_some(), "the loft keeps its memory");
        assert!(matches!(
            doc.recipe_of(loft),
            Some(r) if r.is_loft() && { let inputs = r.inputs(); matches!(inputs[1], LoftInput::Copied(_)) }
        ));
        assert_eq!(
            area_of(&doc, loft),
            before,
            "deleting nothing changes the loft"
        );
        doc.replace(a, Curve::circle([0.0; 3], 4.0).unwrap());
        let before = snapshot(&doc);
        doc.refresh_history();
        assert_eq!(
            replaced(&doc, &before),
            1,
            "the loft remakes from its copy and the remaining curve"
        );
    }

    #[test]
    fn a_loft_copied_with_its_curves_is_linked_to_the_copies() {
        let (mut doc, a, b, loft) = with_loft();
        let copies = doc.copy_transformed(&[a, b, loft], &mirror());
        let (a2, b2, loft2) = (copies[0], copies[1], copies[2]);
        assert!(matches!(
            doc.recipe_of(loft2),
            Some(r) if r.is_loft() && { let inputs = r.inputs(); inputs == vec![LoftInput::Linked(a2), LoftInput::Linked(b2)] }
        ));
        let original = area_of(&doc, loft);
        doc.replace(b2, Curve::circle([0.0, 0.0, 3.0], 5.0).unwrap());
        doc.refresh_history();
        assert_eq!(
            area_of(&doc, loft),
            original,
            "editing the copy's curve leaves the original"
        );
        assert_ne!(area_of(&doc, loft2), original, "and changes the copy");
    }

    #[test]
    fn a_loft_copied_alone_owns_its_curves() {
        let (mut doc, a, _, loft) = with_loft();
        let copy = doc.copy_transformed(&[loft], &mirror())[0];
        assert!(matches!(
            doc.recipe_of(copy),
            Some(r) if r.is_loft() && { let inputs = r.inputs(); inputs.iter().all(|i| matches!(i, LoftInput::Copied(_))) }
        ));
        let before = area_of(&doc, copy);
        doc.replace(a, Curve::circle([0.0; 3], 6.0).unwrap());
        doc.refresh_history();
        assert_eq!(
            area_of(&doc, copy),
            before,
            "editing the original's curve leaves the copy"
        );
    }

    #[test]
    fn a_loft_pasted_owns_its_curves() {
        let (mut doc, a, _, loft) = with_loft();
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == loft)
            .unwrap()
            .shape
            .clone();
        let memory = doc.copy_memory_of(loft);
        let pasted = doc.add_shape_with_memory(shape, None, memory);
        assert!(matches!(
            doc.recipe_of(pasted),
            Some(r) if r.is_loft() && { let inputs = r.inputs(); inputs.iter().all(|i| matches!(i, LoftInput::Copied(_))) }
        ));
        let before = area_of(&doc, pasted);
        doc.replace(a, Curve::circle([0.0; 3], 6.0).unwrap());
        doc.refresh_history();
        assert_eq!(
            area_of(&doc, pasted),
            before,
            "the paste does not follow the original"
        );
    }
    #[test]
    fn a_missing_input_keeps_the_recipe_and_marks_the_object_out_of_date() {
        let (mut doc, source, child) = with_child();
        let before = doc.state().clone();
        doc.remove(&[source]);
        doc.record_change(before);
        doc.refresh_history();
        let object = doc.state().objects.iter().find(|o| o.id == child).unwrap();
        assert!(object.recipe.is_some(), "the recipe is kept");
        assert_eq!(object.out_of_date, Some(OutOfDate::InputMissing));
        assert_eq!(
            doc.take_out_of_date(),
            vec![(child, OutOfDate::InputMissing)]
        );
        assert!(doc.take_out_of_date().is_empty(), "reported once");
        // Undo brings the input back: the object is remade and current again.
        doc.undo();
        doc.refresh_history();
        let object = doc.state().objects.iter().find(|o| o.id == child).unwrap();
        assert_eq!(object.out_of_date, None);
        assert!(object.recipe.is_some());
    }

    #[test]
    fn a_recipe_that_cannot_make_keeps_its_recipe_and_is_marked() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(line());
        let loft = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.record_recipe(loft, Recipe::loft(vec![LoftInput::Linked(a)]));
        // A change to the input makes the object remake, and a loft of one curve cannot be made.
        doc.replace_shape(a, Shape::Curve(Curve::circle([0.0; 3], 2.0).unwrap()));
        doc.refresh_history();
        let object = doc.state().objects.iter().find(|o| o.id == loft).unwrap();
        assert!(object.recipe.is_some(), "the recipe is kept");
        assert_eq!(object.out_of_date, Some(OutOfDate::CannotRemake));
        assert_eq!(
            doc.take_out_of_date(),
            vec![(loft, OutOfDate::CannotRemake)]
        );
    }
}

#[cfg(test)]
mod revolve_tests {
    use super::*;
    use crate::Document;

    #[test]
    fn a_revolve_follows_its_curve_when_the_curve_moves() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let source = doc.add(Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap());
        let options = RevolveOptions {
            start: [0.0; 3],
            end: [0.0, 0.0, 1.0],
            start_angle: 0.0,
            degrees: 360.0,
        };
        let recipe = Recipe::revolve(source, &options);
        let shape = doc.state().objects[0].shape.clone();
        let made = recipe.make(&[&shape]).unwrap();
        let solid = doc.add_shape(made);
        doc.record_recipe(solid, recipe);
        doc.translate(&[source], [0.0, 0.0, 3.0]);
        doc.refresh_history();
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == solid)
            .unwrap()
            .shape
            .clone();
        let (low, _) = shape.body().unwrap().bounds().unwrap();
        assert!(
            (low[2] - 3.0).abs() < 1e-6,
            "the surface moved with its curve: {low:?}"
        );
    }

    #[test]
    fn a_revolve_of_a_point_curve_is_not_made() {
        let recipe = Recipe::revolve(
            1,
            &RevolveOptions {
                start: [0.0; 3],
                end: [0.0, 0.0, 1.0],
                start_angle: 0.0,
                degrees: 360.0,
            },
        );
        let point = Shape::Curve(Curve::Point {
            at: [1.0, 0.0, 0.0],
        });
        assert!(!recipe.takes(&point));
        assert!(recipe.make(&[&point]).is_none());
    }
}

#[cfg(test)]
mod sweep_tests {
    use super::*;
    use crate::Document;

    #[test]
    fn a_sweep_follows_its_rail_and_sections_when_they_move() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let rail = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap());
        let section = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let options = SweepOptions {
            closed: false,
            global_shape_blending: false,
        };
        let recipe = Recipe::sweep1(&[rail, section], &options);
        let shapes: Vec<Shape> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.shape.clone())
            .collect();
        let refs: Vec<&Shape> = shapes.iter().collect();
        let made = recipe.make(&refs).unwrap();
        let solid = doc.add_shape(made);
        doc.record_recipe(solid, recipe);
        doc.translate(&[section], [5.0, 0.0, 0.0]);
        doc.refresh_history();
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == solid)
            .unwrap()
            .shape
            .clone();
        let (low, high) = shape.body().unwrap().bounds().unwrap();
        assert!(
            high[0] > 5.5,
            "the sweep took the moved section: {low:?} {high:?}"
        );
    }

    #[test]
    fn a_sweep_needs_a_rail_and_a_section_to_be_made() {
        let recipe = Recipe::sweep1(&[1], &SweepOptions::default());
        let curve = Shape::Curve(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        assert!(recipe.make(&[&curve]).is_none());
    }
}

#[cfg(test)]
mod extrude_tests {
    use super::*;
    use crate::Document;

    fn square() -> Curve {
        Curve::polyline(
            vec![
                [0.0; 3],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
            ],
            true,
        )
        .unwrap()
    }

    fn options(distance: f64) -> ExtrudeOptions {
        ExtrudeOptions {
            solid: true,
            both_sides: false,
            delete_input: false,
            distance,
            direction: [0.0, 0.0, 1.0],
        }
    }

    #[test]
    fn a_typed_extrusion_height_remakes_it_from_its_record() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let curve = doc.add(square());
        let recipe = Recipe::extrude(&[curve], &options(5.0));
        let shape = recipe.make(&[&Shape::Curve(square())]).unwrap();
        let solid = doc.add_shape(shape);
        doc.record_recipe(solid, recipe);
        let (start, end, mm) = doc.extrusion_height_line(solid).unwrap();
        assert!((end[2] - start[2] - 5.0).abs() < 1e-6 && (mm - 5.0).abs() < 1e-6);
        assert!(doc.set_extrude_distance(solid, 9.0));
        let body = doc.state().objects.iter().find(|o| o.id == solid).unwrap();
        let (low, high) = body.shape.body().unwrap().bounds().unwrap();
        assert!((low[2] - 0.0).abs() < 1e-6 && (high[2] - 9.0).abs() < 1e-6);
        assert_eq!(doc.recipe_of(solid).unwrap().extrude_distance(), Some(9.0));
    }

    #[test]
    fn an_extrusion_follows_its_curve_when_it_moves() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let curve = doc.add(square());
        let recipe = Recipe::extrude(&[curve], &options(5.0));
        let shape = recipe.make(&[&Shape::Curve(square())]).unwrap();
        let solid = doc.add_shape(shape);
        doc.record_recipe(solid, recipe);
        doc.translate(&[curve], [0.0, 0.0, 3.0]);
        doc.refresh_history();
        let body = doc.state().objects.iter().find(|o| o.id == solid).unwrap();
        let (low, high) = body.shape.body().unwrap().bounds().unwrap();
        assert!((low[2] - 3.0).abs() < 1e-6 && (high[2] - 8.0).abs() < 1e-6);
    }

    #[test]
    fn both_sides_and_solid_are_read_from_the_record() {
        let mut both = options(2.0);
        both.both_sides = true;
        let recipe = Recipe::extrude(&[1], &both);
        let made = recipe.make(&[&Shape::Curve(square())]).unwrap();
        let body = made.body().unwrap();
        let (low, high) = body.bounds().unwrap();
        assert!((low[2] + 2.0).abs() < 1e-6 && (high[2] - 2.0).abs() < 1e-6);
        assert!(body.is_solid());
    }

    #[test]
    fn an_extrusion_record_with_a_future_version_is_kept_as_it_is() {
        let mut recipe = Recipe::extrude(&[1], &options(2.0));
        recipe.version = VERSION + 1;
        assert!(!recipe.is_known());
        assert!(recipe.make(&[&Shape::Curve(square())]).is_none());
    }
}

#[cfg(test)]
mod sweep2_tests {
    use super::*;
    use crate::Document;

    #[test]
    fn a_two_rail_sweep_follows_a_moved_section() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let rail_a = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap());
        let rail_b = doc.add(Curve::line([4.0, 0.0, 0.0], [4.0, 0.0, 10.0]).unwrap());
        let section = doc.add(Curve::line([0.0; 3], [4.0, 0.0, 0.0]).unwrap());
        let recipe = Recipe::sweep2(&[rail_a, rail_b, section]);
        let shapes: Vec<Shape> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.shape.clone())
            .collect();
        let refs: Vec<&Shape> = shapes.iter().collect();
        let solid = doc.add_shape(recipe.make(&refs).unwrap());
        doc.record_recipe(solid, recipe);
        doc.translate(&[section], [0.0, 0.0, 2.0]);
        doc.refresh_history();
        let shape = doc.state().objects.iter().find(|o| o.id == solid).unwrap();
        let (low, _) = shape.shape.body().unwrap().bounds().unwrap();
        assert!(low[2] > -1e-6 && low[2] < 2.0 + 1e-6, "remade: {low:?}");
    }

    #[test]
    fn a_two_rail_sweep_needs_two_rails_and_a_section() {
        let recipe = Recipe::sweep2(&[1, 2]);
        let line = Shape::Curve(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        assert!(recipe.make(&[&line, &line]).is_none());
    }
}

#[cfg(test)]
mod planar_tests {
    use super::*;
    use crate::Document;

    #[test]
    fn a_planar_surface_follows_its_outline_when_it_moves() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let outline = doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let recipe = Recipe::planar(&[outline]);
        let shapes: Vec<Shape> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.shape.clone())
            .collect();
        let refs: Vec<&Shape> = shapes.iter().collect();
        let surface = doc.add_shape(recipe.make(&refs).unwrap());
        doc.record_recipe(surface, recipe);
        doc.translate(&[outline], [10.0, 0.0, 0.0]);
        doc.refresh_history();
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == surface)
            .unwrap();
        let (low, high) = shape.shape.body().unwrap().bounds().unwrap();
        assert!(low[0] > 7.9 && high[0] > 11.9, "remade: {low:?} {high:?}");
    }
}

#[cfg(test)]
mod network_tests {
    use super::*;
    use crate::Document;

    #[test]
    fn a_network_follows_its_curves_when_they_all_move() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let ids: Vec<u64> = [
            Curve::line([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]).unwrap(),
            Curve::line([0.0, 10.0, 0.0], [10.0, 10.0, 0.0]).unwrap(),
            Curve::line([0.0, 0.0, 0.0], [0.0, 10.0, 0.0]).unwrap(),
            Curve::line([10.0, 0.0, 0.0], [10.0, 10.0, 0.0]).unwrap(),
        ]
        .into_iter()
        .map(|c| doc.add(c))
        .collect();
        let recipe = Recipe::network(&ids);
        let shapes: Vec<Shape> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.shape.clone())
            .collect();
        let refs: Vec<&Shape> = shapes.iter().collect();
        let surface = doc.add_shape(recipe.make(&refs).unwrap());
        doc.record_recipe(surface, recipe);
        doc.translate(&ids, [0.0, 0.0, 4.0]);
        doc.refresh_history();
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == surface)
            .unwrap();
        let (low, _) = shape.shape.body().unwrap().bounds().unwrap();
        assert!(low[2] > 3.5, "the network followed its curves: {low:?}");
    }

    #[test]
    fn a_network_that_no_longer_meets_keeps_its_last_good_result() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let ids: Vec<u64> = [
            Curve::line([0.0, 0.0, 0.0], [10.0, 0.0, 0.0]).unwrap(),
            Curve::line([0.0, 10.0, 0.0], [10.0, 10.0, 0.0]).unwrap(),
            Curve::line([0.0, 0.0, 0.0], [0.0, 10.0, 0.0]).unwrap(),
            Curve::line([10.0, 0.0, 0.0], [10.0, 10.0, 0.0]).unwrap(),
        ]
        .into_iter()
        .map(|c| doc.add(c))
        .collect();
        let recipe = Recipe::network(&ids);
        let shapes: Vec<Shape> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.shape.clone())
            .collect();
        let refs: Vec<&Shape> = shapes.iter().collect();
        let surface = doc.add_shape(recipe.make(&refs).unwrap());
        doc.record_recipe(surface, recipe);
        doc.translate(&[ids[1]], [0.0, 0.0, 4.0]);
        doc.refresh_history();
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == surface)
            .unwrap();
        let (low, high) = shape.shape.body().unwrap().bounds().unwrap();
        assert!(
            high[2] < 1e-6 && low[2] > -1e-6,
            "kept the flat surface: {low:?} {high:?}"
        );
    }
}

#[cfg(test)]
mod solid_memory_tests {
    use super::{LoftInput, Recipe, SolidRole};
    use crate::{Document, Shape};
    use curva_kernel::{Body, Similarity};

    fn cube(x: f64) -> Body {
        Body::cuboid([x, 0.0, 0.0], [2.0, 2.0, 2.0]).unwrap()
    }

    fn with_a_solid_at(body: Body) -> Recipe {
        Recipe::solids(vec![LoftInput::Solid {
            role: SolidRole::Cut,
            body,
        }])
    }

    fn with_a_cut() -> Recipe {
        Recipe::solids(vec![LoftInput::Solid {
            role: SolidRole::Cut,
            body: cube(1.0),
        }])
    }

    #[test]
    fn a_copy_carries_its_solids_with_it() {
        let mut doc = Document::default();
        let original = doc.add_shape_with_memory(Shape::Body(cube(0.0)), None, Some(with_a_cut()));
        let copy = doc.copy(&[original], [10.0, 0.0, 0.0])[0];
        assert_eq!(doc.recipe_of(original), Some(with_a_cut()));
        assert_eq!(doc.recipe_of(copy), Some(with_a_solid_at(cube(1.0).translated([10.0, 0.0, 0.0]))));
    }

    #[test]
    fn a_moved_object_moves_its_solids_and_keeps_its_record() {
        let mut doc = Document::default();
        let id = doc.add_shape_with_memory(Shape::Body(cube(0.0)), None, Some(with_a_cut()));
        doc.translate(&[id], [5.0, 0.0, 0.0]);
        assert_eq!(doc.recipe_of(id), Some(with_a_solid_at(cube(1.0).translated([5.0, 0.0, 0.0]))));
    }

    #[test]
    fn a_mirrored_object_mirrors_its_solids() {
        let mut doc = Document::default();
        let id = doc.add_shape_with_memory(Shape::Body(cube(0.0)), None, Some(with_a_cut()));
        // The plane x = 0: the solid, from x 1 to 3, goes to x -3 to -1.
        doc.transform(&[id], &Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
        let kept = doc.recipe_of(id).expect("the record is kept");
        let LoftInput::Solid { body, .. } = &kept.inputs()[0] else {
            panic!("a solid");
        };
        let (lo, hi) = body.bounds().unwrap();
        assert!((lo[0] + 3.0).abs() < 1e-9 && (hi[0] + 1.0).abs() < 1e-9, "{lo:?} {hi:?}");
    }

    #[test]
    fn undo_takes_the_copy_and_its_solids_away_and_keeps_the_original() {
        let mut doc = Document::default();
        let original = doc.add_shape_with_memory(Shape::Body(cube(0.0)), None, Some(with_a_cut()));
        let before = doc.state().objects.len();
        let copy = doc.copy(&[original], [10.0, 0.0, 0.0])[0];
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), before);
        assert!(doc.recipe_of(copy).is_none());
        assert_eq!(doc.recipe_of(original), Some(with_a_cut()));
    }

    #[test]
    fn the_solids_survive_a_save_as_a_record() {
        let recipe = Recipe::solids(vec![
            LoftInput::Solid {
                role: SolidRole::Added,
                body: cube(0.0),
            },
            LoftInput::Solid {
                role: SolidRole::Cut,
                body: cube(1.0),
            },
        ]);
        let text = serde_json::to_string(&recipe).unwrap();
        let back: Recipe = serde_json::from_str(&text).unwrap();
        assert_eq!(back, recipe);
        assert!(back.is_solids() && back.is_memory() && !back.is_loft());
    }
}
