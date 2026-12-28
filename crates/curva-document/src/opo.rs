//! OPO objects: walls, doors and the other objects of the OPO format, Curva's object format
//! (decision 0043; spec `docs/specs/opo-walls-and-doors.md` §2). An object keeps what it is built
//! from: its type, its own values, the points it was drawn through and, for a door, its place in a
//! wall. What it looks like is built from those by `curva-architecture`, through the builder
//! [`set_builder`] takes, and kept as a built copy: a block definition of the document's own,
//! shared by objects built alike, as block instances share their definition (#988, #989).

use crate::blocks::{BlockDefinition, Instance, PLACED_AS_IS, Placement, followed_by, inverse};
use crate::levels::OnLevel;
pub use crate::opo_covers::Cover;
use crate::loops::{StoredEdge, loop_edges, loop_points};
pub use crate::opo_fit::fitted_distance;
use crate::{Document, Object, Shape};
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// The slot holding a wall's path among an object's inputs.
pub const PATH: &str = "path";
/// The OPO type of a column: its profile, its frame and its own profile are read by it.
pub const COLUMN_TYPE: &str = "IfcColumn";

/// The input that holds a slab's outline.
pub const BOUNDARY: &str = "boundary";

/// An OPO type, kept once per document like a block definition, so a file opens with no library
/// installed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpoType {
    /// The key objects name it by.
    pub key: String,
    /// Its `.opo` or `object.ifcx` content, which only `curva-architecture` reads. Files hold it
    /// as base64.
    #[serde(with = "base64_bytes")]
    pub bytes: Arc<[u8]>,
}

/// Where a door or a window sits in its wall.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Host {
    /// The wall, by id.
    pub wall: u64,
    /// How far along the wall's path from its first point, in the model's unit.
    pub distance: f64,
    /// Whether it hinges on the other side: mirrored along the wall about its own middle.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hinge_flipped: bool,
    /// Whether it opens to the other side of the wall.
    #[serde(default, skip_serializing_if = "is_false")]
    pub swing_flipped: bool,
    /// Where its wall last put it, to tell a door moved on its own, which slides along the wall,
    /// from one whose wall moved, which goes with it. None until first put.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
}

impl Host {
    /// A place `distance` along a wall, not flipped.
    #[must_use]
    pub fn new(wall: u64, distance: f64) -> Self {
        Self {
            wall,
            distance,
            hinge_flipped: false,
            swing_flipped: false,
            at: None,
        }
    }
}

/// A wall, a door or another OPO object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpoObject {
    /// Its type, by key into the document's types.
    pub opo_type: String,
    /// Its own values: only those that differ from its type.
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub values: serde_json::Map<String, serde_json::Value>,
    /// The points it was drawn through, by slot, such as a wall's [`PATH`]: in the model's unit,
    /// and moved, turned and resized with the object.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, Vec<Point>>,
    /// The true curve a slot was drawn with, where it has arcs or curves (a slab's outline or hole
    /// from a circle, say). The point list in `inputs` is then its sampled outline, for the readers
    /// that take points; a slot with straight lines only has none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub curves: BTreeMap<String, Vec<StoredEdge>>,
    /// For a door or a window, the wall it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<Host>,
    /// For a wall, the level it stands on, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<OnLevel>,
    /// For a wall, the object above it that its top follows, by id: a slab, a roof or another
    /// solid. The top is the line under that object, kept in the wall's `top_line` value. Gone
    /// with the object, the wall keeps its last top line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<u64>,
    /// Its built copy, a block definition the document keeps for OPO objects; none until built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<u64>,
    /// Where its built copy is placed.
    pub placement: Placement,
    /// A fingerprint of what its built copy was built from ([`Document::opo_fingerprint`]): when
    /// the object's own differs, the copy is out of date.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub built_from: u64,
    /// For a column under a slab or roof, the link to the cover it stops under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<Cover>,
    /// For a column or a beam whose profile is one the designer drew, its id in the document's
    /// own profiles; none for a library profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_profile: Option<u64>,
}

/// How many sides a true curve is sampled into for a reader that takes points.
pub const CURVE_SAMPLES: usize = 96;

/// How far, in the model's unit, a drawn point may be from a curve before the two are taken as apart. Much tighter
/// than any unit's own tolerance (`Unit::tolerance`), since the points are the curve's own samples and agree to rounding.
pub const CURVE_TOLERANCE: f64 = 1e-6;

/// One edge of a slot's loop: a straight segment, or a true curve (an arc, a circle or a spline).
#[derive(Clone, Debug, PartialEq)]
pub enum Edge {
    /// A straight segment, from its start to its end.
    Line(Point, Point),
    /// A true curve, from its start to its end.
    Curve(Curve),
}

impl OpoObject {
    /// Moves every point of its path by `by`, so the member keeps its shape, length and direction.
    pub fn move_path(&mut self, by: [f64; 3]) {
        if let Some(path) = self.inputs.get_mut(PATH) {
            for point in path.iter_mut() {
                for (p, d) in point.iter_mut().zip(by) {
                    *p += d;
                }
            }
        }
    }

    /// The edges of a slot's loop, the one place a reader takes a slab's outline or hole from. A
    /// stored loop that still matches the drawn points gives its own edges (lines, arcs and
    /// circles exact); otherwise the straight segments between the points, closed back to the first
    /// point when `closed`.
    #[must_use]
    pub fn slot_edges(&self, slot: &str, closed: bool) -> Vec<Edge> {
        if let Some(edges) = self.matching_loop(slot).and_then(|edges| loop_edges(edges)) {
            return edges;
        }
        let Some(points) = self.inputs.get(slot) else {
            return Vec::new();
        };
        let mut edges: Vec<Edge> = points.windows(2).map(|w| Edge::Line(w[0], w[1])).collect();
        if closed && points.len() >= 3 {
            edges.push(Edge::Line(points[points.len() - 1], points[0]));
        }
        edges
    }

    /// The stored loop of a slot, but only while its points still are that loop: every drawn point
    /// lies on the loop's samples and every sample on a drawn point, within `CURVE_TOLERANCE`. Any
    /// move, edit or script that changes the points alone makes the loop stale, and the points are
    /// used.
    #[must_use]
    fn matching_loop(&self, slot: &str) -> Option<&Vec<StoredEdge>> {
        let edges = self.curves.get(slot)?;
        let points = self.inputs.get(slot)?;
        let samples = loop_points(edges);
        let near = |a: &Point, others: &[Point]| {
            others.iter().any(|b| {
                (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>()
                    <= CURVE_TOLERANCE * CURVE_TOLERANCE
            })
        };
        let same =
            points.iter().all(|p| near(p, &samples)) && samples.iter().all(|s| near(s, points));
        same.then_some(edges)
    }

    /// Sets a slot to a loop: its stored edges, and its points as those edges sample. A loop of straight
    /// sides only is kept as its points alone.
    pub fn set_slot_loop(&mut self, slot: &str, edges: Vec<StoredEdge>) {
        self.inputs.insert(slot.to_owned(), loop_points(&edges));
        if crate::loops::is_curved(&edges) {
            self.curves.insert(slot.to_owned(), edges);
        } else {
            self.curves.remove(slot);
        }
    }

    /// A slot as points, for the readers that take a ring: a stored loop's points while it matches,
    /// otherwise the drawn points as they are.
    #[must_use]
    pub fn slot_points(&self, slot: &str) -> Option<Vec<Point>> {
        match self.matching_loop(slot) {
            Some(edges) => Some(loop_points(edges)),
            None => self.inputs.get(slot).cloned(),
        }
    }

    /// An object of a type, with no values of its own, not built yet.
    #[must_use]
    pub fn new(opo_type: impl Into<String>) -> Self {
        Self {
            opo_type: opo_type.into(),
            values: serde_json::Map::new(),
            inputs: BTreeMap::new(),
            curves: BTreeMap::new(),
            host: None,
            level: None,
            follows: None,
            built: None,
            placement: PLACED_AS_IS,
            built_from: 0,
            cover: None,
            own_profile: None,
        }
    }

    /// The object with `points` drawn in `slot`, as a wall's [`PATH`].
    #[must_use]
    pub fn with_input(mut self, slot: &str, points: Vec<Point>) -> Self {
        self.inputs.insert(slot.to_owned(), points);
        self
    }

    /// The object with a value of its own.
    #[must_use]
    pub fn with_value(mut self, name: &str, value: serde_json::Value) -> Self {
        self.values.insert(name.to_owned(), value);
        self
    }

    /// The object in a wall.
    #[must_use]
    pub fn hosted(mut self, host: Host) -> Self {
        self.host = Some(host);
        self
    }

    /// The block instance its built copy draws as, once built.
    #[must_use]
    pub fn instance(&self) -> Option<Instance> {
        self.built.map(|definition| Instance {
            definition,
            placement: self.placement,
        })
    }

    /// The object placed by an affine placement: the points it was drawn through and its built
    /// copy alike. A door placed on its own goes back to its wall at the next refresh.
    #[must_use]
    pub fn placed(&self, m: &Placement) -> Self {
        let mut out = self.clone();
        for points in out.inputs.values_mut() {
            for p in points.iter_mut() {
                *p = crate::blocks::placed(*p, m);
            }
        }
        out.curves = out
            .curves
            .iter()
            .map(|(slot, edges)| (slot.clone(), edges.iter().map(|e| e.mapped(m)).collect()))
            .collect();
        out.placement = followed_by(&self.placement, m);
        out
    }
}

/// What a builder made of one object.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rebuilt {
    /// The object, by id.
    pub object: u64,
    /// The key its built copy is kept under: objects built alike give the same key and share one
    /// copy, as identical doors do.
    pub key: String,
    /// The shapes it is built of, in its own frame. `None` takes the copy already kept under
    /// `key`, built for another object.
    pub shapes: Option<Vec<Shape>>,
    /// Where the copy goes, when the builder says: `PLACED_AS_IS` for a wall built where it
    /// stands. `None` keeps the object's placement, as for a door, which its wall places.
    pub placement: Option<Placement>,
    /// The object's type, when the builder brings it: a type the document does not hold yet, such
    /// as a built-in one a command drew with, or one an older file left out, is kept in it, so
    /// saved files carry it. A type the document already holds stays as it is. `None` brings
    /// nothing.
    pub opo_type: Option<OpoType>,
    /// The plan data of the copy, when the builder brings it (#987). With `shapes` `None` it is
    /// not used: the copy kept under `key` keeps its own.
    pub plan: Option<crate::plan::PlanData>,
}

/// Builds OPO objects: given the document and the objects whose built copies are out of date,
/// what they, and any others they change (walls joined to them), now look like. The
/// document's unit, which paths and placements are in, is `doc.state().unit`.
pub type Builder = fn(&Document, &[u64]) -> Vec<Rebuilt>;

static BUILDER: OnceLock<Builder> = OnceLock::new();

/// Sets the builder every document uses, as the app does at start with `curva-architecture`'s.
/// Only the first call counts; returns whether this one did.
pub fn set_builder(builder: Builder) -> bool {
    BUILDER.set(builder).is_ok()
}

/// Works out the top line a wall takes from the object it follows, as the object stands now, in
/// metres; `unit` is the document's millimetres per unit. Set once by the app, as the builder is.
pub type FollowTop = fn(&crate::State, &OpoObject, f64) -> Option<Vec<Point>>;

static FOLLOW_TOP: OnceLock<FollowTop> = OnceLock::new();

/// Sets how a wall's top is worked out from the object it follows. Only the first call counts;
/// returns whether this one did.
pub fn set_follow_top(top: FollowTop) -> bool {
    FOLLOW_TOP.set(top).is_ok()
}

/// The frame a hosted object sits in: on `path` at its distance from the first point (kept within
/// the path), x along that piece of the path in plan, z up and y = z × x, to the path's left. The
/// hinge flip mirrors x and the swing flip mirrors y, so a door is built once, in its own frame
/// with its origin at the middle of its opening, and placed flipped or not (spec decision 4).
/// `None` when the path has no length in plan there.
#[must_use]
pub fn host_frame(path: &[Point], host: &Host) -> Option<Placement> {
    let (origin, along) = point_along(path, host.distance)?;
    let length = along[0].hypot(along[1]);
    if length <= f64::EPSILON {
        return None;
    }
    let sign = |flipped: bool| if flipped { -1.0 } else { 1.0 };
    let (sx, sy) = (sign(host.hinge_flipped), sign(host.swing_flipped));
    let x = [along[0] / length, along[1] / length];
    Some([
        [sx * x[0], sx * x[1], 0.0, 0.0],
        [-sy * x[1], sy * x[0], 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [origin[0], origin[1], origin[2], 1.0],
    ])
}

/// The OPO type whose built copy the builder mirrors itself (`copy_matrix` in curva-architecture):
/// its frame takes no flip, or the flip would mirror the door twice. Other hosted types, windows
/// among them, are drawn with the flip in their frame.
pub const MIRRORED_BY_BUILDER: &str = "door-single-swing";

/// The host a type's frame is worked out from: for a type the builder mirrors itself, the flips
/// are taken out (see [`MIRRORED_BY_BUILDER`]).
#[must_use]
pub fn frame_host(opo_type: &str, host: &Host) -> Host {
    if opo_type == MIRRORED_BY_BUILDER {
        Host {
            hinge_flipped: false,
            swing_flipped: false,
            ..*host
        }
    } else {
        *host
    }
}

/// The point `distance` along a path from its first point, kept within the path, and the
/// direction of the piece it lies on.
fn point_along(path: &[Point], distance: f64) -> Option<(Point, Point)> {
    let pieces: Vec<(Point, Point, f64)> = path
        .windows(2)
        .map(|pair| {
            let d: Point = std::array::from_fn(|k| pair[1][k] - pair[0][k]);
            (pair[0], d, curva_kernel::dot(d, d).sqrt())
        })
        .filter(|(_, _, length)| *length > f64::EPSILON)
        .collect();
    let last = pieces.len().checked_sub(1)?;
    let mut left = distance.max(0.0);
    for (i, (start, d, length)) in pieces.iter().enumerate() {
        if left <= *length || i == last {
            let t = (left / length).min(1.0);
            return Some((std::array::from_fn(|k| start[k] + d[k] * t), *d));
        }
        left -= length;
    }
    None
}

/// How far along a path, from its first point, the point of the path nearest `p` is.
fn distance_along(path: &[Point], p: Point) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    let mut walked = 0.0;
    for pair in path.windows(2) {
        let d: Point = std::array::from_fn(|k| pair[1][k] - pair[0][k]);
        let length_squared = curva_kernel::dot(d, d);
        if length_squared <= f64::EPSILON {
            continue;
        }
        let to: Point = std::array::from_fn(|k| p[k] - pair[0][k]);
        let t = (curva_kernel::dot(to, d) / length_squared).clamp(0.0, 1.0);
        let gap: Point = std::array::from_fn(|k| to[k] - d[k] * t);
        let gap = curva_kernel::dot(gap, gap);
        let length = length_squared.sqrt();
        if gap < best.0 {
            best = (gap, walked + t * length);
        }
        walked += length;
    }
    best.1
}

fn origin_of(m: &Placement) -> Point {
    [m[3][0], m[3][1], m[3][2]]
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// A short fingerprint of some text (FNV-1a), never 0, so 0 can mean "never built".
fn fingerprint(text: &str) -> u64 {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    hash.max(1)
}

impl Document {
    /// The document's OPO types.
    #[must_use]
    pub fn opo_types(&self) -> &[OpoType] {
        &self.state.opo_types
    }

    /// An OPO type by key.
    #[must_use]
    pub fn opo_type(&self, key: &str) -> Option<&OpoType> {
        self.state.opo_types.iter().find(|t| t.key == key)
    }

    /// Keeps an OPO type in the document, in place of any of the same key.
    pub fn add_opo_type(&mut self, opo_type: OpoType) {
        match self
            .state
            .opo_types
            .iter_mut()
            .find(|t| t.key == opo_type.key)
        {
            Some(kept) => *kept = opo_type,
            None => self.state.opo_types.push(opo_type),
        }
    }

    /// Adds an OPO object, built at the next refresh ([`Document::refresh_history`]).
    pub fn add_opo(&mut self, object: OpoObject) -> u64 {
        self.add_shape(Shape::Opo(object))
    }

    /// A user's edit of an OPO object (from Properties, a level command, MatchProperties): as
    /// [`edit_opo`], but a locked or hidden object is left as it is and counted. False when it was
    /// left alone.
    pub fn change_opo_by_user(&mut self, id: u64, edit: impl FnOnce(&mut OpoObject)) -> bool {
        if self.count_left(&[id]).is_empty() {
            return false;
        }
        self.edit_opo(id, edit);
        true
    }

    /// Edits an OPO object's values or host, rebuilds what it changes (its wall and its doors
    /// with it), and records the whole edit as one undo step, if anything changed. An edit of an
    /// id that is no OPO object does nothing. Model-following changes use this, not the user's.
    pub fn edit_opo(&mut self, id: u64, edit: impl FnOnce(&mut OpoObject)) {
        let Some(mut object) = self.opo_object(id).cloned() else {
            return;
        };
        let before = self.state.clone();
        edit(&mut object);
        self.replace_shape_all(id, Shape::Opo(object));
        self.refresh_history();
        if self.state != before {
            self.record_change(before);
        }
    }

    /// As [`Self::edit_opo`], for several objects at once: `edit` is called with each id and that
    /// object, and the whole edit, across all of them, is one undo step. Ids that are no OPO object
    /// are skipped.
    pub fn edit_opos(&mut self, ids: &[u64], mut edit: impl FnMut(u64, &mut OpoObject)) {
        let before = self.state.clone();
        for &id in ids {
            let Some(mut object) = self.opo_object(id).cloned() else {
                continue;
            };
            edit(id, &mut object);
            self.replace_shape(id, Shape::Opo(object));
        }
        self.refresh_history();
        if self.state != before {
            self.record_change(before);
        }
    }

    /// Gives this document a builder of its own in place of the one [`set_builder`] set, as tests
    /// do; `None` goes back to that one.
    pub fn set_opo_builder(&mut self, builder: Option<Builder>) {
        self.opo_builder = builder;
    }

    /// The OPO object with this id.
    #[must_use]
    pub fn opo_object(&self, id: u64) -> Option<&OpoObject> {
        match &self.state.object(id)?.shape {
            Shape::Opo(object) => Some(object),
            _ => None,
        }
    }

    /// The objects in a wall, by id, in order of making.
    #[must_use]
    pub fn hosted_by(&self, wall: u64) -> Vec<u64> {
        self.state
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.host.is_some_and(|h| h.wall == wall)))
            .map(|o| o.id)
            .collect()
    }

    /// A fingerprint of what an OPO object is built from: its type, values and points, and for a
    /// wall the objects in it (their types, values, places and flips), so that moving a door
    /// rebuilds the opening in its wall. A hosted object's own place is left out: it moves its
    /// built copy and never changes it. 0 for an id that is no OPO object.
    #[must_use]
    pub fn opo_fingerprint(&self, id: u64) -> u64 {
        let Some(object) = self.opo_object(id) else {
            return 0;
        };
        let hosted: Vec<serde_json::Value> = self
            .hosted_by(id)
            .into_iter()
            .filter_map(|door| {
                let o = self.opo_object(door)?;
                let h = o.host?;
                Some(serde_json::json!([
                    door,
                    o.opo_type,
                    o.values,
                    h.distance,
                    h.hinge_flipped,
                    h.swing_flipped
                ]))
            })
            .collect();
        let mut text =
            serde_json::json!([object.opo_type, object.values, object.inputs, hosted]).to_string();
        // A wall reaching the level above is rebuilt when that level moves.
        if let Some(level) = object.level {
            let above = self.state.levels.above(level.id).map(|l| l.elevation);
            text.push_str(&format!("{level:?} {above:?}"));
        }
        // A column or beam with its own profile is rebuilt when that profile's shape changes.
        if let Some(profile) = object.own_profile.and_then(|id| self.own_profile(id)) {
            let shape = serde_json::json!([profile.outline, profile.holes, profile.base]);
            text.push_str(&shape.to_string());
        }
        // A wall that follows an object is rebuilt when which object it follows changes.
        // Its top moves with the object it follows, so that object's values, points and place are
        // part of it too (not its own follows, so that no two objects can follow each other here).
        if let Some(target) = object.follows {
            let of = self.opo_object(target).map_or_else(String::new, |t| {
                serde_json::json!([t.opo_type, t.values, t.inputs, t.placement]).to_string()
            });
            text.push_str(&format!(" follows {target} {of}"));
        }
        fingerprint(&text)
    }

    /// Brings OPO objects up to date: doors and windows follow their walls, or slide along them
    /// when moved on their own, and built copies out of date are rebuilt with the builder.
    pub(crate) fn refresh_opo(&mut self) {
        self.follow_hosts();
        self.rebuild_opo();
        // A cover's built copy only exists after the rebuild, so the columns under it follow
        // here, and the rebuild runs again only when one of them moved.
        if self.follow_covers() {
            self.rebuild_opo();
        }
        self.drop_unused_built_copies();
    }

    /// Puts each hosted object back on its wall: at the same distance when the wall moved, or
    /// where it is nearest the wall when it moved itself. One whose wall is gone stays where it
    /// is, in no wall, as a dimension stays when its line is deleted.
    fn follow_hosts(&mut self) {
        let unit_mm = self.state.unit.millimetres();
        for index in 0..self.state.objects.len() {
            let Shape::Opo(object) = &self.state.objects[index].shape else {
                continue;
            };
            let Some(host) = object.host else {
                continue;
            };
            let mut updated = object.clone();
            match self.wall_path(host.wall) {
                None => updated.host = None,
                Some(path) => {
                    let origin = origin_of(&object.placement);
                    let moved_itself = host.at.is_some_and(|at| at != origin);
                    let distance = if moved_itself {
                        distance_along(&path, origin)
                    } else {
                        host.distance
                    };
                    let mut placed = Host { distance, ..host };
                    let fitted = Host {
                        distance: fitted_distance(&path, object, unit_mm, distance),
                        ..host
                    };
                    let Some(frame) = host_frame(&path, &frame_host(&object.opo_type, &fitted))
                    else {
                        continue;
                    };
                    placed.at = Some(origin_of(&frame));
                    updated.host = Some(placed);
                    updated.placement = frame;
                }
            }
            if updated != *object {
                Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(updated);
            }
        }
    }

    /// A wall's path, when `id` is an OPO object with one of at least two points.
    pub(crate) fn wall_path(&self, id: u64) -> Option<Vec<Point>> {
        self.opo_object(id)?
            .inputs
            .get(PATH)
            .filter(|path| path.len() >= 2)
            .cloned()
    }

    /// Rebuilds, with the document's builder or else the one [`set_builder`] set, the OPO
    /// objects whose built copies are out of date. Without a builder, copies stay as they are.
    fn rebuild_opo(&mut self) {
        let Some(builder) = self.opo_builder.or_else(|| BUILDER.get().copied()) else {
            return;
        };
        // A copy kept without plan data (a file from before #987) is out of date too: the builder
        // gives it its plan once, at the first refresh after opening.
        let stale: Vec<u64> =
            self.state
                .objects
                .iter()
                .filter(|o| match &o.shape {
                    Shape::Opo(x) => {
                        x.built.is_none()
                            || x.built_from != self.opo_fingerprint(o.id)
                            || self.state.blocks.iter().any(|d| {
                                Some(d.id) == x.built && d.opo.is_some() && d.plan.is_none()
                            })
                    }
                    _ => false,
                })
                .map(|o| o.id)
                .collect();
        // The builder is called even with nothing stale, so that it can forget the failures of
        // objects that are gone or fixed; with nothing stale it does no other work.
        let rebuilt = builder(self, &stale);
        self.keep_rebuilt(rebuilt);
    }

    /// Before objects go: each wall that follows one of them keeps the top it has now as its own
    /// top line, and stops following, so that it stays as it was when its object is gone. Called
    /// with the removal, so that one undo step brings both back.
    pub(crate) fn keep_last_tops(&mut self, gone: &std::collections::BTreeSet<u64>) {
        let Some(top_of) = FOLLOW_TOP.get().copied() else {
            return;
        };
        let unit = self.state.unit.millimetres();
        let mut kept = Vec::new();
        for (index, object) in self.state.objects.iter().enumerate() {
            let Shape::Opo(wall) = &object.shape else {
                continue;
            };
            if !wall.follows.is_some_and(|target| gone.contains(&target)) {
                continue;
            }
            let mut moved = wall.clone();
            if let Some(top) = top_of(&self.state, wall, unit) {
                if wall.opo_type == COLUMN_TYPE {
                    // A column keeps its last top as its height: the line's one point.
                    let metres = top.first().map_or(0.0, |p| p[1]);
                    moved
                        .values
                        .insert("height".to_owned(), serde_json::json!(metres));
                } else if wall.opo_type == "IfcBeam" {
                    // A beam keeps its last followed path: its two ends, in model units.
                    moved.inputs.insert("path".to_owned(), top);
                } else {
                    moved.inputs.insert("top_line".to_owned(), top);
                }
            }
            moved.follows = None;
            kept.push((index, moved));
        }
        for (index, moved) in kept {
            Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(moved);
        }
    }

    /// Puts what a builder made into the document: each object's built copy kept under its key
    /// and shared by the objects of that key, and copies no object uses any more dropped. A type
    /// it brings is kept when the document holds none of its key ([`Rebuilt::opo_type`]).
    pub fn keep_rebuilt(&mut self, rebuilt: Vec<Rebuilt>) {
        for made in rebuilt {
            if let Some(opo_type) = made.opo_type
                && self.opo_type(&opo_type.key).is_none()
            {
                self.add_opo_type(opo_type);
            }
            let Some(index) = self
                .state
                .objects
                .iter()
                .position(|o| o.id == made.object && matches!(o.shape, Shape::Opo(_)))
            else {
                continue;
            };
            let definition = match made.shapes {
                Some(shapes) => self.keep_built_copy(&made.key, shapes, made.plan),
                None => match self.built_copy(&made.key) {
                    Some(definition) => definition,
                    None => continue,
                },
            };
            let fingerprint = self.opo_fingerprint(made.object);
            let object = Arc::make_mut(&mut self.state.objects[index]);
            if let Shape::Opo(o) = &mut object.shape {
                o.built = Some(definition);
                o.built_from = fingerprint;
                if let Some(placement) = made.placement {
                    o.placement = placement;
                }
            }
        }
        self.drop_unused_built_copies();
    }

    /// The built copy kept under `key`, by definition id.
    #[must_use]
    pub fn built_copy(&self, key: &str) -> Option<u64> {
        self.state
            .blocks
            .iter()
            .find(|d| d.opo.as_deref() == Some(key))
            .map(|d| d.id)
    }

    /// The name a built copy's block takes: its kind (Wall, Door, Window, as the key starts) and
    /// a number, so that a drawing lists "Door 2" rather than a fingerprint.
    fn copy_name(&self, key: &str) -> String {
        let word = key.split(' ').next().unwrap_or("Part");
        let mut kind: String = word.chars().take(1).flat_map(char::to_uppercase).collect();
        kind.push_str(&word.chars().skip(1).collect::<String>());
        let mut number = 1;
        loop {
            let name = format!("{kind} {number}");
            if !self.state.blocks.iter().any(|d| d.name == name) {
                return name;
            }
            number += 1;
        }
    }

    /// Keeps `shapes` as the built copy under `key`, in place of one kept before. Returns its
    /// definition id.
    fn keep_built_copy(
        &mut self,
        key: &str,
        shapes: Vec<Shape>,
        plan: Option<crate::plan::PlanData>,
    ) -> u64 {
        // On the first layer, as a block definition's parts drawn as their instance's are.
        let objects: Vec<Object> = (0_u64..)
            .zip(shapes)
            .map(|(id, shape)| Object::plain(id, shape, 0))
            .collect();
        if let Some(kept) = self
            .state
            .blocks
            .iter_mut()
            .find(|d| d.opo.as_deref() == Some(key))
        {
            kept.objects = objects;
            kept.plan = plan;
            return kept.id;
        }
        let id = self.state.next_block;
        self.state.next_block += 1;
        let name = self.copy_name(key);
        self.state.blocks.push(BlockDefinition {
            id,
            name,
            objects,
            linked: None,
            description: String::new(),
            opo: Some(key.to_owned()),
            plan,
        });
        id
    }

    /// Drops the built copies no OPO object uses.
    fn drop_unused_built_copies(&mut self) {
        fn uses(shape: &Shape, used: &mut std::collections::BTreeSet<u64>) {
            if let Shape::Opo(o) = shape {
                used.extend(o.built);
            }
        }
        let mut used = std::collections::BTreeSet::new();
        for object in &self.state.objects {
            uses(&object.shape, &mut used);
        }
        for definition in &self.state.blocks {
            for object in &definition.objects {
                uses(&object.shape, &mut used);
            }
        }
        self.state
            .blocks
            .retain(|d| d.opo.is_none() || used.contains(&d.id));
    }
}

/// The user text key under which another file (`.3dm`, and DXF later) keeps an OPO object beside
/// the instance of its built copy: [`Kept`] as text.
pub const FILE_KEY: &str = ".curva.opo";

/// The start of the document user text keys under which another file keeps the OPO types its
/// objects use: each is followed by the type's key, and holds its bytes as base64.
pub const FILE_TYPE_KEY: &str = ".curva.opo.type.";

impl OpoType {
    /// Its bytes as base64 text, as another file's document user text keeps them.
    #[must_use]
    pub fn bytes_text(&self) -> String {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(&self.bytes)
    }

    /// The type `key` from its bytes as base64 text; `None` when the text is not base64.
    #[must_use]
    pub fn from_bytes_text(key: &str, text: &str) -> Option<Self> {
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(text)
            .ok()?;
        Some(Self {
            key: key.to_owned(),
            bytes: Arc::from(bytes),
        })
    }
}

/// `object` with its lengths `scale` times what they are, as when a unit changes: what it is
/// built from, where it sits, and where it sits in its wall. Its values stay as they are.
fn lengths_scaled(object: &OpoObject, scale: f64) -> OpoObject {
    let mut object = object.clone();
    if (scale - 1.0).abs() < 1e-12 {
        return object;
    }
    for point in object.inputs.values_mut().flatten() {
        *point = point.map(|v| v * scale);
    }
    let map = [
        [scale, 0.0, 0.0, 0.0],
        [0.0, scale, 0.0, 0.0],
        [0.0, 0.0, scale, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    object.curves = object
        .curves
        .iter()
        .map(|(slot, edges)| (slot.clone(), edges.iter().map(|e| e.mapped(&map)).collect()))
        .collect();
    for v in &mut object.placement[3][..3] {
        *v *= scale;
    }
    if let Some(host) = &mut object.host {
        host.distance *= scale;
        host.at = host.at.map(|at| at.map(|v| v * scale));
    }
    object
}

/// OPO types' bytes as base64 text in files.
mod base64_bytes {
    use base64::Engine as _;
    use serde::{Deserialize, Deserializer, Serializer};
    use std::sync::Arc;

    pub fn serialize<S: Serializer>(bytes: &Arc<[u8]>, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&base64::engine::general_purpose::STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Arc<[u8]>, D::Error> {
        let text = String::deserialize(from)?;
        base64::engine::general_purpose::STANDARD
            .decode(text)
            .map(Arc::from)
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
#[path = "opo_tests.rs"]
mod tests;

#[cfg(test)]
mod path_move_tests {
    use super::*;

    #[test]
    fn moving_a_path_keeps_its_shape_and_height_difference() {
        let mut column =
            OpoObject::new("IfcColumn").with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        column.move_path([1000.0, 2000.0, 500.0]);
        let path = &column.inputs[PATH];
        assert_eq!(path[0], [1000.0, 2000.0, 500.0]);
        assert_eq!(path[1], [1000.0, 2000.0, 3500.0]);
    }
}

pub use column_ends::{ColumnEnd, with_column_extension, without_column_extensions};

mod column_ends;
mod kept;
pub use kept::Kept;
mod slot_edges_tests {
    use super::*;
    use crate::loops::CIRCLE_SAMPLES;

    fn round_slab() -> OpoObject {
        let circle = StoredEdge::Circle {
            centre: [0.0, 0.0, 0.0],
            radius: 1000.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let mut object = OpoObject::new("IfcSlab");
        object.inputs.insert(
            "boundary".to_owned(),
            loop_points(std::slice::from_ref(&circle)),
        );
        object.curves.insert("boundary".to_owned(), vec![circle]);
        object
    }

    #[test]
    fn a_straight_slot_gives_its_segments_and_a_closed_one_its_last_side() {
        let square = OpoObject::new("IfcSlab").with_input(
            "boundary",
            vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0]],
        );
        assert_eq!(square.slot_edges("boundary", false).len(), 2);
        assert_eq!(square.slot_edges("boundary", true).len(), 3);
        assert!(square.slot_edges("missing", true).is_empty());
    }

    #[test]
    fn a_round_slot_gives_its_true_circle_as_one_edge() {
        let object = round_slab();
        assert!(matches!(
            object.slot_edges("boundary", true)[..],
            [Edge::Curve(Curve::Circle { .. })]
        ));
    }

    #[test]
    fn a_moved_round_slab_keeps_its_circle_and_its_points_agree_with_it() {
        let object = round_slab();
        let moved = object.placed(&[
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [500.0, 0.0, 0.0, 1.0],
        ]);
        assert!(matches!(
            moved.slot_edges("boundary", true)[..],
            [Edge::Curve(Curve::Circle { .. })]
        ));
        let points = moved.slot_points("boundary").expect("points");
        let centre_x = points.iter().map(|p| p[0]).sum::<f64>() / points.len() as f64;
        assert!(
            (centre_x - 500.0).abs() < 1.0,
            "the circle moved with the points, {centre_x}"
        );
    }

    #[test]
    fn a_mirrored_round_slab_stays_a_circle_on_the_mirrored_side() {
        let object = round_slab();
        let mirror = [
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mirrored = object.placed(&mirror);
        assert!(matches!(
            mirrored.slot_edges("boundary", true)[..],
            [Edge::Curve(Curve::Circle { .. })]
        ));
        let samples = mirrored.slot_points("boundary").expect("points");
        assert!(
            samples
                .iter()
                .all(|p| ((p[0] * p[0] + p[1] * p[1]).sqrt() - 1000.0).abs() < 1e-3),
            "still a circle of 1000"
        );
    }

    #[test]
    fn a_round_slab_whose_points_were_changed_alone_falls_back_to_the_points() {
        let mut object = round_slab();
        if let Some(points) = object.inputs.get_mut("boundary") {
            points[0][0] += 50.0;
        }
        let edges = object.slot_edges("boundary", true);
        assert!(
            edges.iter().all(|e| matches!(e, Edge::Line(..))),
            "the stale loop is not used"
        );
        assert_eq!(edges.len(), CIRCLE_SAMPLES);
    }

    #[test]
    fn an_unknown_edge_kind_is_kept_as_read_and_falls_back_to_points() {
        let unknown = serde_json::json!({"kind": "spline9", "weights": [1, 2]});
        let edge = StoredEdge::from(unknown.clone());
        assert_eq!(
            serde_json::Value::from(edge.clone()),
            unknown,
            "kept when saving"
        );
        let mut object = OpoObject::new("IfcSlab").with_input(
            "boundary",
            vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 3.0, 0.0]],
        );
        object.curves.insert("boundary".to_owned(), vec![edge]);
        assert!(
            object
                .slot_edges("boundary", true)
                .iter()
                .all(|e| matches!(e, Edge::Line(..)))
        );
    }
}
