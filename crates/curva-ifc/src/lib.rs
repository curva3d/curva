//! IFC 4.3 files written by Curva (decision 0031), in the Reference View: a building's storey with
//! its walls, the openings cut in them, and the doors that fill the openings. Curva writes the file
//! itself; IFClite reads it back as a cross-check (test-only, never shipped).
//!
//! Lengths are in millimetres, as the file's units say. Angles are not used: a wall is a straight
//! line in plan, from `start` to `end`, standing on `base` and rising `height`.
//!
//! Not yet written: property sets (`Pset_WallCommon`, `Pset_DoorCommon`), exact curved geometry,
//! and wall types. Those are the later steps of #1064.

mod guid;
mod profile;
mod step;
mod wall_parts;
pub use wall_parts::WallLayer;

use step::{Arg, Writer};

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
    /// The wall's layers from its face on the left of the drawn line to the right, each with its
    /// material. Empty writes no material layer set.
    pub layers: Vec<WallLayer>,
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

/// An opening in a wall, and the door that fills it, if any.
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
    let contexts = wall_parts::sub_contexts(&mut w, context);
    let units = units(&mut w);
    let (storey_placement, storey) =
        spatial_tree(&mut w, &mut ids, building, context, world, units);

    let contained = write_walls(
        &mut w,
        &mut ids,
        building,
        context,
        &contexts,
        storey_placement,
    );
    relate_contained(&mut w, &mut ids, storey, &contained);
    w.file(&header(&building.time_stamp))
}

/// Writes each wall with its openings and doors. Returns the elements the storey contains: the
/// walls and the doors.
fn write_walls(
    w: &mut Writer,
    ids: &mut Ids,
    building: &Building,
    context: u32,
    contexts: &wall_parts::Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    let mut contained = Vec::new();
    // One IFCWALLTYPE per wall type name, shared by every wall of that type.
    let mut types: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
    let mut materials = wall_parts::Materials::default();
    for wall in &building.walls {
        let is_new_type = !types.contains_key(wall.type_name.as_str());
        let wall_type = *types.entry(wall.type_name.as_str()).or_insert_with(|| {
            type_object(
                w,
                ids,
                "IFCWALLTYPE",
                &wall.type_name,
                &[Arg::Enum("STANDARD")],
            )
        });
        let usage = if wall.layers.is_empty() {
            None
        } else {
            Some(materials.set_and_usage(w, &wall.layers))
        };
        if let (true, Some((set, _))) = (is_new_type, usage) {
            wall_parts::relate_material(w, ids, &[wall_type], set);
        }
        let (wall_id, wall_placement) =
            write_wall(w, ids, wall, wall_type, contexts, storey_placement);
        if let Some((_, usage)) = usage {
            wall_parts::relate_material(w, ids, &[wall_id], usage);
        }
        contained.push(wall_id);
        if let Some(external) = wall.is_external {
            property_set(w, ids, "Pset_WallCommon", external, &[wall_id]);
        }
        for opening in &wall.openings {
            let (void, door) = write_opening(w, ids, wall, opening, context, wall_placement);
            relate_void(w, ids, wall_id, void);
            if let Some(door) = door {
                relate_fill(w, ids, void, door);
                contained.push(door);
                if let Some(external) = wall.is_external {
                    property_set(w, ids, "Pset_DoorCommon", external, &[door]);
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
}

impl Ids {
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

/// A property set with one `IsExternal` flag, given to the objects (`Pset_WallCommon` for a wall,
/// `Pset_DoorCommon` for a door).
fn property_set(w: &mut Writer, ids: &mut Ids, name: &str, is_external: bool, objects: &[u32]) {
    let flag = if is_external { "T" } else { "F" };
    let value = w.add(
        "IFCPROPERTYSINGLEVALUE",
        &[
            Arg::Text("IsExternal".into()),
            Arg::Nil,
            Arg::Typed("IFCBOOLEAN", Box::new(Arg::Enum(flag))),
            Arg::Nil,
        ],
    );
    let set_id = ids.next();
    let set = w.add(
        "IFCPROPERTYSET",
        &[
            Arg::Text(set_id),
            Arg::Nil,
            Arg::Text(name.to_owned()),
            Arg::Nil,
            Arg::List(vec![Arg::Ref(value)]),
        ],
    );
    let g = ids.next();
    let objects: Vec<Arg> = objects.iter().map(|&id| Arg::Ref(id)).collect();
    w.add(
        "IFCRELDEFINESBYPROPERTIES",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(objects),
            Arg::Ref(set),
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
    contexts: &wall_parts::Contexts,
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
    let shape = wall_parts::wall_shape(w, contexts, body, length);
    let g = ids.next();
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

/// An opening's void and, when a door fills it, the door. Returns (void, door).
fn write_opening(
    w: &mut Writer,
    ids: &mut Ids,
    wall: &Wall,
    opening: &Opening,
    context: u32,
    wall_placement: u32,
) -> (u32, Option<u32>) {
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
    let door = opening
        .door
        .as_ref()
        .map(|name| write_door(w, ids, name, opening, context, placement));
    (void, door)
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
    let g = ids.next();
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

/// The product's shape: one body item in the model's context.
fn product_shape(w: &mut Writer, context: u32, item: u32) -> u32 {
    let rep = w.add(
        "IFCSHAPEREPRESENTATION",
        &[
            Arg::Ref(context),
            Arg::Text("Body".into()),
            Arg::Text("SweptSolid".into()),
            Arg::List(vec![Arg::Ref(item)]),
        ],
    );
    w.add(
        "IFCPRODUCTDEFINITIONSHAPE",
        &[Arg::Nil, Arg::Nil, Arg::List(vec![Arg::Ref(rep)])],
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

/// The project, its site, building and storey, and what aggregates what. Returns the storey's
/// placement and the storey.
fn spatial_tree(
    w: &mut Writer,
    ids: &mut Ids,
    building: &Building,
    context: u32,
    world: u32,
    units: u32,
) -> (u32, u32) {
    let project_id = ids.next();
    let project = w.add(
        "IFCPROJECT",
        &[
            Arg::Text(project_id),
            Arg::Nil,
            Arg::Text(building.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::List(vec![Arg::Ref(context)]),
            Arg::Ref(units),
        ],
    );
    let site_placement = local_placement(w, None, world);
    let site = spatial(w, ids, "IFCSITE", "Site", site_placement, &[]);
    let building_placement = local_placement(w, Some(site_placement), world);
    let building_id = spatial(
        w,
        ids,
        "IFCBUILDING",
        &building.name,
        building_placement,
        &[],
    );
    let storey_placement = local_placement(w, Some(building_placement), world);
    let storey = spatial(
        w,
        ids,
        "IFCBUILDINGSTOREY",
        &building.storey,
        storey_placement,
        &[Arg::Real(0.0)],
    );
    relate(w, ids, "IFCRELAGGREGATES", project, &[site]);
    relate(w, ids, "IFCRELAGGREGATES", site, &[building_id]);
    relate(w, ids, "IFCRELAGGREGATES", building_id, &[storey]);
    (storey_placement, storey)
}

#[cfg(test)]
mod tests;
