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

/// The makers this build knows, one variant each. A match on it has no catch-all, so a maker
/// added here must say how its options move with its inputs (see `Recipe::options_after`).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Maker {
    Mirror,
    Offset,
    MeshOf,
    Loft,
    Revolve,
    Sweep1,
    Extrude,
    Sweep2,
    Patch,
    Network,
    Planar,
    Hatch,
}

/// The kind of a maker by its name, or `None` for a name this build does not know.
fn maker_of(name: &str) -> Option<Maker> {
    Some(match name {
        MIRROR => Maker::Mirror,
        OFFSET => Maker::Offset,
        MESH_OF => Maker::MeshOf,
        LOFT => Maker::Loft,
        REVOLVE => Maker::Revolve,
        SWEEP1 => Maker::Sweep1,
        EXTRUDE => Maker::Extrude,
        SWEEP2 => Maker::Sweep2,
        PATCH => Maker::Patch,
        NETWORK => Maker::Network,
        PLANAR => Maker::Planar,
        HATCH => Maker::Hatch,
        _ => return None,
    })
}

/// The options of a mirror: the mirror it is made with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorOptions {
    /// The mirror.
    pub change: Similarity,
    /// The mirror's plane, as its origin and unit normal, so that a move of it moves the plane too.
    /// Records from before this was kept have none, and cannot follow a move with their inputs.
    #[serde(default)]
    pub plane: Option<[Point; 2]>,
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

/// A change an object took after it was made, applied after its maker, in order: the object was
/// moved, or turned, scaled or mirrored, on its own (spec `object-memory.md` §7). A remake makes the
/// result and then applies these, so the move is not pulled back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Placement {
    /// Moved by a vector.
    Move(Point),
    /// Changed by a similarity: a turn, a scale or a mirror.
    Turn(Similarity),
}

impl Placement {
    /// The change that undoes this one.
    #[must_use]
    pub fn inverse(&self) -> Self {
        match self {
            Self::Move(by) => Self::Move([-by[0], -by[1], -by[2]]),
            Self::Turn(change) => Self::Turn(change.inverse()),
        }
    }

    /// Where a point goes.
    #[must_use]
    pub fn at(&self, p: Point) -> Point {
        match self {
            Self::Move(by) => [p[0] + by[0], p[1] + by[1], p[2] + by[2]],
            Self::Turn(change) => change.point(p),
        }
    }

    /// Where a direction goes: its linear part, not moved to a new origin.
    #[must_use]
    pub fn direction(&self, v: Point) -> Point {
        match self {
            Self::Move(_) => v,
            Self::Turn(change) => sub(change.point(v), change.point([0.0; 3])),
        }
    }

    /// How much it resizes evenly: 1 for a move.
    #[must_use]
    pub fn factor(&self) -> f64 {
        match self {
            Self::Move(_) => 1.0,
            Self::Turn(change) => change.factor(),
        }
    }

    /// Whether it turns a shape over (a mirror), so that left and right change places.
    #[must_use]
    pub fn reflects(&self) -> bool {
        let x = self.direction([1.0, 0.0, 0.0]);
        let y = self.direction([0.0, 1.0, 0.0]);
        let z = self.direction([0.0, 0.0, 1.0]);
        let det = x[0] * (y[1] * z[2] - y[2] * z[1]) - y[0] * (x[1] * z[2] - x[2] * z[1])
            + z[0] * (x[1] * y[2] - x[2] * y[1]);
        det < 0.0
    }

    /// The shape with this change applied.
    #[must_use]
    pub fn apply(&self, shape: &Shape) -> Shape {
        match self {
            Self::Move(by) => shape.translated(*by),
            Self::Turn(change) => shape.mapped(change),
        }
    }

    /// The curve with this change applied, if the change leaves it a curve.
    fn curve(&self, curve: &Curve) -> Option<Curve> {
        self.apply(&Shape::Curve(curve.clone())).curve().cloned()
    }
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
    /// The changes the object took on its own after it was made, in order (see [`Placement`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    placements: Vec<Placement>,
}

/// One input of a loft: a curve object still in the model, or the record's own copy of a curve
/// that was deleted, or copied on its own (#loft memory).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LoftInput {
    /// The curve object with this id.
    Linked(u64),
    /// The record's own copy of the curve.
    Copied(Curve),
}

impl Recipe {
    /// A mirror image of the curve `source`, in the plane through `origin` facing along `normal`.
    #[must_use]
    pub fn mirror(source: u64, origin: Point, normal: Point) -> Self {
        let options = MirrorOptions {
            change: Similarity::mirror(origin, normal),
            plane: Some([origin, normal]),
        };
        Self::new(MIRROR, &options, vec![LoftInput::Linked(source)])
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

    pub(crate) fn new<T: Serialize>(maker: &str, options: &T, inputs: Vec<LoftInput>) -> Self {
        Self {
            maker: maker.to_string(),
            version: VERSION,
            options: serde_json::to_value(options).unwrap_or_default(),
            inputs,
            placements: Vec::new(),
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
        if self.is_loft() {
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
        let made = self.make_unplaced(inputs)?;
        Some(
            self.placements
                .iter()
                .fold(made, |shape, placement| placement.apply(&shape)),
        )
    }

    /// The recipe of an object changed by `how` on its own, or together with the objects `moved`.
    /// Copied curves change with it when every linked input moves too; otherwise the object keeps
    /// its linked inputs where they are, and the change is its own placement, so a remake keeps it
    /// moved (spec §7).
    /// The placements of this recipe after the same change `how` is applied to it and to its
    /// inputs together: the change conjugated, `how⁻¹`, then the old placements, then `how`, so
    /// that the remake of the moved inputs gives the moved result exactly once.
    fn conjugated(&self, how: &Placement) -> Vec<Placement> {
        if self.placements.is_empty() {
            return Vec::new();
        }
        let mut placements = vec![how.inverse()];
        placements.extend(self.placements.iter().cloned());
        placements.push(how.clone());
        placements
    }

    /// The options of this recipe after the change `how` is applied to it and its inputs together:
    /// each maker moves the geometry its options hold (a mirror's plane, a revolve's axis, an
    /// offset's normal and side, an extrude's direction). `None` where a maker cannot follow, so the
    /// object forgets how it was made. A maker whose options hold no geometry keeps them.
    fn options_after(&self, how: &Placement) -> Option<serde_json::Value> {
        if !self.is_known() {
            return None;
        }
        match maker_of(&self.maker)? {
            Maker::Mirror => {
                let mut o: MirrorOptions = self.options_as()?;
                let [origin, normal] = o.plane?;
                let origin = how.at(origin);
                let normal = unit(how.direction(normal))?;
                o.change = Similarity::mirror(origin, normal);
                o.plane = Some([origin, normal]);
                serde_json::to_value(o).ok()
            }
            Maker::Offset => {
                let mut o: OffsetOptions = self.options_as()?;
                o.normal = unit(how.direction(o.normal))?;
                o.distance *= how.factor();
                if how.reflects() {
                    o.side = -o.side;
                }
                serde_json::to_value(o).ok()
            }
            Maker::Revolve => {
                let mut o: RevolveOptions = self.options_as()?;
                o.start = how.at(o.start);
                o.end = how.at(o.end);
                if how.reflects() {
                    o.start_angle = -o.start_angle;
                }
                serde_json::to_value(o).ok()
            }
            Maker::Extrude => {
                let mut o: ExtrudeOptions = self.options_as()?;
                o.direction = unit(how.direction(o.direction))?;
                o.distance *= how.factor();
                serde_json::to_value(o).ok()
            }
            // No geometry in their options: a mesh's density, a sweep's flags, a patch's spans,
            // a hatch's pattern (which is in the plane of its curves, and moves with them).
            Maker::MeshOf
            | Maker::Loft
            | Maker::Sweep1
            | Maker::Sweep2
            | Maker::Patch
            | Maker::Network
            | Maker::Planar
            | Maker::Hatch => Some(self.options.clone()),
        }
    }

    /// The recipe of an object changed by `how` on its own, or together with the objects `moved`.
    /// Moved together with all its linked inputs it keeps them, its options move
    /// (see [`Self::options_after`]) and its placements are conjugated (see [`Self::conjugated`]).
    /// Otherwise the change is its own placement, after the maker, so a remake keeps it.
    pub(crate) fn followed(&self, moved: &dyn Fn(u64) -> bool, how: &Placement) -> Option<Recipe> {
        let linked: Vec<u64> = self
            .inputs
            .iter()
            .filter_map(|input| match input {
                LoftInput::Linked(id) => Some(*id),
                LoftInput::Copied(_) => None,
            })
            .collect();
        let with_inputs = !linked.is_empty() && linked.iter().all(|id| moved(*id));
        if with_inputs {
            let options = self.options_after(how)?;
            let inputs = self
                .inputs
                .iter()
                .map(|input| match input {
                    LoftInput::Copied(curve) => {
                        LoftInput::Copied(how.curve(curve).unwrap_or_else(|| curve.clone()))
                    }
                    linked => linked.clone(),
                })
                .collect();
            return Some(Self {
                inputs,
                options,
                placements: self.conjugated(how),
                ..self.clone()
            });
        }
        // Moved on its own, or with no linked input to move with: the change is its own placement.
        let mut placements = self.placements.clone();
        placements.push(how.clone());
        Some(Self {
            placements,
            ..self.clone()
        })
    }

    /// The recipe of a copy made together with its inputs: linked to the copies, and its own
    /// curves changed as the copy is. Its placements are kept as they were.
    fn copied_together(&self, originals: &[u64], copies: &[u64], how: &Placement) -> Option<Self> {
        let options = self.options_after(how)?;
        let inputs = self
            .inputs
            .iter()
            .map(|input| match input {
                LoftInput::Linked(id) => originals
                    .iter()
                    .position(|o| o == id)
                    .map_or_else(|| input.clone(), |k| LoftInput::Linked(copies[k])),
                LoftInput::Copied(curve) => {
                    LoftInput::Copied(how.curve(curve).unwrap_or_else(|| curve.clone()))
                }
            })
            .collect();
        Some(Self {
            inputs,
            options,
            placements: self.conjugated(how),
            ..self.clone()
        })
    }

    /// The recipe of a copy made alone: its linked inputs become its own copies of their curves,
    /// unchanged, and the change it took is its last placement, so it is independent of the
    /// original. `None` if a linked input has no curve.
    fn copied_alone(
        &self,
        curve_of: &dyn Fn(u64) -> Option<Curve>,
        how: &Placement,
    ) -> Option<Self> {
        let inputs = self
            .inputs
            .iter()
            .map(|input| match input {
                LoftInput::Linked(id) => curve_of(*id).map(LoftInput::Copied),
                LoftInput::Copied(curve) => Some(LoftInput::Copied(curve.clone())),
            })
            .collect::<Option<Vec<_>>>()?;
        let mut placements = self.placements.clone();
        placements.push(how.clone());
        Some(Self {
            inputs,
            placements,
            ..self.clone()
        })
    }

    fn make_unplaced(&self, inputs: &[&Shape]) -> Option<Shape> {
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
                LoftInput::Copied(_) => Some(None),
            })
            .collect()
    }

    /// Gives copies their memory, for every kind of recipe (spec `object-memory.md` §6): a copy keeps
    /// how its original was made. Copied together with its inputs, it links to their copies; copied
    /// alone, it keeps its own copies of its curves, unchanged, and the change it took as its last
    /// placement, so it is independent of the original.
    pub(crate) fn copy_memory(&mut self, originals: &[u64], copies: &[u64], how: &Placement) {
        for (&original, &copy) in originals.iter().zip(copies) {
            let Some(recipe) = self
                .state
                .objects
                .iter()
                .find(|o| o.id == original)
                .and_then(|o| o.recipe.clone())
            else {
                continue;
            };
            let together = recipe.inputs().iter().all(|input| match input {
                LoftInput::Linked(id) => originals.contains(id),
                LoftInput::Copied(_) => true,
            });
            let curve_of = |id: u64| {
                self.state
                    .objects
                    .iter()
                    .find(|o| o.id == id)
                    .and_then(|o| o.shape.curve().cloned())
            };
            // Made with its inputs when its options can move with them, else alone: its own curves
            // and the change as its placement, which is independent of the original.
            let made = if together {
                recipe
                    .copied_together(originals, copies, how)
                    .or_else(|| recipe.copied_alone(&curve_of, how))
            } else {
                recipe.copied_alone(&curve_of, how)
            };
            let Some(recipe) = made else {
                continue;
            };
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
        let recipe = self.recipe_of(id).filter(Recipe::is_loft)?;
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
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Recipe::loft(inputs))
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
                    LoftInput::Copied(_) => Some(None),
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
    /// A closed square, for the makers' tests.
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

    use super::*;
    use curva_kernel::{Body, Curve};

    const X: Point = [1.0, 0.0, 0.0];

    fn line() -> Curve {
        Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap()
    }

    /// A recording document with a line and a solid revolved from it; returns (line, solid).
    fn revolved(doc: &mut Document) -> (u64, u64) {
        doc.set_recording_history(true);
        let source = doc.add(line());
        let options = RevolveOptions {
            start: [0.0; 3],
            end: [0.0, 0.0, 1.0],
            start_angle: 0.0,
            degrees: 360.0,
        };
        let recipe = Recipe::revolve(source, &options);
        let shape = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == source)
            .unwrap()
            .shape
            .clone();
        let solid = doc.add_shape(recipe.make(&[&shape]).unwrap());
        doc.record_recipe(solid, recipe);
        (source, solid)
    }

    /// The lowest z of an object's shape.
    fn low_z(doc: &Document, id: u64) -> f64 {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.bounds().unwrap().0[2]
    }

    #[test]
    fn a_solid_moved_on_its_own_stays_moved_when_its_line_changes() {
        let mut doc = Document::default();
        let (source, solid) = revolved(&mut doc);
        doc.translate(&[solid], [0.0, 0.0, 3.0]);
        doc.refresh_history();
        assert!((low_z(&doc, solid) - 3.0).abs() < 1e-6);
        doc.translate(&[source], [0.0, 0.0, 1.0]);
        doc.refresh_history();
        assert!(
            (low_z(&doc, solid) - 4.0).abs() < 1e-6,
            "the move kept, the line's own move followed: {}",
            low_z(&doc, solid)
        );
    }

    #[test]
    fn a_solid_moved_together_with_its_line_moves_once() {
        let mut doc = Document::default();
        let (source, solid) = revolved(&mut doc);
        doc.translate(&[source, solid], [0.0, 0.0, 3.0]);
        doc.refresh_history();
        assert!(
            (low_z(&doc, solid) - 3.0).abs() < 1e-6,
            "{}",
            low_z(&doc, solid)
        );
    }

    #[test]
    fn one_undo_takes_back_a_move_and_its_placement() {
        let mut doc = Document::default();
        let (_, solid) = revolved(&mut doc);
        let before = doc.recipe_of(solid);
        doc.translate(&[solid], [0.0, 0.0, 3.0]);
        assert_ne!(doc.recipe_of(solid), before);
        assert!(doc.undo());
        assert_eq!(doc.recipe_of(solid), before);
    }

    #[test]
    fn a_solid_moved_in_a_metre_model_keeps_its_move() {
        let mut doc = Document::default();
        doc.set_unit(crate::state::Unit::Metres, false);
        let (source, solid) = revolved(&mut doc);
        doc.translate(&[solid], [0.0, 0.0, 3.0]);
        doc.refresh_history();
        doc.translate(&[source], [0.0, 0.0, 1.0]);
        doc.refresh_history();
        assert!((low_z(&doc, solid) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn a_copy_alone_keeps_its_own_memory_and_does_not_follow_its_original() {
        let mut doc = Document::default();
        let (source, solid) = revolved(&mut doc);
        let copies = doc.copy(&[solid], [0.0, 0.0, 5.0]);
        assert_eq!(copies.len(), 1);
        let copy = copies[0];
        let recipe = doc.recipe_of(copy).expect("the copy keeps how it was made");
        assert_eq!(recipe.maker(), "revolve");
        assert!(
            recipe
                .inputs()
                .iter()
                .all(|input| matches!(input, LoftInput::Copied(_))),
            "the copy keeps its own curve"
        );
        doc.translate(&[source], [0.0, 0.0, 1.0]);
        doc.refresh_history();
        assert!(
            (low_z(&doc, copy) - 5.0).abs() < 1e-6,
            "{}",
            low_z(&doc, copy)
        );
    }

    #[test]
    fn a_copy_together_with_its_lines_links_to_the_copied_lines() {
        let mut doc = Document::default();
        let (a, b, surface) = lofted(&mut doc);
        let copies = doc.copy(&[a, b, surface], [0.0, 0.0, 5.0]);
        assert_eq!(copies.len(), 3);
        let copied_surface = copies[2];
        let recipe = doc
            .recipe_of(copied_surface)
            .expect("the copy keeps its memory");
        assert!(
            recipe.inputs().iter().all(|input| matches!(
                input,
                LoftInput::Linked(id) if copies[..2].contains(id)
            )),
            "linked to the copied lines, not the originals"
        );
    }

    #[test]
    fn a_locked_or_hidden_solid_is_not_copied() {
        let mut doc = Document::default();
        let (_, locked) = revolved(&mut doc);
        doc.lock(&[locked]);
        assert!(doc.copy(&[locked], [0.0, 0.0, 5.0]).is_empty());
        let (_, hidden) = revolved(&mut doc);
        doc.hide(&[hidden]);
        assert!(doc.copy(&[hidden], [0.0, 0.0, 5.0]).is_empty());
    }

    #[test]
    fn a_turned_solid_keeps_its_turn_when_its_line_changes() {
        let mut doc = Document::default();
        let (source, solid) = revolved(&mut doc);
        let turn = Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
        doc.transform(&[solid], &turn);
        assert!(doc.recipe_of(solid).is_some());
        doc.translate(&[source], [0.0, 0.0, 1.0]);
        doc.refresh_history();
        assert!(
            doc.recipe_of(solid).is_some(),
            "the turn is kept as a placement"
        );
    }

    /// A recording document with a loft through two lines; returns (line, line, loft).
    fn lofted(doc: &mut Document) -> (u64, u64, u64) {
        doc.set_recording_history(true);
        let a = doc.add(Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap());
        let b = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 1.0]).unwrap());
        let recipe = Recipe::loft(vec![LoftInput::Linked(a), LoftInput::Linked(b)]);
        let shape_of = |doc: &Document, id: u64| {
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .unwrap()
                .shape
                .clone()
        };
        let made = recipe
            .make(&[&shape_of(doc, a), &shape_of(doc, b)])
            .unwrap();
        let surface = doc.add_shape(made);
        doc.record_recipe(surface, recipe);
        (a, b, surface)
    }

    /// The bounds of an object's shape, as corners.
    fn bounds_of(doc: &Document, id: u64) -> (Point, Point) {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
            .bounds()
            .unwrap()
    }

    fn assert_same_bounds(actual: (Point, Point), expected: (Point, Point)) {
        for k in 0..3 {
            assert!(
                (actual.0[k] - expected.0[k]).abs() < 1e-6,
                "{actual:?} {expected:?}"
            );
            assert!(
                (actual.1[k] - expected.1[k]).abs() < 1e-6,
                "{actual:?} {expected:?}"
            );
        }
    }

    #[test]
    fn a_loft_moved_alone_then_turned_with_its_inputs_does_not_jump() {
        let mut doc = Document::default();
        let (a, b, surface) = lofted(&mut doc);
        doc.translate(&[surface], [0.0, 0.0, 3.0]);
        doc.refresh_history();
        let before = bounds_of(&doc, surface);
        let turn = Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
        let expected = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == surface)
            .unwrap()
            .shape
            .mapped(&turn)
            .bounds()
            .unwrap();
        assert!(before.0[2] > 2.9);
        doc.transform(&[a, b, surface], &turn);
        doc.refresh_history();
        assert_same_bounds(bounds_of(&doc, surface), expected);
    }

    #[test]
    fn a_loft_moved_alone_then_turned_with_its_inputs_does_not_jump_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(crate::state::Unit::Metres, false);
        let (a, b, surface) = lofted(&mut doc);
        doc.translate(&[surface], [0.0, 0.0, 3.0]);
        doc.refresh_history();
        let turn = Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
        let expected = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == surface)
            .unwrap()
            .shape
            .mapped(&turn)
            .bounds()
            .unwrap();
        doc.transform(&[a, b, surface], &turn);
        doc.refresh_history();
        assert_same_bounds(bounds_of(&doc, surface), expected);
    }

    #[test]
    fn a_scaled_copy_keeps_its_memory_and_does_not_follow_its_original() {
        let mut doc = Document::default();
        let (a, _, surface) = lofted(&mut doc);
        let before = bounds_of(&doc, surface);
        let copies = doc.copy_transformed(&[surface], &Similarity::scaling([0.0; 3], 2.0));
        assert_eq!(copies.len(), 1);
        let copy = copies[0];
        assert!(
            doc.recipe_of(copy).is_some(),
            "the scaled copy keeps how it was made"
        );
        let scaled = (before.0.map(|v| v * 2.0), before.1.map(|v| v * 2.0));
        assert_same_bounds(bounds_of(&doc, copy), scaled);
        doc.translate(&[a], [0.0, 0.0, 1.0]);
        doc.refresh_history();
        assert_same_bounds(bounds_of(&doc, copy), scaled);
    }

    fn shape_now(doc: &Document, id: u64) -> Shape {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
            .clone()
    }

    /// One object of each maker whose options hold geometry, made from its inputs, with the
    /// inputs and the object's id.
    fn made_with_geometry(doc: &mut Document, maker: usize) -> (Vec<u64>, u64) {
        doc.set_recording_history(true);
        let (inputs, recipe) = match maker {
            0 => {
                let source = doc.add(Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 0.5]).unwrap());
                (
                    vec![source],
                    Recipe::mirror(source, [0.0; 3], [0.0, 1.0, 0.0]),
                )
            }
            1 => {
                let source = doc.add(square());
                let options = OffsetOptions {
                    normal: [0.0, 0.0, 1.0],
                    distance: 0.25,
                    side: 1.0,
                    corner: curva_kernel::OffsetCorner::default(),
                    piece: 0,
                    loose: false,
                    trim: false,
                };
                (vec![source], Recipe::offset(source, &options))
            }
            2 => {
                let source = doc.add(Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap());
                let options = RevolveOptions {
                    start: [0.0; 3],
                    end: [0.0, 0.0, 1.0],
                    start_angle: 0.4,
                    degrees: 360.0,
                };
                (vec![source], Recipe::revolve(source, &options))
            }
            _ => {
                let source = doc.add(Curve::line([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]).unwrap());
                let options = ExtrudeOptions {
                    solid: false,
                    both_sides: false,
                    delete_input: false,
                    distance: 2.0,
                    direction: [0.0, 0.0, 1.0],
                };
                (vec![source], Recipe::extrude(&[source], &options))
            }
        };
        let shapes: Vec<Shape> = inputs.iter().map(|id| shape_now(doc, *id)).collect();
        let refs: Vec<&Shape> = shapes.iter().collect();
        let object = doc.add_shape(recipe.make(&refs).expect("made from its inputs"));
        doc.record_recipe(object, recipe);
        (inputs, object)
    }

    /// Each maker with geometry in its options: move, turn, mirror and scale it together with its
    /// inputs, remake, and nothing jumps.
    fn every_geometric_maker_follows_a_change_made_with_its_inputs(unit_mm: bool) {
        let changes = [
            Placement::Move([1.0, 2.0, 0.5]),
            Placement::Turn(Similarity::rotation([0.5, 0.0, 0.0], [0.0, 1.0, 0.0], 0.7)),
            Placement::Turn(Similarity::scaling([0.0; 3], 2.0)),
            Placement::Turn(Similarity::mirror([0.0, 3.0, 0.0], [0.0, 1.0, 0.0])),
        ];
        for maker in 0..4 {
            let mut doc = Document::default();
            if !unit_mm {
                doc.set_unit(crate::state::Unit::Metres, false);
            }
            let (inputs, object) = made_with_geometry(&mut doc, maker);
            let mut all = inputs.clone();
            all.push(object);
            for change in &changes {
                let expected = change
                    .apply(&shape_now(&doc, object))
                    .bounds()
                    .expect("bounds");
                match change {
                    Placement::Move(by) => doc.translate(&all, *by),
                    Placement::Turn(turn) => doc.transform(&all, turn),
                }
                doc.refresh_history();
                assert_same_bounds(bounds_of(&doc, object), expected);
            }
        }
    }

    #[test]
    fn every_geometric_maker_follows_a_change_made_with_its_inputs_in_millimetres() {
        every_geometric_maker_follows_a_change_made_with_its_inputs(true);
    }

    #[test]
    fn every_geometric_maker_follows_a_change_made_with_its_inputs_in_metres() {
        every_geometric_maker_follows_a_change_made_with_its_inputs(false);
    }

    #[test]
    fn a_replaced_shape_counts_the_memory_it_forgot_once() {
        let mut doc = Document::default();
        let (_, solid) = revolved(&mut doc);
        let shape = shape_now(&doc, solid);
        doc.replace_shape(solid, shape);
        assert_eq!(doc.take_memory_forgotten(), 1);
        assert_eq!(doc.take_memory_forgotten(), 0);
    }

    #[test]
    fn a_move_of_an_old_mirror_record_without_its_plane_counts_the_memory_it_forgot() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let source = doc.add(line());
        let old = Recipe::new(
            MIRROR,
            &MirrorOptions {
                change: mirror(),
                plane: None,
            },
            vec![LoftInput::Linked(source)],
        );
        let child = doc.copy(&[source], [0.0, 0.0, 0.0])[0];
        doc.record_recipe(child, old);
        doc.translate(&[source, child], [0.0, 0.0, 1.0]);
        assert_eq!(doc.recipe_of(child), None);
        assert_eq!(doc.take_memory_forgotten(), 1);
    }

    #[test]
    fn every_maker_name_is_known_to_the_maker_list() {
        for name in [
            MIRROR, OFFSET, MESH_OF, LOFT, REVOLVE, SWEEP1, EXTRUDE, SWEEP2, PATCH, NETWORK,
            PLANAR, HATCH,
        ] {
            assert!(maker_of(name).is_some(), "{name} has no entry in maker_of");
        }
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
        doc.record_recipe(child, Recipe::mirror(source, [0.0; 3], X));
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
            doc.record_recipe(child, Recipe::mirror(source, [0.0; 3], X));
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
        doc.record_recipe(child, Recipe::mirror(source, [0.0; 3], X));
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
        doc.record_recipe(grandchild, Recipe::mirror(child, [10.0, 0.0, 0.0], X));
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

    #[test]
    fn a_result_that_failed_is_remade_when_its_source_comes_back() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let a = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        let b = doc.add(Curve::circle([0.0, 0.0, 5.0], 1.0).unwrap());
        let loft = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.record_recipe(
            loft,
            Recipe::loft(vec![LoftInput::Linked(a), LoftInput::Linked(b)]),
        );
        // The first good position: the loft is made from its sources.
        doc.replace_shape(a, Shape::Curve(Curve::circle([0.0; 3], 1.0).unwrap()));
        doc.refresh_history();
        let good = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == loft)
            .unwrap()
            .shape
            .clone();
        // At this position the source is three points on one spot: the loft cannot be made.
        let degenerate = Curve::polyline(vec![[0.0; 3], [0.0; 3], [0.0; 3]], false).unwrap();
        doc.replace_shape(a, Shape::Curve(degenerate));
        doc.refresh_history();
        let object = doc.state().objects.iter().find(|o| o.id == loft).unwrap();
        assert_eq!(object.out_of_date, Some(OutOfDate::CannotRemake));
        // The next position works again: the result is remade and current, not the old shape.
        doc.replace_shape(a, Shape::Curve(Curve::circle([0.0; 3], 1.0).unwrap()));
        doc.refresh_history();
        let object = doc.state().objects.iter().find(|o| o.id == loft).unwrap();
        assert_eq!(
            object.out_of_date, None,
            "the mark is cleared once it remakes"
        );
        assert_eq!(format!("{:?}", object.shape), format!("{good:?}"));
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
