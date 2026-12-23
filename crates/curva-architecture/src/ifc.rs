//! A drawn building as IFC (`curva-ifc`, spec `docs/specs/ifc-writer-port.md` §3). Each wall is
//! OPO's joined outline with no door cut in it (`build_scene` with no placements), so the corners
//! and T junctions are the ones on screen. Each door becomes an opening in the wall it is in.
//!
//! Written without a build (the holding rule): it is checked only when it compiles and its tests
//! run.

use crate::convert::MM;
use crate::doors::{self, DoorSize, is_opening};
use crate::levels::values_on_level;
use crate::members::{BEAM_TYPE, COLUMN_TYPE};
use crate::slabs::SLAB_TYPE;
use crate::walls::{self, Detail, DoorPlacement, Run, WALL_TYPE, WallError, failed};
use crate::windows::{Kind, WINDOW_TYPE};
use curva_document::opo::PATH;
use curva_document::{Document, Shape};
use curva_ifc::{Building, Footprint, Layer, Nurbs, Opening, Slab, Wall, Window};
use opo_engine::{Body as OpoBody, Evaluated, NurbsCurve, Placement, build_scene};
use serde_json::{Map, Value};

/// The drawn walls and doors as an IFC building on one storey. `runs` are the walls' corners in
/// millimetres, as [`walls::build_runs`] takes them; `doors` name their wall by the position of
/// its straight piece in `runs` (as [`DoorPlacement::wall`] does).
///
/// # Errors
/// As [`walls::build_runs`] for the walls and doors; and when a wall is not one straight
/// extrusion or has a hole, so its outline is not one plain boundary.
pub fn building(
    name: &str,
    storey: &str,
    time_stamp: &str,
    runs: &[Run],
    doors: &[DoorPlacement],
    detail: Detail,
) -> Result<Building, WallError> {
    building_of(
        name,
        storey,
        time_stamp,
        runs,
        doors,
        detail,
        ProductIds::default(),
    )
}

/// The document ids of the walls (one per run) and of the doors (one per door), so each product is
/// given its object's identity and its own fields.
#[derive(Default, Clone, Copy)]
pub(crate) struct ProductIds<'a> {
    /// The id of each wall, by its run.
    pub walls: &'a [u64],
    /// The id of each door or window, by its place in the doors.
    pub doors: &'a [u64],
}

/// As [`building`], with the document ids of the walls and doors.
pub(crate) fn building_of(
    name: &str,
    storey: &str,
    time_stamp: &str,
    runs: &[Run],
    doors: &[DoorPlacement],
    detail: Detail,
    ids: ProductIds<'_>,
) -> Result<Building, WallError> {
    let (paths, bases, counted, lifts) = walls::pieces(runs);
    let (library, wall) = walls::wall_type()?;
    let evaluated = paths
        .iter()
        .map(|(path, values)| {
            let mut inputs = Map::new();
            inputs.insert("path".into(), Value::clone(path));
            wall.evaluate(library, values, &inputs, None)
                .map_err(failed)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let refs: Vec<_> = evaluated.iter().collect();
    // No doors cut: the walls as OPO joins them, which is what the outlines are taken from.
    let no_doors: Vec<Placement<'_, '_>> = Vec::new();
    let scene = build_scene(&refs, &no_doors, detail.lod()).map_err(failed)?;
    let (door_objects, _placed) = doors::evaluate(doors, &counted, &evaluated)?;
    // Each run is one wall of the document; its pieces are its segments, counted in order.
    let run_of_piece: Vec<usize> = runs
        .iter()
        .enumerate()
        .flat_map(|(r, run)| std::iter::repeat_n(r, run.0.len().saturating_sub(1)))
        .collect();
    let mut built = Vec::new();
    // The layer sets of walls that have a type of their own, in the order they first appear.
    let mut own_types: Vec<Value> = Vec::new();
    for (k, piece) in counted.iter().enumerate() {
        let Some((i, a, b, _flip)) = *piece else {
            continue;
        };
        let object = scene
            .walls
            .get(i)
            .ok_or_else(|| WallError("a wall is missing from the scene".into()))?;
        let (footprint, direction) = footprint_of(&object.body, a, b)?;
        // The wall type's own total (OPO's `sum(layers.thickness)`, metres), not the footprint's
        // width: a mitred corner, a T or a curve would make that width wrong.
        let thickness = evaluated[i]
            .value("total_thickness")
            .map_err(failed)?
            .as_f64()
            .ok_or_else(|| WallError("the wall type has no total thickness".into()))?
            * MM;
        let openings = openings_of(k, doors, &door_objects, ids.doors)?;
        let values = &paths[i].1;
        built.push(Wall {
            name: format!("Wall {}", built.len() + 1),
            type_name: wall_type_name(values, &mut own_types),
            start: [a[0] * MM, a[1] * MM],
            end: [b[0] * MM, b[1] * MM],
            base: bases[i] + lifts[i],
            height: direction[2] * MM,
            thickness,
            openings,
            is_external: values.get("is_external").and_then(Value::as_bool),
            footprint: Some(footprint),
            layers: wall_layers(values),
            load_bearing: values.get("load_bearing").and_then(Value::as_bool),
            layer_offset: layer_offset(values, thickness),
            object: run_of_piece.get(k).and_then(|r| ids.walls.get(*r)).copied(),
        });
    }
    Ok(Building {
        name: name.into(),
        storey: storey.into(),
        walls: built,
        time_stamp: time_stamp.into(),
    })
}

/// One OPO curve in the wall's own plan frame, in millimetres: x along the wall from its drawn start
/// `a` (metres) in direction `u`, y across it to the left. Degree, knots and weights are kept, so
/// arcs stay exact.
fn in_wall(c: &NurbsCurve, a: [f64; 2], u: [f64; 2]) -> Nurbs {
    let points = c
        .points
        .iter()
        .map(|p| {
            let (dx, dy) = (p[0] - a[0], p[1] - a[1]);
            [(dx * u[0] + dy * u[1]) * MM, (dy * u[0] - dx * u[1]) * MM]
        })
        .collect();
    Nurbs {
        degree: c.degree,
        knots: c.knots.clone(),
        points,
        weights: c.weights.clone(),
    }
}

/// Whether an IFC door's hinge is on the left, from Curva's hinge flag. The door object's own
/// operation expression reads its default flip (left), because Curva mirrors the door's geometry
/// itself (doors.rs: `sx`), so the flag is the source. Unflipped, the hinge is at the object's
/// negative x, which is the left (`SINGLE_SWING_LEFT`, as OPO's door fixtures write it).
fn hinge_left(hinge_flipped: bool) -> bool {
    !hinge_flipped
}

/// The lowest and highest value of one coordinate of a set of points (zero, zero when empty).
fn bounds(points: &[[f64; 3]], axis: usize) -> (f64, f64) {
    let lo = points.iter().map(|p| p[axis]).fold(f64::INFINITY, f64::min);
    let hi = points
        .iter()
        .map(|p| p[axis])
        .fold(f64::NEG_INFINITY, f64::max);
    if lo.is_finite() { (lo, hi) } else { (0.0, 0.0) }
}

/// What an export wrote: the IFC file, as bytes, and what the document had that the file leaves
/// out, one line each (so the caller can tell the user without guessing).
#[derive(Clone, Debug, PartialEq)]
pub struct Export {
    /// The IFC 4.3 file, STEP text in UTF-8.
    pub bytes: Vec<u8>,
    /// Each thing in the document the file does not contain, and why.
    pub left_out: Vec<String>,
}

/// The walls and doors of a document, as [`building`] takes them.
struct Exported {
    runs: Vec<Run>,
    doors: Vec<DoorPlacement>,
    wall_ids: Vec<u64>,
    door_ids: Vec<u64>,
    /// The level each run stands on.
    on: Vec<Option<u64>>,
    /// The slabs, each with the level it is on.
    slabs: Vec<(Option<u64>, Slab)>,
    /// The columns and beams, each with the level it is on.
    members: Vec<(Option<u64>, curva_ifc::Member)>,
    /// The spaces, each with the level it is on.
    spaces: Vec<(Option<u64>, curva_ifc::Space)>,
    left_out: Vec<String>,
}

/// The document's walls, slabs and the doors and windows in them as an IFC file, one storey for each level. Walls and doors are
/// read the way the builder reads them (the same paths, settings and piece counts), so the file
/// matches what is on screen. Anything else in the document is left out and listed. `time_stamp`
/// is the file's creation time (ISO 8601), from the caller.
///
/// # Errors
/// As [`building`] for the walls, doors and windows.
/// The walls, doors and windows the export writes, as [`building`] takes them, and what is left out.
fn exported(doc: &Document) -> Exported {
    let mut left_out = Vec::new();
    // The building is made in millimetres; the model may be in another unit.
    let unit = doc.state().unit.millimetres();
    let mut runs: Vec<Run> = Vec::new();
    let mut wall_ids = Vec::new();
    // The level each run stands on.
    let mut on = Vec::new();
    let mut slabs = Vec::new();
    let mut members = Vec::new();
    let mut spaces = Vec::new();
    // The layer sets of slabs that have their own.
    let mut slab_layers = Vec::new();
    for object in &doc.state().objects {
        let id = object.id;
        match &object.shape {
            Shape::Opo(o) if o.opo_type == WALL_TYPE => match o.inputs.get(PATH) {
                Some(path) if path.len() >= 2 => {
                    wall_ids.push(id);
                    let path: Vec<[f64; 3]> = path.iter().map(|p| p.map(|c| c * unit)).collect();
                    let levels = &doc.state().levels;
                    let values = values_on_level(levels, unit, o.level, &o.values, path[0][2]);
                    runs.push(walls::run_of(path, &values));
                    on.push(o.level.map(|l| l.id));
                }
                _ => left_out.push(format!("wall {id}: it has no path, so it is left out")),
            },
            Shape::Opo(o) if o.opo_type == SLAB_TYPE => {
                match crate::ifc_slabs::slab(o, unit, slabs.len() + 1, &mut slab_layers) {
                    Ok(mut slab) => {
                        slab.object = Some(id);
                        slabs.push((o.level.map(|l| l.id), slab));
                    }
                    Err(e) => left_out.push(format!("slab {id}: {e}, so it is left out")),
                }
            }
            _ if crate::ifc_spaces::is_label(object) => match crate::ifc_spaces::space_of(doc, object, unit) {
                Ok(space) => spaces.push(space),
                Err(why) => left_out.push(format!("space {id}: {why}, so it is left out")),
            },
            Shape::Opo(o) if o.opo_type == COLUMN_TYPE || o.opo_type == BEAM_TYPE => {
                match crate::ifc_members::member_of(o, id, unit) {
                    Ok(member) => members.push((o.level.map(|l| l.id), member)),
                    Err(why) => left_out.push(format!("member {id}: {why}, so it is left out")),
                }
            }
            // Doors and windows are written inside their walls below.
            Shape::Opo(o) if is_opening(&o.opo_type) => {}
            Shape::Opo(o) => left_out.push(format!(
                "object {id}: OPO type \"{}\" is not a wall, slab, door or window, so it is left out",
                o.opo_type
            )),
            _ => left_out.push(format!(
                "object {id}: not a wall, slab, door or window (lines, bodies, text and the like), so it is left out"
            )),
        }
    }
    let (doors, door_ids) = doors_of(doc, &runs, &wall_ids, &mut left_out);
    Exported {
        runs,
        doors,
        wall_ids,
        door_ids,
        on,
        slabs,
        members,
        spaces,
        left_out,
    }
}

/// Each door and window, in the piece of its wall it sits in; `runs` and `wall_ids` are the exported walls.
/// A door that cannot be placed goes in `left_out`.
fn doors_of(
    doc: &Document,
    runs: &[Run],
    wall_ids: &[u64],
    left_out: &mut Vec<String>,
) -> (Vec<DoorPlacement>, Vec<u64>) {
    let unit = doc.state().unit.millimetres();
    let mut doors = Vec::new();
    let mut door_ids = Vec::new();
    // The piece numbers count as the walls' pieces do: each wall's segments in order, after the
    // walls before it.
    let mut first_piece = 0;
    let mut piece_of_wall: Vec<(u64, usize)> = Vec::new();
    for (k, id) in wall_ids.iter().enumerate() {
        piece_of_wall.push((*id, first_piece));
        first_piece += runs[k].0.len() - 1;
    }
    for object in &doc.state().objects {
        let Shape::Opo(o) = &object.shape else {
            continue;
        };
        if !is_opening(&o.opo_type) {
            continue;
        }
        let id = object.id;
        let noun = if o.opo_type == WINDOW_TYPE {
            "window"
        } else {
            "door"
        };
        let Some(host) = o.host else {
            left_out.push(format!(
                "{noun} {id}: it is not in a wall, so it is left out"
            ));
            continue;
        };
        let Some(&(_, base)) = piece_of_wall.iter().find(|(w, _)| *w == host.wall) else {
            left_out.push(format!(
                "{noun} {id}: its wall is not exported, so it is left out"
            ));
            continue;
        };
        let k = wall_ids.iter().position(|w| *w == host.wall).unwrap_or(0);
        let Some((piece, at)) = crate::builder::piece_at(&runs[k].0, host.distance * unit) else {
            left_out.push(format!(
                "{noun} {id}: it lies outside its wall, so it is left out"
            ));
            continue;
        };
        door_ids.push(id);
        doors.push(DoorPlacement {
            wall: base + piece,
            at,
            hinge_flipped: host.hinge_flipped,
            swing_flipped: host.swing_flipped,
            size: DoorSize::of(&o.opo_type, &o.values),
        });
    }
    (doors, door_ids)
}

/// The IFC file of the document, as the export writes it.
///
/// # Errors
/// As [`building`] for the walls and doors.
pub fn export(doc: &Document, time_stamp: &str) -> Result<Export, WallError> {
    let Exported {
        runs,
        doors,
        wall_ids,
        door_ids,
        on,
        slabs,
        members,
        spaces,
        left_out,
    } = exported(doc);
    let built = building_of(
        "Curva model",
        "Ground floor",
        time_stamp,
        &runs,
        &doors,
        Detail::default(),
        ProductIds {
            walls: &wall_ids,
            doors: &door_ids,
        },
    )?;
    let state = doc.state();
    let unit = state.unit.millimetres();
    let others = crate::ifc_storeys::Others {
        slabs,
        members,
        spaces,
        fields: crate::ifc_fields::fields_of(doc),
        document: doc.document_id().to_owned(),
    };
    let file = crate::ifc_storeys::file(&state.levels, unit, built, &runs, &on, others);
    Ok(Export {
        bytes: file.into_bytes(),
        left_out,
    })
}

/// Whether this is a window, not a door.
fn is_window(door: &DoorPlacement) -> bool {
    matches!(door.size.kind, Kind::Window(_))
}

/// The number of panels of the window type, when a window keeps none of its own.
const TYPE_PANELS: u8 = 2;

/// The openings a wall gets from the doors and windows placed in it: each one's void, in
/// millimetres. Doors and windows are each numbered in order.
fn openings_of(
    k: usize,
    doors: &[DoorPlacement],
    door_objects: &[Evaluated<'static>],
    door_ids: &[u64],
) -> Result<Vec<Opening>, WallError> {
    let mut openings = Vec::new();
    for (j, door) in doors.iter().enumerate() {
        if door.wall != k {
            continue;
        }
        let mut void = Vec::new();
        if let Some(body) = door_objects[j].void().map_err(failed)? {
            doors::body_points(&body, &mut void);
        }
        let (x_lo, x_hi) = bounds(&void, 0);
        let (z_lo, z_hi) = bounds(&void, 2);
        let width = (x_hi - x_lo) * MM;
        // Which door, or which window, this is.
        let number = doors[..=j]
            .iter()
            .filter(|other| is_window(other) == is_window(door))
            .count();
        let window = match door.size.kind {
            Kind::Door => None,
            Kind::Window(window) => Some(Window {
                name: format!("Window {number}"),
                panels: window.panels.unwrap_or(TYPE_PANELS),
            }),
        };
        openings.push(Opening {
            // `at` is the door's middle, from the start of its piece as drawn (millimetres).
            along: door.at - width / 2.0,
            width,
            sill: z_lo * MM,
            height: (z_hi - z_lo) * MM,
            door: window.is_none().then(|| format!("Door {number}")),
            hinge_left: hinge_left(door.hinge_flipped),
            window,
            object: door_ids.get(j).copied(),
        });
    }
    Ok(openings)
}

/// A wall's plain outline in its own plan frame, and its extrusion direction (metres). Fails for
/// a wall that is not one straight-up extrusion without holes.
/// The layers of a wall's type, in the order the type gives them (front to back, as OPO keeps
/// them), in millimetres. Empty when the wall has no layers, or when one is missing its material or
/// thickness: nothing is guessed for it.
fn wall_layers(values: &Map<String, Value>) -> Vec<Layer> {
    let Some(layers) = values.get("layers").and_then(Value::as_array) else {
        return Vec::new();
    };
    layers
        .iter()
        .map(|layer| {
            let material = layer.get("material").and_then(Value::as_str)?;
            let thickness = layer.get("thickness").and_then(Value::as_f64)?;
            Some(Layer {
                material: material.to_owned(),
                thickness: thickness * MM,
            })
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// The distance in millimetres from the wall's path to its front face (the left face as drawn),
/// positive to the left, for the wall's location line. The layers run from the front face toward
/// the right. A core line needs the type's core layer (the first with `core`) to place it; without
/// one, or for a line that is not known, there is no offset (`None`): the wall then gets no layer
/// set usage rather than a guessed one.
fn layer_offset(values: &Map<String, Value>, thickness: f64) -> Option<f64> {
    let core = || -> Option<(f64, f64)> {
        let mut before = 0.0;
        for layer in values.get("layers")?.as_array()? {
            let t = layer.get("thickness")?.as_f64()? * MM;
            if layer.get("core").and_then(Value::as_bool) == Some(true) {
                return Some((before, t));
            }
            before += t;
        }
        None
    };
    match values.get("location_line")?.as_str()? {
        "wall_centre" => Some(thickness / 2.0),
        "finish_left" => Some(0.0),
        "finish_right" => Some(thickness),
        "core_centre" => core().map(|(before, t)| before + t / 2.0),
        "core_left" => core().map(|(before, _)| before),
        "core_right" => core().map(|(before, t)| before + t),
        _ => None,
    }
}

/// The IFC wall type's name for a wall with these values: the library type whose layers the wall
/// has; the default wall type's name when it has no layers; else a type of its own for its layers,
/// numbered in the order such walls appear.
fn wall_type_name(values: &Map<String, Value>, own: &mut Vec<Value>) -> String {
    let Some(layers) = values.get("layers") else {
        return walls::WALL_TYPE_NAME.into();
    };
    // The build-up every wall starts with is the default wall type's, whatever the library holds.
    if *layers == crate::wall_types::default_build_up() {
        return walls::WALL_TYPE_NAME.into();
    }
    let library = crate::wall_types::wall_types()
        .into_iter()
        .skip(1)
        .find(|t| t.values.get("layers") == Some(layers));
    if let Some(library) = library {
        return library.name;
    }
    let n = match own.iter().position(|l| l == layers) {
        Some(n) => n,
        None => {
            own.push(layers.clone());
            own.len() - 1
        }
    };
    format!("{} (custom {})", walls::WALL_TYPE_NAME, n + 1)
}

fn footprint_of(
    body: &OpoBody,
    a: [f64; 2],
    b: [f64; 2],
) -> Result<(Footprint, [f64; 3]), WallError> {
    let OpoBody::Extrusion {
        outer,
        holes,
        direction,
    } = body
    else {
        return Err(WallError(
            "a wall is not one extrusion, so it has no plain outline".into(),
        ));
    };
    if !holes.is_empty() {
        return Err(WallError("a wall with a hole has no plain outline".into()));
    }
    if direction[0] != 0.0 || direction[1] != 0.0 || direction[2] <= 0.0 {
        return Err(WallError("a wall is not extruded straight up".into()));
    }
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let footprint = Footprint {
        curves: outer.0.iter().map(|c| in_wall(c, a, u)).collect(),
    };
    Ok((footprint, *direction))
}

#[cfg(test)]
#[path = "ifc_tests/tests.rs"]
mod tests;

/// What a library wall type gives its IFC wall: layers, the offset of its layers, and its flags.
#[cfg(test)]
#[path = "ifc_tests/type_layers_tests.rs"]
mod type_layers_tests;
