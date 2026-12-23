//! IFC 4.3 files written by Curva (decision 0031), in the Reference View: a building's storey with
//! its walls, the openings cut in them, and the doors that fill the openings. Curva writes the file
//! itself; IFClite reads it back as a cross-check (test-only, never shipped).
//!
//! Lengths are in millimetres, as the file's units say. Angles are not used: a wall is a straight
//! line in plan, from `start` to `end`, standing on `base` and rising `height`.
//!
//! Not yet written: property sets (`Pset_WallCommon`, `Pset_DoorCommon`), exact curved geometry,
//! and wall types. Those are the later steps of #1064.

mod contexts;
mod guid;
mod layers;
mod member;
mod profile;
mod psets;
mod slab;
mod space;
mod step;
mod storeys;
mod window;

pub use member::{Member, MemberKind, Quantities, Section};
pub use slab::Slab;
pub use space::Space;
pub use storeys::Storey;
use storeys::spatial_tree;
pub use window::Window;

use contexts::{Contexts, representation, sub_contexts, wall_shape};
use layers::{layer_set, layer_set_usage};
pub use psets::{FieldValue, ObjectFields};
use psets::{own_fields_of, property_set};
use step::{Arg, Writer};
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
    /// The document object this wall came from: its IFC id is made from it, and its own fields
    /// are given to it. None for a wall built by hand.
    pub object: Option<u64>,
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
    /// The document object this door or window came from, for its IFC id and its own fields.
    pub object: Option<u64>,
}

/// How far an opening's void reaches beyond each face of the wall, in millimetres, so the cut is
/// clean.
const VOID_OVERHANG: f64 = 10.0;

/// The thickness of a door leaf, in millimetres.
const DOOR_LEAF: f64 = 40.0;

/// The file header. It claims no view definition: nothing here checks the shapes against one (the
/// Reference View's rules are not in hand). The time stamp is the caller's, ISO 8601, so a file
/// written twice from the same input is the same file.
fn header(time_stamp: &str) -> String {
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
    storeys_view_with_members(name, time_stamp, storeys, slabs, &[], &[])
}

/// As [`storeys_view_with_slabs`], with the columns, beams and spaces on each storey too: `members[n]`
/// and `spaces[n]` are those of `storeys[n]`, with the members' ends measured from it.
#[must_use]
pub fn storeys_view_with_members(
    name: &str,
    time_stamp: &str,
    storeys: &[Storey<'_>],
    slabs: &[Vec<Slab>],
    members: &[Vec<Member>],
    spaces: &[Vec<Space>],
) -> String {
    storeys_view_with_fields(
        name,
        time_stamp,
        storeys,
        slabs,
        members,
        spaces,
        &ObjectFields::new(),
        "",
    )
}

/// As [`storeys_view_with_members`], with each object's own fields given to its IFC product.
#[must_use]
pub fn storeys_view_with_fields(
    name: &str,
    time_stamp: &str,
    storeys: &[Storey<'_>],
    slabs: &[Vec<Slab>],
    members: &[Vec<Member>],
    spaces: &[Vec<Space>],
    fields: &ObjectFields,
    document: &str,
) -> String {
    let mut w = Writer::default();
    let mut ids = Ids::for_document(document);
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
        let mut contained = write_walls(
            &mut w, &mut ids, &mut types, walls, contexts, placement, fields,
        );
        let on_it = slabs.get(n).map_or(&[][..], Vec::as_slice);
        contained.extend(slab::write_slabs(
            &mut w,
            &mut ids,
            &mut slab_types,
            on_it,
            contexts,
            placement,
            fields,
        ));
        let on_it_members = members.get(n).map_or(&[][..], Vec::as_slice);
        contained.extend(member::write_members(
            &mut w,
            &mut ids,
            &mut member_types,
            on_it_members,
            contexts,
            placement,
            fields,
        ));
        let on_it_spaces = spaces.get(n).map_or(&[][..], Vec::as_slice);
        space::write_spaces(
            &mut w,
            &mut ids,
            on_it_spaces,
            contexts,
            placement,
            id,
            fields,
        );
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

/// Writes each wall with its openings and doors. Returns the elements the storey contains: the
/// walls and the doors.
fn write_walls<'a>(
    w: &mut Writer,
    ids: &mut Ids,
    types: &mut Types<'a>,
    walls: &'a [Wall],
    contexts: Contexts,
    storey_placement: u32,
    fields: &ObjectFields,
) -> Vec<u32> {
    let mut contained = Vec::new();
    for wall in walls {
        let wall_type = *types
            .walls
            .entry(wall.type_name.as_str())
            .or_insert_with(|| {
                type_object(
                    w,
                    ids,
                    "IFCWALLTYPE",
                    &wall.type_name,
                    &[Arg::Enum("STANDARD")],
                )
            });
        if !wall.layers.is_empty() {
            types
                .layer_sets
                .entry(wall.type_name.as_str())
                .or_insert_with(|| layer_set(w, ids, &wall.type_name, wall_type, &wall.layers));
        }
        let (wall_id, wall_placement) =
            write_wall(w, ids, wall, wall_type, contexts, storey_placement);
        contained.push(wall_id);
        own_fields_of(w, ids, fields, wall.object, wall_id);
        let flags: Vec<(&str, bool)> = [
            ("IsExternal", wall.is_external),
            ("LoadBearing", wall.load_bearing),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
        .collect();
        if !flags.is_empty() {
            property_set(w, ids, "Pset_WallCommon", &flags, &[wall_id]);
        }
        if let (Some(set), Some(offset)) = (
            types.layer_sets.get(wall.type_name.as_str()),
            wall.layer_offset,
        ) {
            layer_set_usage(w, ids, *set, offset, wall_id);
        }
        for opening in &wall.openings {
            let (void, filling) =
                write_opening(w, ids, wall, opening, contexts.body, wall_placement);
            relate_void(w, ids, wall_id, void);
            if let Some((filling, common)) = filling {
                relate_fill(w, ids, void, filling);
                contained.push(filling);
                own_fields_of(w, ids, fields, opening.object, filling);
                if let Some(external) = wall.is_external {
                    property_set(w, ids, common, &[("IsExternal", external)], &[filling]);
                }
            }
        }
    }
    contained
}

/// The storey contains these elements.
fn relate_contained(w: &mut Writer, ids: &mut Ids, storey: u32, elements: &[u32]) {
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
struct Ids {
    next: u64,
    /// The document the objects are in: its id, which every object id is made with.
    document: String,
}

impl Ids {
    /// The ids of the objects of one document: the document id is part of each object's id.
    pub(crate) fn for_document(document: &str) -> Self {
        Self {
            next: 0,
            document: document.to_owned(),
        }
    }
}

/// The GlobalId of object `id` in the document `document`. Hashed with FNV-1a, which gives the same
/// bytes on every toolchain, so an object keeps its id across builds: 128 bits, from both halves.
fn object_guid(document: &str, id: u64) -> String {
    fn fnv(bytes: impl Iterator<Item = u8>, seed: u64) -> u64 {
        bytes.fold(0xcbf2_9ce4_8422_2325 ^ seed, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    }
    let bytes = |part: u8| {
        document
            .bytes()
            .chain(id.to_le_bytes())
            .chain(std::iter::once(part))
    };
    let high = fnv(bytes(0), 0);
    let low = fnv(bytes(1), 0x9E37_79B9_7F4A_7C15);
    guid::encode((u128::from(high) << 64) | u128::from(low))
}

impl Ids {
    /// The GlobalId of the product made from document object `object`. The same object gives the
    /// same id in every export; a copy is another object, so it gets another. Without an object, the
    /// counter gives the id. Object ids have bit 63 set, so they never meet a counter id.
    fn of_object(&mut self, object: Option<u64>) -> String {
        match object {
            Some(id) => object_guid(&self.document, id),
            None => self.next(),
        }
    }

    fn next(&mut self) -> String {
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
fn axis3(w: &mut Writer, origin: [f64; 3], ref_dir: [f64; 3]) -> u32 {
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

fn local_placement(w: &mut Writer, relative_to: Option<u32>, relative: u32) -> u32 {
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

/// The wall as a box: its plan line, thickness and height. Returns the wall's number and its
/// placement, which its openings are placed in.
fn write_wall(
    w: &mut Writer,
    ids: &mut Ids,
    wall: &Wall,
    wall_type: u32,
    contexts: Contexts,
    storey_placement: u32,
) -> (u32, u32) {
    let (dx, dy, length) = wall_line(wall);
    let frame = axis3(w, [wall.start[0], wall.start[1], wall.base], [dx, dy, 0.0]);
    let placement = local_placement(w, Some(storey_placement), frame);
    let body = match &wall.footprint {
        Some(footprint) => profile::extruded_outline(w, footprint, wall.height),
        None => extruded_box(
            w,
            [length / 2.0, 0.0],
            [length, wall.thickness],
            wall.height,
        ),
    };
    let shape = wall_shape(w, contexts, body, length);
    let g = ids.of_object(wall.object);
    let id = w.add(
        "IFCWALL",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(wall.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum("STANDARD"),
        ],
    );
    relate_by_type(w, ids, &[id], wall_type);
    (id, placement)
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

/// An opening's void and, when a door or window fills it, that. Returns the void, and the filling
/// with the name of its common property set.
fn write_opening(
    w: &mut Writer,
    ids: &mut Ids,
    wall: &Wall,
    opening: &Opening,
    context: u32,
    wall_placement: u32,
) -> (u32, Option<(u32, &'static str)>) {
    let frame = axis3(w, [opening.along, 0.0, opening.sill], [1.0, 0.0, 0.0]);
    let placement = local_placement(w, Some(wall_placement), frame);
    let thickness = wall.thickness + 2.0 * VOID_OVERHANG;
    let body = extruded_box(
        w,
        [opening.width / 2.0, 0.0],
        [opening.width, thickness],
        opening.height,
    );
    let shape = product_shape(w, context, body);
    let g = ids.next();
    let void = w.add(
        "IFCOPENINGELEMENT",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text("Opening".into()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum("OPENING"),
        ],
    );
    let filling = if let Some(window) = &opening.window {
        let written = write_window(w, ids, window, opening, context, placement);
        Some((written, "Pset_WindowCommon"))
    } else {
        opening.door.as_ref().map(|name| {
            let written = write_door(w, ids, name, opening, context, placement);
            (written, "Pset_DoorCommon")
        })
    };
    (void, filling)
}

/// A door filling an opening: a leaf as wide and high as the opening, centred on the wall's line.
fn write_door(
    w: &mut Writer,
    ids: &mut Ids,
    name: &str,
    opening: &Opening,
    context: u32,
    placement: u32,
) -> u32 {
    let body = extruded_box(
        w,
        [opening.width / 2.0, 0.0],
        [opening.width, DOOR_LEAF],
        opening.height,
    );
    let shape = product_shape(w, context, body);
    let g = ids.of_object(opening.object);
    let operation = if opening.hinge_left {
        "SINGLE_SWING_LEFT"
    } else {
        "SINGLE_SWING_RIGHT"
    };
    let door = w.add(
        "IFCDOOR",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Real(opening.height),
            Arg::Real(opening.width),
            Arg::Enum("DOOR"),
            Arg::Enum(operation),
            Arg::Nil,
        ],
    );
    // One door type per door, named after it: the same operation and no shared type yet.
    let door_type = type_object(
        w,
        ids,
        "IFCDOORTYPE",
        name,
        &[Arg::Enum("DOOR"), Arg::Enum(operation), Arg::Nil, Arg::Nil],
    );
    relate_by_type(w, ids, &[door], door_type);
    door
}

/// A box in the local frame: a rectangle centred at `centre` in plan, extruded `height` up.
fn extruded_box(w: &mut Writer, centre: [f64; 2], size: [f64; 2], height: f64) -> u32 {
    let at = axis2(w, centre, [1.0, 0.0]);
    let profile = w.add(
        "IFCRECTANGLEPROFILEDEF",
        &[
            Arg::Enum("AREA"),
            Arg::Nil,
            Arg::Ref(at),
            Arg::Real(size[0]),
            Arg::Real(size[1]),
        ],
    );
    let origin = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let up = direction(w, &[0.0, 0.0, 1.0]);
    w.add(
        "IFCEXTRUDEDAREASOLID",
        &[
            Arg::Ref(profile),
            Arg::Ref(origin),
            Arg::Ref(up),
            Arg::Real(height),
        ],
    )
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
fn product_definition(w: &mut Writer, representations: &[u32]) -> u32 {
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
fn units(w: &mut Writer) -> u32 {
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
mod tests {
    use super::*;

    /// A 5 m wall with a 900 by 2100 door in it, as in the head-to-head test (decision 0031).
    fn sample() -> Building {
        Building {
            name: "Test building".into(),
            storey: "Ground floor".into(),
            time_stamp: "2026-12-13T00:00:00".into(),
            walls: vec![Wall {
                object: None,
                name: "Wall".into(),
                type_name: "Wall".into(),
                start: [0.0, 0.0],
                end: [5000.0, 0.0],
                base: 0.0,
                height: 2700.0,
                thickness: 230.0,
                is_external: Some(true),
                footprint: None,
                layers: Vec::new(),
                load_bearing: None,
                layer_offset: None,
                openings: vec![Opening {
                    object: None,
                    along: 2050.0,
                    width: 900.0,
                    sill: 0.0,
                    height: 2100.0,
                    door: Some("Door".into()),
                    hinge_left: true,
                    window: None,
                }],
            }],
        }
    }

    /// Every `#n` that appears in an entity's arguments is the number of an entity in the file.
    fn references_resolve(text: &str) -> bool {
        let numbers = |s: &str| -> Vec<String> {
            s.split('#')
                .skip(1)
                .map(|rest| rest.chars().take_while(char::is_ascii_digit).collect())
                .collect()
        };
        let lines: Vec<&str> = text.lines().filter(|l| l.starts_with('#')).collect();
        let defined: Vec<String> = lines
            .iter()
            .map(|l| l[1..l.find('=').unwrap_or(1)].to_owned())
            .collect();
        lines.iter().all(|l| {
            let body = &l[l.find('=').unwrap_or(0)..];
            numbers(body).iter().all(|n| defined.contains(n))
        })
    }

    #[test]
    fn a_wall_with_a_door_writes_every_entity_it_needs() {
        let text = reference_view(&sample());
        for entity in [
            "IFCPROJECT",
            "IFCSITE",
            "IFCBUILDING(",
            "IFCBUILDINGSTOREY",
            "IFCWALL(",
            "IFCOPENINGELEMENT",
            "IFCDOOR",
            "IFCRELVOIDSELEMENT",
            "IFCRELFILLSELEMENT",
            "IFCRELCONTAINEDINSPATIALSTRUCTURE",
            "IFCEXTRUDEDAREASOLID",
        ] {
            assert!(text.contains(entity), "missing {entity}");
        }
        assert!(text.contains("FILE_SCHEMA(('IFC4X3_ADD2'));"));
        assert!(text.contains("=IFCGEOMETRICREPRESENTATIONCONTEXT("));
    }

    #[test]
    fn every_wall_and_door_has_its_type_and_a_relation_to_it() {
        let text = reference_view(&sample());
        assert_eq!(text.matches("=IFCWALLTYPE(").count(), 1);
        assert_eq!(text.matches("=IFCDOORTYPE(").count(), 1);
        // One relation for the wall, one for the door.
        assert_eq!(text.matches("=IFCRELDEFINESBYTYPE(").count(), 2);
        assert!(text.contains(",$,$,$,(#"), "a relation lists its objects");
        // The door type carries the door's operation.
        let door_type = text
            .lines()
            .find(|l| l.contains("=IFCDOORTYPE("))
            .expect("a door type");
        assert!(door_type.contains(".SINGLE_SWING_LEFT."), "{door_type}");
    }

    #[test]
    fn every_reference_points_at_an_entity_in_the_file() {
        assert!(references_resolve(&reference_view(&sample())));
    }

    #[test]
    fn a_wall_has_its_axis_line_and_its_body_in_their_own_contexts() {
        let text = reference_view(&sample());
        let line = |start: &str| {
            text.lines()
                .find(|l| l.contains(start))
                .unwrap_or_else(|| panic!("no {start}"))
        };
        let number = |l: &str| l[..l.find('=').expect("numbered")].to_owned();
        let axis_context = number(line("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis'"));
        let axis = line("'Axis','Curve2D'");
        assert!(axis.contains(&format!("({axis_context},")), "{axis}");
        // The line runs the wall's 5 m along its own x.
        let item = axis.rsplit_once("(#").expect("an item").1;
        let item = item.trim_end_matches("));");
        assert!(text.contains(&format!("#{item}=IFCPOLYLINE(")), "{axis}");
        assert!(text.contains("IFCCARTESIANPOINT((5000.,0.))"));
        let body_context = number(line("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body'"));
        for shape in text.lines().filter(|l| l.contains("'Body','SweptSolid'")) {
            assert!(shape.contains(&format!("({body_context},")), "{shape}");
        }
    }

    #[test]
    fn the_door_is_as_wide_and_high_as_its_opening() {
        let text = reference_view(&sample());
        let door = text
            .lines()
            .find(|l| l.contains("=IFCDOOR("))
            .unwrap_or_default();
        assert!(door.contains(",2100.,900.,.DOOR.,"), "{door}");
    }

    #[test]
    fn the_hinge_side_sets_the_door_operation_type() {
        let mut building = sample();
        building.walls[0].openings[0].hinge_left = false;
        let text = reference_view(&building);
        assert!(text.contains(".DOOR.,.SINGLE_SWING_RIGHT.,$"));
        assert!(!text.contains("SINGLE_SWING_LEFT"));
    }

    #[test]
    fn the_storey_takes_its_own_name() {
        let mut building = sample();
        building.storey = "Level 1".into();
        let text = reference_view(&building);
        let storey = text
            .lines()
            .find(|l| l.contains("=IFCBUILDINGSTOREY("))
            .unwrap_or_default();
        assert!(storey.contains("'Level 1'"), "{storey}");
    }

    #[test]
    fn global_ids_are_22_characters_and_start_low() {
        for n in 0..500 {
            let id = guid(n);
            assert_eq!(id.len(), 22);
            assert!(id.chars().next().is_some_and(|c| c <= '3'));
        }
        assert_ne!(guid(1), guid(2));
    }

    #[test]
    fn a_zero_length_wall_still_writes() {
        let mut building = sample();
        building.walls[0].end = building.walls[0].start;
        let text = reference_view(&building);
        assert!(text.contains("=IFCWALL("));
    }

    /// The placement argument (the sixth) of the entity on the first line that starts with `kind`.
    fn placement_of(text: &str, kind: &str) -> String {
        let line = text.lines().find(|l| l.contains(kind)).unwrap_or_default();
        line.split(',').nth(5).unwrap_or_default().to_owned()
    }

    #[test]
    fn an_opening_is_placed_in_its_wall() {
        let text = reference_view(&sample());
        let wall_placement = placement_of(&text, "=IFCWALL(");
        let opening_placement = placement_of(&text, "=IFCOPENINGELEMENT(");
        let definition = |id: &str| {
            text.lines()
                .find(|l| l.starts_with(&format!("{id}=")))
                .unwrap_or_default()
        };
        assert!(
            definition(&wall_placement).contains("=IFCLOCALPLACEMENT($,")
                || definition(&wall_placement).contains("=IFCLOCALPLACEMENT(#")
        );
        assert!(
            definition(&opening_placement)
                .contains(&format!("=IFCLOCALPLACEMENT({wall_placement},"))
        );
    }

    #[test]
    fn a_footprint_wall_is_written_as_exact_curves_and_an_arc_as_rational() {
        // A straight edge, then a quarter-circle arc of radius 100 (rational, weights 1, √2/2, 1).
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let line = Nurbs {
            degree: 1,
            knots: vec![0.0, 0.0, 1.0, 1.0],
            points: vec![[0.0, 0.0], [1000.0, 0.0]],
            weights: vec![1.0, 1.0],
        };
        let arc = Nurbs {
            degree: 2,
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            points: vec![[1000.0, 0.0], [1100.0, 100.0], [1000.0, 200.0]],
            weights: vec![1.0, s, 1.0],
        };
        let mut building = sample();
        building.walls[0].footprint = Some(Footprint {
            curves: vec![line, arc],
        });
        let text = reference_view(&building);
        assert!(text.contains("=IFCCOMPOSITECURVE("), "{text}");
        // The straight edge is a plain polyline; only the arc is a (rational) B-spline.
        assert!(text.contains("=IFCPOLYLINE("), "{text}");
        assert!(!text.contains("=IFCBSPLINECURVEWITHKNOTS("), "{text}");
        assert!(
            text.contains("=IFCRATIONALBSPLINECURVEWITHKNOTS("),
            "{text}"
        );
        assert!(text.contains("=IFCARBITRARYCLOSEDPROFILEDEF("), "{text}");
        assert!(references_resolve(&text), "a reference points nowhere");
    }

    #[test]
    fn walls_of_one_type_share_one_wall_type_named_after_it() {
        let mut building = sample();
        let mut second = building.walls[0].clone();
        second.name = "Wall 2".into();
        second.start = [5000.0, 0.0];
        second.end = [5000.0, 3000.0];
        second.openings.clear();
        building.walls.push(second);
        let text = reference_view(&building);
        assert_eq!(text.matches("=IFCWALLTYPE(").count(), 1, "{text}");
        assert!(
            text.contains("=IFCWALLTYPE('") && text.contains(",'Wall',"),
            "{text}"
        );
        assert_eq!(text.matches("=IFCWALL(").count(), 2);
        // Each wall and the door is related to its type: two walls and one door.
        assert_eq!(text.matches("=IFCRELDEFINESBYTYPE(").count(), 3, "{text}");
    }

    #[test]
    fn the_units_cover_length_area_volume_and_plane_angle() {
        let text = reference_view(&sample());
        assert_eq!(text.matches("=IFCSIUNIT(").count(), 4, "{text}");
        for unit in ["LENGTHUNIT", "AREAUNIT", "VOLUMEUNIT", "PLANEANGLEUNIT"] {
            assert!(text.contains(&format!(".{unit}.")), "{unit} missing");
        }
    }

    #[test]
    fn the_header_takes_the_callers_time_and_claims_no_view() {
        let text = reference_view(&sample());
        assert!(
            text.contains("FILE_NAME('curva.ifc','2026-12-13T00:00:00'"),
            "{text}"
        );
        assert!(!text.contains("ReferenceView"), "{text}");
        let mut later = sample();
        later.time_stamp = "2027-01-01T00:00:00".into();
        assert!(reference_view(&later).contains("'2027-01-01T00:00:00'"));
    }

    #[test]
    fn walls_and_doors_carry_is_external() {
        let text = reference_view(&sample());
        assert_eq!(text.matches("=IFCPROPERTYSET(").count(), 2);
        assert!(text.contains("'Pset_WallCommon'"));
        assert!(text.contains("'Pset_DoorCommon'"));
        assert!(text.contains("'IsExternal',$,IFCBOOLEAN(.T.),$"));
        assert_eq!(text.matches("=IFCRELDEFINESBYPROPERTIES(").count(), 2);
    }

    #[test]
    fn an_unknown_external_flag_writes_no_property_set() {
        let mut building = sample();
        building.walls[0].is_external = None;
        let text = reference_view(&building);
        assert!(!text.contains("'IsExternal'"), "{text}");
        assert!(!text.contains("'Pset_WallCommon'"), "{text}");
        assert!(!text.contains("'Pset_DoorCommon'"), "{text}");
    }
}

#[cfg(test)]
mod layer_readback;

#[cfg(test)]
mod object_id_tests {
    use super::*;

    #[test]
    fn an_object_gives_the_same_id_every_time_and_a_copy_another() {
        let mut first = Ids::default();
        let mut second = Ids::default();
        assert_eq!(first.of_object(Some(7)), second.of_object(Some(7)));
        assert_ne!(first.of_object(Some(7)), first.of_object(Some(8)));
    }

    #[test]
    fn an_object_id_never_meets_a_counter_id() {
        let mut counter = Ids::default();
        let mut by_object = Ids::default();
        let counted: Vec<String> = (0..64).map(|_| counter.next()).collect();
        for id in 0..64 {
            assert!(!counted.contains(&by_object.of_object(Some(id))));
        }
    }

    #[test]
    fn without_an_object_the_counter_gives_the_id() {
        let mut counter = Ids::default();
        let mut other = Ids::default();
        assert_eq!(counter.of_object(None), other.next());
    }
}

#[cfg(test)]
mod document_salt_tests {
    use super::*;

    #[test]
    fn one_object_in_two_documents_gets_two_ids() {
        assert_ne!(
            Ids::for_document("a").of_object(Some(12)),
            Ids::for_document("b").of_object(Some(12))
        );
    }

    #[test]
    fn one_object_in_one_document_gets_one_id_every_time() {
        assert_eq!(
            Ids::for_document("a").of_object(Some(12)),
            Ids::for_document("a").of_object(Some(12))
        );
    }
}
