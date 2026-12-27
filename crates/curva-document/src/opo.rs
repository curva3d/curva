//! OPO objects: walls, doors and the other objects of the OPO format, Curva's object format
//! (decision 0043; spec `docs/specs/opo-walls-and-doors.md` §2). An object keeps what it is built
//! from: its type, its own values, the points it was drawn through and, for a door, its place in a
//! wall. What it looks like is built from those by `curva-architecture`, through the builder
//! [`set_builder`] takes, and kept as a built copy: a block definition of the document's own,
//! shared by objects built alike, as block instances share their definition (#988, #989).

use crate::blocks::{BlockDefinition, Instance, PLACED_AS_IS, Placement, followed_by, inverse};
use crate::levels::OnLevel;
use crate::{Document, Object, Shape};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

/// The slot holding a wall's path among an object's inputs.
pub const PATH: &str = "path";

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
    /// For a door or a window, the wall it is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<Host>,
    /// For a wall, the level it stands on, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<OnLevel>,
    /// Its built copy, a block definition the document keeps for OPO objects; none until built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built: Option<u64>,
    /// Where its built copy is placed.
    pub placement: Placement,
    /// A fingerprint of what its built copy was built from ([`Document::opo_fingerprint`]): when
    /// the object's own differs, the copy is out of date.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub built_from: u64,
}

impl OpoObject {
    /// An object of a type, with no values of its own, not built yet.
    #[must_use]
    pub fn new(opo_type: impl Into<String>) -> Self {
        Self {
            opo_type: opo_type.into(),
            values: serde_json::Map::new(),
            inputs: BTreeMap::new(),
            host: None,
            level: None,
            built: None,
            placement: PLACED_AS_IS,
            built_from: 0,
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

/// The length of a path, in its own units.
fn path_length(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| {
            let d: Point = std::array::from_fn(|k| pair[1][k] - pair[0][k]);
            curva_kernel::dot(d, d).sqrt()
        })
        .sum()
}

/// The first of `names` that holds a length in metres, as a number.
fn metres_of(values: &serde_json::Map<String, serde_json::Value>, names: &[&str]) -> Option<f64> {
    names.iter().find_map(|name| values.get(*name)?.as_f64())
}

/// An opening's width along its wall, in the units of `unit_mm` millimetres to a unit.
fn width_units(opening: &OpoObject, unit_mm: f64) -> Option<f64> {
    metres_of(&opening.values, &["nominal_width", "width"]).map(|m| m * 1000.0 / unit_mm)
}

/// The distance along its wall that keeps an opening whole inside the straight run it stands on: its
/// centre held at least half its width from each end of that run, so at a corner it slides away from
/// the corner, on its own run. `distance` is kept when the opening is wider than its run, or has no
/// width of its own. Lengths are in the units of `path`, and `unit_mm` is millimetres to a unit of it.
pub fn fitted_distance(path: &[Point], opening: &OpoObject, unit_mm: f64, distance: f64) -> f64 {
    let Some(width) = width_units(opening, unit_mm) else {
        return distance;
    };
    let half = width / 2.0;
    let Some((start, end)) = run_at(path, distance) else {
        return distance;
    };
    if 2.0 * half > end - start {
        return distance;
    }
    distance.clamp(start + half, end - half)
}

/// The start and end, along the path, of the straight run `distance` falls on: the run that
/// `point_along` places it on.
fn run_at(path: &[Point], distance: f64) -> Option<(f64, f64)> {
    let mut runs: Vec<(f64, f64)> = Vec::new();
    let mut start = 0.0;
    for pair in path.windows(2) {
        let d: Point = std::array::from_fn(|k| pair[1][k] - pair[0][k]);
        let length = curva_kernel::dot(d, d).sqrt();
        if length > f64::EPSILON {
            runs.push((start, start + length));
            start += length;
        }
    }
    let last = runs.len().checked_sub(1)?;
    runs.iter()
        .enumerate()
        .find(|(i, (_, end))| distance <= *end || *i == last)
        .map(|(_, run)| *run)
}

/// Whether an opening fits its wall: its width along the path, and its head, its sill plus its
/// height, under the wall's height. Sizes it does not have count as fitting.
pub fn fits_wall(path: &[Point], wall: &OpoObject, opening: &OpoObject, unit_mm: f64) -> bool {
    let along = width_units(opening, unit_mm).is_none_or(|w| w <= path_length(path));
    let head = metres_of(&opening.values, &["nominal_height", "height"])
        .map(|height| height + metres_of(&opening.values, &["sill_height"]).unwrap_or(0.0));
    let up = match (metres_of(&wall.values, &["unconnected_height"]), head) {
        (Some(wall_height), Some(head)) => head <= wall_height,
        _ => true,
    };
    along && up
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

    /// Edits an OPO object's values or host, rebuilds what it changes (its wall and its doors
    /// with it), and records the whole edit as one undo step, if anything changed. An edit of an
    /// id that is no OPO object does nothing.
    /// Edits several OPO objects as one undo step: `edit` runs on each of `ids` that is an OPO
    /// object, and the others are left alone.
    pub fn edit_opos(&mut self, ids: &[u64], edit: impl Fn(&mut OpoObject)) {
        let before = self.state.clone();
        for &id in ids {
            let Some(mut object) = self.opo_object(id).cloned() else {
                continue;
            };
            edit(&mut object);
            self.replace_shape(id, Shape::Opo(object));
        }
        self.refresh_history();
        if self.state != before {
            self.record_change(before);
        }
    }

    pub fn edit_opo(&mut self, id: u64, edit: impl FnOnce(&mut OpoObject)) {
        let Some(mut object) = self.opo_object(id).cloned() else {
            return;
        };
        let before = self.state.clone();
        edit(&mut object);
        self.replace_shape(id, Shape::Opo(object));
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
        self.state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| match &o.shape {
                Shape::Opo(object) => Some(object),
                _ => None,
            })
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
        fingerprint(&text)
    }

    /// Brings OPO objects up to date: doors and windows follow their walls, or slide along them
    /// when moved on their own, and built copies out of date are rebuilt with the builder.
    pub(crate) fn refresh_opo(&mut self) {
        self.follow_hosts();
        self.rebuild_opo();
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
                    // The host keeps the distance it was given; the frame is kept whole in the wall.
                    let mut placed = Host { distance, ..host };
                    let fitted = Host {
                        distance: fitted_distance(&path, object, unit_mm, distance),
                        ..host
                    };
                    let Some(frame) = host_frame(&path, &fitted) else {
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

    /// The distance along a wall at which an opening `width` wide (in model units) may stand: the
    /// `distance` asked for when it is clear of the openings already in the wall, else the nearest
    /// place that is, touching the edge of the one in the way. `None` when there is no such place.
    #[must_use]
    pub fn clear_distance(&self, wall: u64, distance: f64, width: f64) -> Option<f64> {
        const TOUCH: f64 = 1e-9;
        let path = self.wall_path(wall)?;
        let length = path_length(&path);
        let half = width / 2.0;
        if 2.0 * half > length {
            return None;
        }
        let unit_mm = self.state.unit.millimetres();
        let others: Vec<(f64, f64)> = self
            .hosted_by(wall)
            .into_iter()
            .filter_map(|id| {
                let object = self.opo_object(id)?;
                let centre = object.host?.distance;
                Some((centre, width_units(object, unit_mm)? / 2.0))
            })
            .collect();
        let clear = |x: f64| {
            x >= half - TOUCH
                && x <= length - half + TOUCH
                && others
                    .iter()
                    .all(|(c, h)| (x - c).abs() >= h + half - TOUCH)
        };
        let asked = distance.clamp(half, length - half);
        let edges = others
            .iter()
            .flat_map(|(c, h)| [c - h - half, c + h + half]);
        std::iter::once(asked)
            .chain(edges)
            .filter(|x| clear(*x))
            .min_by(|a, b| (a - asked).abs().total_cmp(&(b - asked).abs()))
    }

    /// The openings in walls that do not fit them now: wider than their wall, or with their head
    /// above it. They stay in the model as they are, and fit again once the wall is long or high
    /// enough.
    #[must_use]
    pub fn openings_out_of_wall(&self) -> Vec<u64> {
        let unit_mm = self.state.unit.millimetres();
        self.state
            .objects
            .iter()
            .filter_map(|object| {
                let Shape::Opo(opening) = &object.shape else {
                    return None;
                };
                let host = opening.host?;
                let path = self.wall_path(host.wall)?;
                let wall = self.opo_object(host.wall)?;
                (!fits_wall(&path, wall, opening, unit_mm)).then_some(object.id)
            })
            .collect()
    }

    /// A wall's path, when `id` is an OPO object with one of at least two points.
    fn wall_path(&self, id: u64) -> Option<Vec<Point>> {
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
        self.state.blocks.push(BlockDefinition {
            id,
            name: format!("OPO {key}"),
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

/// An OPO object as another file keeps it, beside the instance of its built copy that the file
/// shows: other programs see the object's solids and curves, and Curva reads the object back
/// (#988). It holds what the object is built from, the key its copy is kept under, and its wall,
/// named by the file's own id for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The key its built copy is kept under.
    pub key: String,
    /// Its wall's id in the file, when the wall went into the file too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<String>,
    /// The object, without its built copy or its wall's number in the model. Its placement is
    /// where the copy sat when the file was written, so a move made in another program shows
    /// against it.
    pub object: OpoObject,
}

impl Kept {
    /// What a file keeps of `object`, whose built copy is kept under `key`, with its wall's id in
    /// the file.
    #[must_use]
    pub fn of(object: &OpoObject, key: &str, wall: Option<String>) -> Self {
        let mut object = object.clone();
        object.built = None;
        object.built_from = 0;
        if let Some(host) = &mut object.host {
            host.wall = 0;
        }
        Self {
            key: key.to_owned(),
            wall,
            object,
        }
    }

    /// As user text.
    #[must_use]
    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Read back from user text; `None` when the text is not one.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// The object again, shown by its built copy `definition` at `placement`, in the wall
    /// numbered `wall` (in no wall when its wall did not come with it). Its lengths are scaled by
    /// `scale` from the file's unit to the model's first; its values stay as written. A move made
    /// in another program since the file was written moves what it is built from too, so a
    /// wall's path follows its instance; a door keeps where it was when written, so one moved on
    /// its own slides back onto its wall when the model refreshes. It is rebuilt then too, where
    /// a builder is set.
    #[must_use]
    pub fn object_in(
        &self,
        definition: u64,
        placement: &Placement,
        wall: Option<u64>,
        scale: f64,
    ) -> OpoObject {
        let kept = lengths_scaled(&self.object, scale);
        let host = kept.host;
        let mut object = match inverse(&kept.placement) {
            Some(undo) if *placement != kept.placement => {
                kept.placed(&followed_by(&undo, placement))
            }
            _ => kept,
        };
        object.placement = *placement;
        object.built = Some(definition);
        object.built_from = 0;
        object.host = host.zip(wall).map(|(host, wall)| Host { wall, ..host });
        object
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
