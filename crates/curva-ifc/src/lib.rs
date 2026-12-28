//! IFC 4.3 files written by Curva (decision 0031), in the Reference View: a building's storey with
//! its walls, the openings cut in them, and the doors that fill the openings. Curva writes the file
//! itself; IFClite reads it back as a cross-check (test-only, never shipped).
//!
//! Lengths are in millimetres, as the file's units say. Angles are not used: a wall is a straight
//! line in plan, from `start` to `end`, standing on `base` and rising `height`.
//!
//! Not yet written: property sets (`Pset_WallCommon`, `Pset_DoorCommon`), exact curved geometry,
//! and wall types. Those are the later steps of #1064.

pub mod attributes;
pub mod body;
mod contexts;
mod guid;
pub mod import;
mod layers;
pub mod levels;
pub mod materials;
mod member;
pub mod model;
pub mod place;
mod profile;
mod psets;
pub mod read;
mod slab;
mod solid;
mod step;
mod storeys;
mod walls;
mod window;

pub use member::{Member, MemberKind, Quantities, Section};
pub use slab::{OutlineEdge, Slab};
pub use solid::{Proxy, solids_view};
pub use storeys::Storey;
use storeys::spatial_tree;
pub use window::Window;

use contexts::{Contexts, representation, sub_contexts, wall_shape};
use layers::{layer_set, layer_set_usage};
use psets::property_set;
use step::{Arg, Writer};
use walls::{extruded_box, write_walls};
use window::write_window;

/// A building to write: one site, one building, one storey.
#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    /// The project's name.
    pub name: String,
    /// The storey's name, such as "Ground floor".
    pub storey: String,
    /// The walls on the storey.
    pub walls: Vec<Wall>,
    /// The file's creation time, ISO 8601, from the caller (so tests can give a fixed one).
    pub time_stamp: String,
}

/// A wall's body as triangles, for a wall that is not one extrusion (a mitred corner, say): its
/// corners in the wall's own frame, in millimetres (x along the wall from its start, y to its left,
/// z up from its base).
#[derive(Clone, Debug, PartialEq)]
pub struct Faces {
    /// The corners.
    pub points: Vec<[f64; 3]>,
    /// The triangles, as three indices into `points`.
    pub triangles: Vec<[u32; 3]>,
}

/// A straight wall, drawn as a line in plan and extruded up.
#[derive(Clone, Debug, PartialEq)]
pub struct Wall {
    /// The wall's name.
    pub name: String,
    /// The wall type it is of, by its name as an architect sees it in a type list, such as "Wall". Walls with the same type name
    /// share one IFCWALLTYPE named after it.
    pub type_name: String,
    /// Its start, in plan (x, y), in millimetres.
    pub start: [f64; 2],
    /// Its end, in plan (x, y), in millimetres.
    pub end: [f64; 2],
    /// The height of its underside above the storey.
    pub base: f64,
    /// Its height from the base.
    pub height: f64,
    /// Its thickness, centred on the line from start to end.
    pub thickness: f64,
    /// The openings cut in it.
    pub openings: Vec<Opening>,
    /// Whether the wall is external, for its `Pset_WallCommon`; its doors take the same. `None`
    /// (the default for a drawn wall: Curva does not know it yet) writes no property set at all,
    /// rather than a guessed value.
    pub is_external: Option<bool>,
    /// The wall's outline in plan, joined at its corners as the drawing joins it, when the wall is
    /// not a plain box (see [`Footprint`]). None writes the box from `start` to `end`.
    pub footprint: Option<Footprint>,
    /// The wall's body as faces, for a wall that is not one extrusion (see [`Faces`]); the wall is
    /// then written with them, and `footprint` and `height` are not used for its body. None for a
    /// plain extrusion.
    pub faces: Option<Faces>,
    /// The layers of its wall type, in the order the type gives them (see [`Layer`]); empty when
    /// the wall has none. Walls of one type have the same layers.
    pub layers: Vec<Layer>,
    /// Whether the wall bears load, for its `Pset_WallCommon`; `None` when its type does not say.
    pub load_bearing: Option<bool>,
    /// Distance in millimetres from the wall's path to its front face (the left face as drawn),
    /// positive to the left: the layers run from there toward the right. `None` when the place of
    /// the path among the layers is not known; the wall then has no layer set usage (its type's
    /// layer set is still written).
    pub layer_offset: Option<f64>,
}

/// One layer of a wall type: its material's name and its thickness in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// The material's name.
    pub material: String,
    /// The layer's thickness, in millimetres.
    pub thickness: f64,
}

/// A wall's outline in plan, in the wall's own frame: x along the wall from its start, y across
/// it (to the left of the drawn line), in millimetres. Its curves join end to end and close the
/// outer boundary. Curves stay exact (NURBS, with weights for arcs): nothing is turned into points.
#[derive(Clone, Debug, PartialEq)]
pub struct Footprint {
    /// The boundary's curves in order, each starting where the one before ends.
    pub curves: Vec<Nurbs>,
}

/// One NURBS curve of a footprint, in the wall's plan frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Nurbs {
    /// The degree.
    pub degree: usize,
    /// The knot vector, clamped: `points.len() + degree + 1` values.
    pub knots: Vec<f64>,
    /// The control points, in the wall's plan frame (millimetres).
    pub points: Vec<[f64; 2]>,
    /// One weight per control point; all 1 for a polynomial curve, not 1 for an arc.
    pub weights: Vec<f64>,
}

/// An opening in a wall, and the door or window that fills it, if any.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// Distance from the wall's start to the opening's near side, along the wall.
    pub along: f64,
    /// Its width along the wall.
    pub width: f64,
    /// Its sill: height of its underside above the wall's base.
    pub sill: f64,
    /// Its height from the sill.
    pub height: f64,
    /// The door in it, by name, when a door fills the opening.
    pub door: Option<String>,
    /// Whether the door's hinge is on the left (`SINGLE_SWING_LEFT`), else on the right.
    pub hinge_left: bool,
    /// The window in it, when a window fills the opening rather than a door.
    pub window: Option<Window>,
    /// The IFC operation of the door, when it is not a single swing (for example
    /// `DOUBLE_DOOR_SINGLE_SWING`); `None` writes the single swing from `hinge_left`.
    pub operation: Option<&'static str>,
}

/// How far an opening's void reaches beyond each face of the wall, in millimetres, so the cut is
/// clean.
const VOID_OVERHANG: f64 = 10.0;

/// The thickness of a door leaf, in millimetres.
const DOOR_LEAF: f64 = 40.0;

/// The file header. It claims no view definition: nothing here checks the shapes against one (the
/// Reference View's rules are not in hand). The time stamp is the caller's, ISO 8601, so a file
/// written twice from the same input is the same file.
pub(crate) fn header(time_stamp: &str) -> String {
    format!(
        "FILE_DESCRIPTION(('IFC 4.3 file written by Curva'),'2;1');\n\
FILE_NAME('curva.ifc','{}',(''),(''),'Curva','Curva','');\n\
FILE_SCHEMA(('IFC4X3_ADD2'));\n",
        time_stamp.replace('\'', "''")
    )
}

/// The building as an IFC 4.3 Reference View file, as text.
#[must_use]
pub fn reference_view(building: &Building) -> String {
    let storey = Storey {
        name: &building.storey,
        elevation: 0.0,
        walls: &building.walls,
    };
    storeys_view(&building.name, &building.time_stamp, &[storey])
}

/// As [`reference_view`], for a building of several storeys, lowest first.
#[must_use]
pub fn storeys_view(name: &str, time_stamp: &str, storeys: &[Storey<'_>]) -> String {
    storeys_view_with_slabs(name, time_stamp, storeys, &[])
}

/// As [`storeys_view`], with the slabs on each storey: `slabs[n]` are those of `storeys[n]`,
/// their heights measured from it.
#[must_use]
pub fn storeys_view_with_slabs(
    name: &str,
    time_stamp: &str,
    storeys: &[Storey<'_>],
    slabs: &[Vec<Slab>],
) -> String {
    storeys_view_with_solids(name, time_stamp, storeys, slabs, &[], &[])
}

/// As [`storeys_view_with_slabs`], with each storey's solids written as proxies too.
pub fn storeys_view_with_proxies(
    name: &str,
    time_stamp: &str,
    storeys: &[Storey<'_>],
    slabs: &[Vec<Slab>],
    proxies: &[Vec<Proxy>],
) -> String {
    storeys_view_with_solids(name, time_stamp, storeys, slabs, proxies, &[])
}

/// As [`storeys_view_with_slabs`], with the columns and beams on each storey: `members[n]` are those
/// of `storeys[n]`, placed in its frame.
#[must_use]
pub fn storeys_view_with_members(
    name: &str,
    time_stamp: &str,
    storeys: &[Storey<'_>],
    slabs: &[Vec<Slab>],
    members: &[Vec<Member>],
) -> String {
    storeys_view_with_solids(name, time_stamp, storeys, slabs, &[], members)
}

/// Every kind of thing on each storey: slabs, solids written as proxies, and columns and beams.
#[must_use]
pub fn storeys_view_with_solids(
    name: &str,
    time_stamp: &str,
    storeys: &[Storey<'_>],
    slabs: &[Vec<Slab>],
    proxies: &[Vec<Proxy>],
    members: &[Vec<Member>],
) -> String {
    let mut w = Writer::default();
    let mut ids = Ids::default();
    let world = axis3(&mut w, [0.0; 3], [1.0, 0.0, 0.0]);
    let context = w.add(
        "IFCGEOMETRICREPRESENTATIONCONTEXT",
        &[
            Arg::Nil,
            Arg::Text("Model".into()),
            Arg::Int(3),
            Arg::Real(1e-5),
            Arg::Ref(world),
            Arg::Nil,
        ],
    );
    let units = units(&mut w);
    let written = spatial_tree(&mut w, &mut ids, name, storeys, context, world, units);
    let contexts = sub_contexts(&mut w, context);
    let mut types = Types::default();
    let mut slab_types = slab::SlabTypes::new();
    let mut member_types = member::MemberTypes::default();
    for (n, (storey, (placement, id))) in storeys.iter().zip(written).enumerate() {
        let walls = storey.walls;
        let mut contained = write_walls(&mut w, &mut ids, &mut types, walls, contexts, placement);
        let on_it = slabs.get(n).map_or(&[][..], Vec::as_slice);
        contained.extend(slab::write_slabs(
            &mut w,
            &mut ids,
            &mut slab_types,
            on_it,
            contexts,
            placement,
        ));
        let solids_on_it = proxies.get(n).map_or(&[][..], Vec::as_slice);
        contained.extend(solid::write_proxies(
            &mut w,
            &mut ids,
            contexts,
            placement,
            solids_on_it,
        ));
        let on_members = members.get(n).map_or(&[][..], Vec::as_slice);
        contained.extend(member::write_members(
            &mut w,
            &mut ids,
            &mut member_types,
            on_members,
            contexts,
            placement,
        ));
        relate_contained(&mut w, &mut ids, id, &contained);
    }
    w.file(&header(time_stamp))
}

/// The types written so far, shared by every storey.
#[derive(Default)]
struct Types<'a> {
    /// One IFCWALLTYPE per wall type name.
    walls: std::collections::BTreeMap<&'a str, u32>,
    /// One layer set per wall type name, given to the type.
    layer_sets: std::collections::BTreeMap<&'a str, u32>,
}

/// The storey contains these elements.
pub(crate) fn relate_contained(w: &mut Writer, ids: &mut Ids, storey: u32, elements: &[u32]) {
    if elements.is_empty() {
        return;
    }
    let g = ids.next();
    let elements: Vec<Arg> = elements.iter().map(|&id| Arg::Ref(id)).collect();
    w.add(
        "IFCRELCONTAINEDINSPATIALSTRUCTURE",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(elements),
            Arg::Ref(storey),
        ],
    );
}

/// Numbers for the 22-character GlobalIds, one per rooted entity.
#[derive(Default)]
pub(crate) struct Ids {
    next: u64,
}

impl Ids {
    pub(crate) fn next(&mut self) -> String {
        self.next += 1;
        guid(self.next)
    }
}

/// An IFC GlobalId from a number: the 22-character form of a 128-bit value (see `guid.rs`). The
/// value is spread from `n` so that neighbouring numbers give unlike ids; the same `n` always
/// gives the same id, so a file written twice is the same file.
fn guid(n: u64) -> String {
    let key = u128::from(n) + 1;
    let value = (key << 96) ^ key.wrapping_mul(0x9E37_79B9_7F4A_7C15_u128);
    guid::encode(value)
}

fn point(w: &mut Writer, at: &[f64]) -> u32 {
    w.add(
        "IFCCARTESIANPOINT",
        &[Arg::List(at.iter().map(|&v| Arg::Real(v)).collect())],
    )
}

fn direction(w: &mut Writer, ratios: &[f64]) -> u32 {
    w.add(
        "IFCDIRECTION",
        &[Arg::List(ratios.iter().map(|&v| Arg::Real(v)).collect())],
    )
}

/// A 3D placement at `origin`, with the z axis up and `ref_dir` as the x axis.
pub(crate) fn axis3(w: &mut Writer, origin: [f64; 3], ref_dir: [f64; 3]) -> u32 {
    let at = point(w, &origin);
    let up = direction(w, &[0.0, 0.0, 1.0]);
    let along = direction(w, &ref_dir);
    w.add(
        "IFCAXIS2PLACEMENT3D",
        &[Arg::Ref(at), Arg::Ref(up), Arg::Ref(along)],
    )
}

/// A 2D placement at `origin`, with `ref_dir` as the x axis.
fn axis2(w: &mut Writer, origin: [f64; 2], ref_dir: [f64; 2]) -> u32 {
    let at = point(w, &origin);
    let along = direction(w, &ref_dir);
    w.add("IFCAXIS2PLACEMENT2D", &[Arg::Ref(at), Arg::Ref(along)])
}

pub(crate) fn local_placement(w: &mut Writer, relative_to: Option<u32>, relative: u32) -> u32 {
    w.add(
        "IFCLOCALPLACEMENT",
        &[relative_to.map_or(Arg::Nil, Arg::Ref), Arg::Ref(relative)],
    )
}

/// A spatial element (site, building or storey), with its own GlobalId; `extra` holds the
/// attributes after its composition type.
fn spatial(
    w: &mut Writer,
    ids: &mut Ids,
    entity: &str,
    name: &str,
    placement: u32,
    extra: &[Arg],
) -> u32 {
    let mut args = vec![
        Arg::Text(ids.next()),
        Arg::Nil,
        Arg::Text(name.to_owned()),
        Arg::Nil,
        Arg::Nil,
        Arg::Ref(placement),
        Arg::Nil,
        Arg::Nil,
        Arg::Enum("ELEMENT"),
    ];
    args.extend_from_slice(extra);
    while args.len() < spatial_len(entity) {
        args.push(Arg::Nil);
    }
    w.add(entity, &args)
}

/// The number of attributes each spatial entity has in IFC 4.3.
fn spatial_len(entity: &str) -> usize {
    match entity {
        "IFCSITE" => 14,
        "IFCBUILDING" => 12,
        _ => 10,
    }
}

/// An aggregation or containment-free decomposition: `whole` holds `parts`.
fn relate(w: &mut Writer, ids: &mut Ids, entity: &str, whole: u32, parts: &[u32]) {
    let g = ids.next();
    let parts: Vec<Arg> = parts.iter().map(|&id| Arg::Ref(id)).collect();
    w.add(
        entity,
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(whole),
            Arg::List(parts),
        ],
    );
}

/// A wall's void: the opening cut from the wall (one opening, not a list).
fn relate_void(w: &mut Writer, ids: &mut Ids, wall: u32, opening: u32) {
    let g = ids.next();
    w.add(
        "IFCRELVOIDSELEMENT",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(wall),
            Arg::Ref(opening),
        ],
    );
}

fn relate_fill(w: &mut Writer, ids: &mut Ids, opening: u32, door: u32) {
    let g = ids.next();
    w.add(
        "IFCRELFILLSELEMENT",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(opening),
            Arg::Ref(door),
        ],
    );
}

/// A type object the occurrences of one kind refer to: a wall type, a door type. Its attributes
/// after the name are `extra` (for a door type, its operation and the rest).
fn type_object(w: &mut Writer, ids: &mut Ids, entity: &str, name: &str, extra: &[Arg]) -> u32 {
    let mut args = vec![
        Arg::Text(ids.next()),
        Arg::Nil,
        Arg::Text(name.to_owned()),
        Arg::Nil,
        Arg::Nil,
        Arg::Nil,
        Arg::Nil,
        Arg::Nil,
        Arg::Nil,
    ];
    args.extend(extra.iter().cloned());
    w.add(entity, &args)
}

/// Relates occurrences to their type (IFCRELDEFINESBYTYPE).
fn relate_by_type(w: &mut Writer, ids: &mut Ids, objects: &[u32], typ: u32) {
    let g = ids.next();
    w.add(
        "IFCRELDEFINESBYTYPE",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(objects.iter().map(|&o| Arg::Ref(o)).collect()),
            Arg::Ref(typ),
        ],
    );
}

/// One NURBS curve as an IFC B-spline: rational when any weight is not 1 (an arc). Its clamped knot
/// vector is written as distinct knots with their multiplicities, as IFC asks.
fn nurbs_curve(w: &mut Writer, curve: &Nurbs) -> u32 {
    let points: Vec<Arg> = curve
        .points
        .iter()
        .map(|p| Arg::Ref(point(w, &[p[0], p[1]])))
        .collect();
    let mut knots: Vec<(f64, i64)> = Vec::new();
    for &k in &curve.knots {
        match knots.last_mut() {
            Some((value, count)) if (*value - k).abs() < 1e-12 => *count += 1,
            _ => knots.push((k, 1)),
        }
    }
    let rational = curve.weights.iter().any(|&wt| (wt - 1.0).abs() > 1e-12);
    // Degree 1 with weights of 1 is a polyline through its control points (exact): write it as
    // one, which every program reads as a plain wall edge. Only real curves stay B-splines.
    if curve.degree == 1 && !rational {
        return w.add("IFCPOLYLINE", &[Arg::List(points)]);
    }
    let mut args = vec![
        Arg::Int(i64::try_from(curve.degree).unwrap_or(i64::MAX)),
        Arg::List(points),
        Arg::Enum("UNSPECIFIED"),
        Arg::Enum("F"),
        Arg::Enum("F"),
        Arg::List(knots.iter().map(|(_, c)| Arg::Int(*c)).collect()),
        Arg::List(knots.iter().map(|(k, _)| Arg::Real(*k)).collect()),
        Arg::Enum("UNSPECIFIED"),
    ];
    if rational {
        args.push(Arg::List(
            curve.weights.iter().map(|&wt| Arg::Real(wt)).collect(),
        ));
        w.add("IFCRATIONALBSPLINECURVEWITHKNOTS", &args)
    } else {
        w.add("IFCBSPLINECURVEWITHKNOTS", &args)
    }
}

/// The product's shape: one body item in the Body context.
fn product_shape(w: &mut Writer, context: u32, item: u32) -> u32 {
    let rep = representation(w, context, "Body", "SweptSolid", item);
    product_definition(w, &[rep])
}

/// A product definition shape of these representations.
pub(crate) fn product_definition(w: &mut Writer, representations: &[u32]) -> u32 {
    let list = representations.iter().map(|&r| Arg::Ref(r)).collect();
    w.add(
        "IFCPRODUCTDEFINITIONSHAPE",
        &[Arg::Nil, Arg::Nil, Arg::List(list)],
    )
}

/// The wall's direction in plan and its length.
fn wall_line(wall: &Wall) -> (f64, f64, f64) {
    let (dx, dy) = (wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
    let length = dx.hypot(dy);
    if length <= f64::EPSILON {
        (1.0, 0.0, 0.0)
    } else {
        (dx / length, dy / length, length)
    }
}

/// The units the file's measures are in: length (millimetres), area, volume and plane angle, as
/// the buildingSMART samples declare them.
pub(crate) fn units(w: &mut Writer) -> u32 {
    let metre = w.add(
        "IFCSIUNIT",
        &[
            Arg::Derived,
            Arg::Enum("LENGTHUNIT"),
            Arg::Enum("MILLI"),
            Arg::Enum("METRE"),
        ],
    );
    let square = w.add(
        "IFCSIUNIT",
        &[
            Arg::Derived,
            Arg::Enum("AREAUNIT"),
            Arg::Nil,
            Arg::Enum("SQUARE_METRE"),
        ],
    );
    let cubic = w.add(
        "IFCSIUNIT",
        &[
            Arg::Derived,
            Arg::Enum("VOLUMEUNIT"),
            Arg::Nil,
            Arg::Enum("CUBIC_METRE"),
        ],
    );
    let radian = w.add(
        "IFCSIUNIT",
        &[
            Arg::Derived,
            Arg::Enum("PLANEANGLEUNIT"),
            Arg::Nil,
            Arg::Enum("RADIAN"),
        ],
    );
    w.add(
        "IFCUNITASSIGNMENT",
        &[Arg::List(vec![
            Arg::Ref(metre),
            Arg::Ref(square),
            Arg::Ref(cubic),
            Arg::Ref(radian),
        ])],
    )
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

#[cfg(test)]
mod layer_readback;
