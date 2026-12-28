//! A drawn building as IFC (`curva-ifc`, spec `docs/specs/ifc-writer-port.md` §3). Each wall is
//! OPO's joined outline with no door cut in it (`build_scene` with no placements), so the corners
//! and T junctions are the ones on screen. Each door becomes an opening in the wall it is in.
//!
//! Written without a build (the holding rule): it is checked only when it compiles and its tests
//! run.

use crate::convert::{self, MM};
use crate::doors::{self, DoorSize};
use crate::kinds::{is_opening_type, is_window_type};
use crate::levels::values_on_level;
use crate::members::{BEAM_TYPE, COLUMN_TYPE};
use crate::slabs::SLAB_TYPE;
use crate::walls::{self, Detail, DoorPlacement, Run, WALL_TYPE, WallError, failed};
use crate::windows::{Kind, Opens};
use curva_document::opo::PATH;
use curva_document::{Document, Shape};
use curva_ifc::{
    Building, Faces, Footprint, Layer, Member, Nurbs, Opening, Proxy, Slab, Wall, Window,
};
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
    building_with_skips(name, storey, time_stamp, runs, doors, detail).map(|(built, _)| built)
}

/// Whether a wall carries load. OPO leaves the flag out at its default, which for a wall is false
/// (its template says so), so a missing value is written as false.
fn load_bearing_of(values: &Map<String, Value>) -> Option<bool> {
    Some(
        values
            .get("load_bearing")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    )
}

/// As [`building`], and the walls it leaves out, each named with its reason: a wall whose body
/// cannot be written does not stop the others.
fn building_with_skips(
    name: &str,
    storey: &str,
    time_stamp: &str,
    runs: &[Run],
    doors: &[DoorPlacement],
    detail: Detail,
) -> Result<(Building, Vec<String>), WallError> {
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
    let mut built = Vec::new();
    // The layer sets of walls that have a type of their own, in the order they first appear.
    let mut own_types: Vec<Value> = Vec::new();
    let mut skipped = Vec::new();
    for (k, piece) in counted.iter().enumerate() {
        let Some((i, a, b, _flip)) = *piece else {
            continue;
        };
        let object = scene
            .walls
            .get(i)
            .ok_or_else(|| WallError("a wall is missing from the scene".into()))?;
        let (footprint, faces, height, lift) = match outline_or_faces(&object.body, a, b) {
            Ok(written) => written,
            Err(error) => {
                skipped.push(left_out_wall(k, &error, doors));
                continue;
            }
        };
        // The wall type's own total (OPO's `sum(layers.thickness)`, metres), not the footprint's
        // width: a mitred corner, a T or a curve would make that width wrong.
        let thickness = evaluated[i]
            .value("total_thickness")
            .map_err(failed)?
            .as_f64()
            .ok_or_else(|| WallError("the wall type has no total thickness".into()))?
            * MM;
        let openings = openings_of(k, doors, &door_objects)?;
        let values = &paths[i].1;
        built.push(Wall {
            name: format!("Wall {}", built.len() + 1),
            type_name: wall_type_name(values, &mut own_types),
            start: [a[0] * MM, a[1] * MM],
            end: [b[0] * MM, b[1] * MM],
            base: bases[i] + lifts[i] + lift,
            height,
            thickness,
            openings,
            is_external: values.get("is_external").and_then(Value::as_bool),
            footprint,
            faces,
            layers: wall_layers(values),
            load_bearing: load_bearing_of(values),
            layer_offset: layer_offset(values, thickness),
        });
    }
    let building = Building {
        name: name.into(),
        storey: storey.into(),
        walls: built,
        time_stamp: time_stamp.into(),
    };
    Ok((building, skipped))
}

/// The note for a wall that cannot be written, which says how many of its doors go with it, so they
/// are not dropped without a word.
fn left_out_wall(k: usize, error: &WallError, doors: &[DoorPlacement]) -> String {
    let lost = doors.iter().filter(|d| d.wall == k).count();
    let with = match lost {
        0 => String::new(),
        1 => " with its door".to_owned(),
        n => format!(" with its {n} doors"),
    };
    format!("wall {}: {error}, so it is left out{with}", k + 1)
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
    /// The level each run stands on.
    on: Vec<Option<u64>>,
    /// The slabs, each with the level it is on.
    slabs: Vec<(Option<u64>, Slab)>,
    /// Plain solids, written as proxies (on no level, so the ground).
    proxies: Vec<Proxy>,
    /// The columns and beams, each with the level it is on.
    members: Vec<(Option<u64>, Member)>,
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
    let mut proxies = Vec::new();
    let mut members = Vec::new();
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
                    Ok(slab) => slabs.push((o.level.map(|l| l.id), slab)),
                    Err(e) => left_out.push(format!("slab {id}: {e}, so it is left out")),
                }
            }
            Shape::Opo(o) if o.opo_type == COLUMN_TYPE || o.opo_type == BEAM_TYPE => {
                match crate::ifc_members::member_of(o, id, unit, doc) {
                    Ok(member) => members.push((o.level.map(|l| l.id), member)),
                    Err(e) => left_out.push(format!("member {id}: {e}, so it is left out")),
                }
            }
            // Doors and windows are written inside their walls below.
            Shape::Opo(o) if is_opening_type(&o.opo_type) => {}
            Shape::Body(body) => {
                let description = doc.state().layer_path(object.layer);
                // A solid that came in as a slab keeps its class: it is written as a slab, not a proxy.
                let class = if description == "IFC::IFCSLAB" {
                    "IFCSLAB"
                } else {
                    "IFCBUILDINGELEMENTPROXY"
                };
                proxies.push(Proxy {
                name: object.name.clone(),
                description,
                class,
                body: body.clone(),
                to_mm: unit,
                });
            }
            Shape::Opo(o) => left_out.push(format!(
                "object {id}: OPO type \"{}\" is not a wall, slab, door or window, so it is left out",
                o.opo_type
            )),
            _ => left_out.push(format!(
                "object {id}: not a wall, slab, door or window (lines, bodies, text and the like), so it is left out"
            )),
        }
    }
    let doors = doors_of(doc, &runs, &wall_ids, &mut left_out);
    Exported {
        runs,
        doors,
        on,
        slabs,
        proxies,
        members,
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
) -> Vec<DoorPlacement> {
    let unit = doc.state().unit.millimetres();
    let mut doors = Vec::new();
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
        if !is_opening_type(&o.opo_type) {
            continue;
        }
        let id = object.id;
        let noun = if is_window_type(&o.opo_type) {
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
        doors.push(DoorPlacement {
            wall: base + piece,
            at,
            hinge_flipped: host.hinge_flipped,
            swing_flipped: host.swing_flipped,
            size: DoorSize::of(&o.opo_type, &o.values),
        });
    }
    doors
}

/// The IFC file of the document, as the export writes it.
///
/// # Errors
/// As [`building`] for the walls and doors.
pub fn export(doc: &Document, time_stamp: &str) -> Result<Export, WallError> {
    let Exported {
        runs,
        doors,
        on,
        slabs,
        proxies,
        members,
        mut left_out,
    } = exported(doc);
    let (built, skipped) = building_with_skips(
        "Curva model",
        "Ground floor",
        time_stamp,
        &runs,
        &doors,
        Detail::default(),
    )?;
    left_out.extend(skipped);
    let state = doc.state();
    let unit = state.unit.millimetres();
    let file = crate::ifc_storeys::file(
        &state.levels,
        unit,
        built,
        &runs,
        &on,
        slabs,
        proxies,
        members,
    );
    Ok(Export {
        bytes: file.into_bytes(),
        left_out,
    })
}

/// Whether this is a window, not a door.
fn is_window(door: &DoorPlacement) -> bool {
    matches!(door.size.kind, Kind::Window(_))
}

/// The operation of a window's panels: its kind's, when it is one of the window kinds, else its
/// Opens and hinge side.
fn window_operation(kind: Option<&str>, opens: Option<Opens>, hinge_left: bool) -> &'static str {
    match kind {
        Some("window-fixed") => "FIXEDCASEMENT",
        Some("window-sliding") => "SLIDINGHORIZONTAL",
        Some("window-hung") => "SLIDINGVERTICAL",
        Some("window-top-bottom-hung") => "TOPHUNG",
        _ => match (opens, hinge_left) {
            (Some(Opens::Fixed), _) => "FIXEDCASEMENT",
            (Some(Opens::TiltTurn), true) => "TILTANDTURNLEFTHAND",
            (Some(Opens::TiltTurn), false) => "TILTANDTURNRIGHTHAND",
            (_, true) => "SIDEHUNGLEFTHAND",
            (_, false) => "SIDEHUNGRIGHTHAND",
        },
    }
}

/// The IFC operation of a door of `kind` that is not a single swing; `None` for a single swing.
fn door_operation(kind: Option<&str>, hinge_left: bool) -> Option<&'static str> {
    match kind {
        Some("door-double-swing") => Some("DOUBLE_DOOR_SINGLE_SWING"),
        Some("door-sliding") => Some(if hinge_left {
            "SLIDING_TO_LEFT"
        } else {
            "SLIDING_TO_RIGHT"
        }),
        Some("door-folding") => Some(if hinge_left {
            "FOLDING_TO_LEFT"
        } else {
            "FOLDING_TO_RIGHT"
        }),
        Some("door-pocket" | "door-garage") => Some("USERDEFINED"),
        _ => None,
    }
}

/// The number of panels of the window type, when a window keeps none of its own.
const TYPE_PANELS: u8 = 2;

/// The openings a wall gets from the doors and windows placed in it: each one's void, in
/// millimetres. Doors and windows are each numbered in order.
fn openings_of(
    k: usize,
    doors: &[DoorPlacement],
    door_objects: &[Evaluated<'static>],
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
                operation: window_operation(
                    door.size.opo_type.as_deref(),
                    window.opens,
                    hinge_left(door.hinge_flipped),
                ),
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
            operation: door_operation(
                door.size.opo_type.as_deref(),
                hinge_left(door.hinge_flipped),
            ),
            window,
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

/// How a wall's body is written: a plain extrusion as its outline (with its height), any other body
/// as its faces, in the wall's own frame (with its height and the lift of its lowest corner). A body
/// that cannot be written is an error for that wall alone.
fn outline_or_faces(
    body: &OpoBody,
    a: [f64; 2],
    b: [f64; 2],
) -> Result<(Option<Footprint>, Option<Faces>, f64, f64), WallError> {
    match footprint_of(body, a, b) {
        Ok((footprint, direction)) => Ok((Some(footprint), None, direction[2] * MM, 0.0)),
        Err(_) => {
            let (faces, height, lift) = faces_of(body, a, b)?;
            Ok((None, Some(faces), height, lift))
        }
    }
}

/// A wall that is not one plain extrusion, as faces in its own frame, in millimetres: x along the
/// wall from `a` (metres) toward `b`, y to its left, z up from its lowest corner. Returns the faces,
/// the height, and the lift of the lowest corner above the wall's base.
fn faces_of(body: &OpoBody, a: [f64; 2], b: [f64; 2]) -> Result<(Faces, f64, f64), WallError> {
    let solid = convert::body(body, &mut convert::Report::default())
        .map_err(|e| WallError(e.0))?
        .ok_or_else(|| WallError("its body is empty".into()))?;
    let mesh = solid.mesh().map_err(|e| WallError(e.0))?;
    let lo = mesh
        .positions
        .iter()
        .map(|p| p[2])
        .fold(f64::INFINITY, f64::min);
    let hi = mesh
        .positions
        .iter()
        .map(|p| p[2])
        .fold(f64::NEG_INFINITY, f64::max);
    if !lo.is_finite() || !hi.is_finite() || hi <= lo {
        return Err(WallError("its body has no height".into()));
    }
    let len = (b[0] - a[0]).hypot(b[1] - a[1]);
    let u = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let points = mesh
        .positions
        .iter()
        .map(|p| {
            let (dx, dy) = (p[0] - a[0], p[1] - a[1]);
            [
                (dx * u[0] + dy * u[1]) * MM,
                (dy * u[0] - dx * u[1]) * MM,
                (p[2] - lo) * MM,
            ]
        })
        .collect();
    let faces = Faces {
        points,
        triangles: mesh.triangles.clone(),
    };
    Ok((faces, (hi - lo) * MM, lo * MM))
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
mod tests {
    use super::*;
    use crate::doors::DOOR_TYPE;
    use crate::walls::WallSettings;
    use crate::windows::WINDOW_TYPE;
    use geo::{Area, BooleanOps, Coord, LineString, Polygon};

    /// A wall whose body cannot be written is left out and named, and the other walls still come
    /// out: the file is not refused for one wall.
    #[test]
    fn a_wall_that_cannot_be_written_is_left_out_and_named_and_the_rest_come_out() {
        let mut flat = Map::new();
        flat.insert("unconnected_height".into(), serde_json::json!(0.0));
        let runs = [
            (
                vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
                settings(),
                Map::new(),
            ),
            (
                vec![[0.0, 3000.0, 0.0], [5000.0, 3000.0, 0.0]],
                settings(),
                flat,
            ),
        ];
        let (built, skipped) = building_with_skips(
            "House",
            "Ground floor",
            "2026-12-27T00:00:00",
            &runs,
            &[],
            Detail::default(),
        )
        .expect("the file is built");
        assert_eq!(built.walls.len(), 1, "{:?}", built.walls.len());
        assert_eq!(skipped.len(), 1, "{skipped:?}");
        assert!(skipped[0].starts_with("wall 2:"), "{skipped:?}");
    }

    /// A wall whose path stands 3 m up, on a level at 3 m, has its base at 3000 mm in both a
    /// millimetre model and a metre model: the export takes its runs in millimetres, and the base
    /// (and the lift added to it) is in the same millimetres as the outline.
    #[test]
    fn a_wall_at_three_metres_has_a_base_of_three_thousand_millimetres_in_either_unit() {
        for (unit, z, x) in [
            (curva_document::Unit::Millimetres, 3000.0, 5000.0),
            (curva_document::Unit::Metres, 3.0, 5.0),
        ] {
            let mut doc = Document::default();
            doc.set_unit(unit, false);
            doc.add_opo(
                curva_document::opo::OpoObject::new(WALL_TYPE)
                    .with_input(curva_document::opo::PATH, vec![[0.0, 0.0, z], [x, 0.0, z]]),
            );
            let exported = exported(&doc);
            assert!(exported.left_out.is_empty(), "{:?}", exported.left_out);
            let (built, skipped) = building_with_skips(
                "House",
                "Ground floor",
                "2026-12-27T00:00:00",
                &exported.runs,
                &exported.doors,
                Detail::default(),
            )
            .expect("the file is built");
            assert!(skipped.is_empty(), "{skipped:?}");
            assert_eq!(built.walls.len(), 1, "one wall");
            assert!(
                (built.walls[0].base - 3000.0).abs() < 1e-6,
                "base {} in {unit:?}",
                built.walls[0].base
            );
        }
    }

    /// Each wall names its library type when it has that type's layers, the default wall type
    /// when it has no layers, and its own type when its layers were changed by hand. The file
    /// carries those names.
    #[test]
    fn each_wall_names_its_library_type_or_its_own() {
        let concrete = crate::wall_types::wall_type_values("Concrete 200").expect("a type");
        let mut changed = concrete.clone();
        let mut layers = changed["layers"].as_array().expect("layers").clone();
        layers[0]["thickness"] = serde_json::json!(0.4);
        changed.insert("layers".into(), Value::Array(layers));
        let runs = [
            (
                vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
                settings(),
                concrete,
            ),
            (
                vec![[0.0, 3000.0, 0.0], [5000.0, 3000.0, 0.0]],
                settings(),
                Map::new(),
            ),
            (
                vec![[0.0, 6000.0, 0.0], [5000.0, 6000.0, 0.0]],
                settings(),
                changed,
            ),
        ];
        let built = building(
            "House",
            "Ground floor",
            "2026-12-14T00:00:00",
            &runs,
            &[],
            Detail::default(),
        )
        .expect("the walls build");
        let names: Vec<&str> = built.walls.iter().map(|w| w.type_name.as_str()).collect();
        assert_eq!(names, ["Concrete 200", "Wall", "Wall (custom 1)"]);
        let text = curva_ifc::reference_view(&built);
        assert_eq!(text.matches("=IFCWALLTYPE(").count(), 3, "{text}");
        for name in ["'Concrete 200'", "'Wall'", "'Wall (custom 1)'"] {
            assert!(text.contains(name), "{name} missing:\n{text}");
        }
    }

    fn settings() -> WallSettings {
        WallSettings {
            height: 2700.0,
            ..WallSettings::default()
        }
    }

    /// A wall with a door, lifted by `base_offset` (metres), exported as a building.
    fn lifted_building(lift: Option<f64>) -> Building {
        let mut values = Map::new();
        if let Some(lift) = lift {
            values.insert("base_offset".into(), serde_json::json!(lift));
        }
        let runs = [(
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            settings(),
            values,
        )];
        let doors = [DoorPlacement {
            wall: 0,
            at: 2000.0,
            hinge_flipped: false,
            swing_flipped: false,
            size: DoorSize::default(),
        }];
        building(
            "House",
            "Ground floor",
            "2026-12-14T00:00:00",
            &runs,
            &doors,
            Detail::default(),
        )
        .expect("the wall builds")
    }

    #[test]
    fn a_base_offset_places_the_ifc_wall_and_its_opening_with_it() {
        let flat = lifted_building(None);
        let raised = lifted_building(Some(0.5));
        let (f, r) = (&flat.walls[0], &raised.walls[0]);
        let (fo, ro) = (&f.openings[0], &r.openings[0]);
        // The wall stands 500 mm higher, its height is the same, and the opening stays at the same
        // sill above it: the door moves with the wall.
        assert!(
            (r.base - f.base - 500.0).abs() < 1e-6,
            "base {} vs {}",
            r.base,
            f.base
        );
        assert!((r.height - f.height).abs() < 1e-6);
        assert!(
            (ro.sill - fo.sill).abs() < 1e-6,
            "sill {} vs {}",
            ro.sill,
            fo.sill
        );
    }

    /// The house: an L corner, a wall meeting the first at a T, and one door in the first wall, at
    /// A wall whose own stored layers are thicker than its settings give is written as the
    /// builder builds it on screen: the layers win, as in the builder.
    #[test]
    fn a_wall_with_its_own_layers_is_exported_as_it_is_built() {
        let mut values = Map::new();
        values.insert(
            "layers".into(),
            serde_json::json!([
                {"material": "concrete_block", "thickness": 0.3, "function": "structure", "core": true}
            ]),
        );
        let run = walls::run_of(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], &values);
        let runs = std::slice::from_ref(&run);
        let on_screen = walls::build_runs(runs, &[], Detail::default()).expect("built");
        let (lo, hi) = on_screen.solids[0].bounds().expect("bounds");
        let exported = building(
            "Curva model",
            "Ground floor",
            "t",
            runs,
            &[],
            Detail::default(),
        )
        .expect("building");
        let wall = &exported.walls[0];
        assert!(
            (wall.thickness - (hi[1] - lo[1])).abs() < 1e-6,
            "exported {} mm, on screen {} mm",
            wall.thickness,
            hi[1] - lo[1]
        );
        assert!(
            ((hi[0] - lo[0]) - (wall.end[0] - wall.start[0]).abs()).abs() < 1.0,
            "exported length differs from the wall on screen"
        );
    }

    /// 1 m from its start.
    fn house() -> Building {
        let runs = vec![
            (
                vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]],
                settings(),
                Map::new(),
            ),
            (
                vec![[2500.0, 0.0, 0.0], [2500.0, 3000.0, 0.0]],
                settings(),
                Map::new(),
            ),
        ];
        let doors = [DoorPlacement {
            wall: 0,
            at: 1000.0,
            hinge_flipped: false,
            swing_flipped: false,
            size: DoorSize::default(),
        }];
        building(
            "House",
            "Ground floor",
            "2026-12-13T00:00:00",
            &runs,
            &doors,
            Detail::default(),
        )
        .expect("the house builds")
    }

    /// A wall's plan outline in millimetres, from its footprint's control points (exact for the
    /// straight walls of this house).
    fn plan(wall: &Wall) -> Polygon<f64> {
        let footprint = wall.footprint.as_ref().expect("a footprint");
        let (dx, dy) = (wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
        let len = dx.hypot(dy);
        let (u, v) = ([dx / len, dy / len], [-dy / len, dx / len]);
        let points: Vec<Coord<f64>> = footprint
            .curves
            .iter()
            .flat_map(|c| c.points.iter())
            .map(|p| Coord {
                x: wall.start[0] + p[0] * u[0] + p[1] * v[0],
                y: wall.start[1] + p[0] * u[1] + p[1] * v[1],
            })
            .collect();
        Polygon::new(LineString::from(points), vec![])
    }

    #[test]
    fn walls_meet_at_the_corner_and_the_t_without_overlapping() {
        let plans: Vec<Polygon<f64>> = house().walls.iter().map(plan).collect();
        assert_eq!(plans.len(), 3);
        for i in 0..plans.len() {
            for j in i + 1..plans.len() {
                let overlap = plans[i].intersection(&plans[j]).unsigned_area();
                assert!(overlap < 1.0, "walls {i} and {j} overlap by {overlap} mm²");
            }
        }
    }

    #[test]
    fn the_house_writes_three_walls_and_one_door_in_one_opening() {
        let text = curva_ifc::reference_view(&house());
        assert_eq!(text.matches("=IFCWALL(").count(), 3);
        assert_eq!(text.matches("=IFCDOOR(").count(), 1);
        assert_eq!(text.matches("=IFCOPENINGELEMENT(").count(), 1);
        assert_eq!(text.matches("=IFCRELVOIDSELEMENT(").count(), 1);
        assert_eq!(text.matches("=IFCRELFILLSELEMENT(").count(), 1);
        // The house's outlines are straight: each wall's outline is one closed polyline of its
        // corners with the first repeated, and no composite curve is written for it.
        assert!(!text.contains("=IFCCOMPOSITECURVE("), "{text}");
        let loops = closed_polylines(&text);
        assert_eq!(loops.len(), 3, "{loops:?}");
        for points in &loops {
            assert!(points.len() >= 5, "{points:?}");
            assert_eq!(points.first(), points.last(), "{points:?}");
        }
    }

    /// The closed polylines in a file (each with at least five points, its first repeated last):
    /// the points they list, as coordinates.
    fn closed_polylines(text: &str) -> Vec<Vec<[f64; 2]>> {
        let mut points = std::collections::HashMap::new();
        for line in text.lines() {
            let Some((id, rest)) = line.split_once("=IFCCARTESIANPOINT((") else {
                continue;
            };
            let (Ok(id), Some(body)) = (
                id.trim_start_matches('#').parse::<u32>(),
                rest.split("))").next(),
            ) else {
                continue;
            };
            let mut parts = body.split(',').map(|v| v.trim().parse::<f64>());
            if let (Some(Ok(x)), Some(Ok(y))) = (parts.next(), parts.next()) {
                points.insert(id, [x, y]);
            }
        }
        let mut loops = Vec::new();
        for line in text.lines() {
            let Some((_, rest)) = line.split_once("=IFCPOLYLINE((") else {
                continue;
            };
            let body = rest.split("))").next().unwrap_or_default();
            let mut loop_points = Vec::new();
            for reference in body.split(',') {
                let id = reference.trim().trim_start_matches('#').parse::<u32>().ok();
                if let Some(point) = id.and_then(|id| points.get(&id)) {
                    loop_points.push(*point);
                }
            }
            if loop_points.len() >= 5 && loop_points.first() == loop_points.last() {
                loops.push(loop_points);
            }
        }
        loops
    }

    /// Truth table for the hinge (checked against OPO's door fixtures and doors.rs). The swing flag
    /// does not change the IFC operation: `SINGLE_SWING_LEFT`/`RIGHT` give the hinge side only, and
    /// the swing side is in the door's geometry.
    #[test]
    fn the_hinge_side_table_matches_the_door_object() {
        // (hinge_flipped, swing_flipped) -> hinge_left
        let table = [
            (false, false, true),
            (false, true, true),
            (true, false, false),
            (true, true, false),
        ];
        for (hinge, swing, expected) in table {
            let _ = swing; // the swing does not reach the operation
            assert_eq!(hinge_left(hinge), expected, "hinge {hinge}, swing {swing}");
        }
    }

    #[test]
    fn a_wall_that_is_not_load_bearing_says_so_in_the_file() {
        let runs = vec![(
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            settings(),
            Map::new(),
        )];
        let b = building(
            "Load",
            "Ground floor",
            "2026-12-27T00:00:00",
            &runs,
            &[],
            Detail::default(),
        )
        .expect("the wall builds");
        let text = curva_ifc::reference_view(&b);
        assert!(text.contains("'LoadBearing',$,IFCBOOLEAN(.F.),$"), "{text}");
    }

    #[test]
    fn a_flipped_hinge_is_written_as_a_right_hand_swing() {
        let runs = vec![(
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            settings(),
            Map::new(),
        )];
        let doors = [DoorPlacement {
            wall: 0,
            at: 2500.0,
            hinge_flipped: true,
            swing_flipped: false,
            size: DoorSize::default(),
        }];
        let b = building(
            "Hinge",
            "Ground floor",
            "2026-12-13T00:00:00",
            &runs,
            &doors,
            Detail::default(),
        )
        .expect("the wall builds");
        let text = curva_ifc::reference_view(&b);
        assert!(text.contains("SINGLE_SWING_RIGHT"), "{text}");
    }

    #[test]
    fn no_other_kind_is_written_as_a_single_swing() {
        use curva_document::opo::{Host, OpoObject};
        // A double swing is written as DOUBLE_DOOR_SINGLE_SWING, tested below.
        for kind in ["door-sliding", "door-folding", "door-pocket", "door-garage"] {
            let mut doc = Document::default();
            let wall = doc.add_opo(
                OpoObject::new(WALL_TYPE)
                    .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
            );
            doc.add_opo(OpoObject::new(kind).hosted(Host::new(wall, 1000.0)));
            let export = export(&doc, "2026-12-27T00:00:00").expect("exports");
            let text = String::from_utf8(export.bytes).expect("UTF-8 text");
            assert!(
                !text.contains("SINGLE_SWING"),
                "{kind} written as a single swing"
            );
        }
    }

    #[test]
    fn a_fixed_window_kind_is_written_with_a_fixed_panel() {
        use curva_document::opo::{Host, OpoObject};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new("window-fixed").hosted(Host::new(wall, 1000.0)));
        let export = export(&doc, "2026-12-27T00:00:00").expect("exports");
        let text = String::from_utf8(export.bytes).expect("UTF-8 text");
        assert_eq!(text.matches("=IFCWINDOW(").count(), 1);
        assert_eq!(text.matches("=IFCWINDOWPANELPROPERTIES(").count(), 1);
        assert!(
            text.contains("FIXEDCASEMENT"),
            "a fixed window has a fixed panel"
        );
    }

    #[test]
    fn a_double_door_is_written_as_a_double_swing() {
        use curva_document::opo::{Host, OpoObject};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new("door-double-swing").hosted(Host::new(wall, 1000.0)));
        let export = export(&doc, "2026-12-27T00:00:00").expect("exports");
        let text = String::from_utf8(export.bytes).expect("UTF-8 text");
        assert_eq!(text.matches("=IFCDOOR(").count(), 1);
        assert!(
            text.contains("DOUBLE_DOOR_SINGLE_SWING"),
            "a double door is a double swing"
        );
        assert!(
            !text.contains("SINGLE_SWING_LEFT"),
            "not written as a single swing"
        );
    }

    #[test]
    fn export_writes_the_wall_and_its_door_and_lists_what_it_leaves_out() {
        use curva_document::opo::{Host, OpoObject};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        doc.add_opo(OpoObject::new("stair-flight"));
        let export = export(&doc, "2026-12-13T00:00:00").expect("exports");
        let text = String::from_utf8(export.bytes).expect("UTF-8 text");
        assert_eq!(text.matches("=IFCWALL(").count(), 1);
        assert_eq!(text.matches("=IFCDOOR(").count(), 1);
        assert_eq!(text.matches("=IFCOPENINGELEMENT(").count(), 1);
        assert!(text.contains("FILE_NAME('curva.ifc','2026-12-13T00:00:00'"));
        assert_eq!(export.left_out.len(), 1, "{:?}", export.left_out);
        assert!(
            export.left_out[0].contains("stair-flight"),
            "{:?}",
            export.left_out
        );
    }

    #[test]
    fn a_window_is_written_as_a_window_in_its_opening() {
        use curva_document::opo::{Host, OpoObject};
        let mut doc = Document::default();
        let wall = doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        );
        doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
        doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 3500.0)));
        let export = export(&doc, "2026-12-15T00:00:00").expect("exports");
        let text = String::from_utf8(export.bytes).expect("UTF-8 text");
        assert_eq!(text.matches("=IFCDOOR(").count(), 1);
        assert_eq!(text.matches("=IFCWINDOW(").count(), 1);
        assert_eq!(text.matches("=IFCWINDOWTYPE(").count(), 1);
        assert_eq!(text.matches("=IFCOPENINGELEMENT(").count(), 2);
        assert!(text.contains("DOUBLE_PANEL_VERTICAL"));
        assert!(
            text.contains("'Window 1'") && text.contains("'Door 1'"),
            "{text}"
        );
        assert!(export.left_out.is_empty(), "{:?}", export.left_out);
    }

    #[test]
    fn the_door_sits_where_it_was_drawn() {
        let b = house();
        let opening = &b.walls[0].openings[0];
        assert!(opening.width > 0.0, "a door has a width");
        // The opening's middle is the door's `at`, measured from the wall's start.
        assert!(
            (opening.along + opening.width / 2.0 - 1000.0).abs() < 1e-6,
            "{opening:?}"
        );
        assert!(b.walls[1].openings.is_empty());
    }
}

/// What a library wall type gives its IFC wall: layers, the offset of its layers, and its flags.
#[cfg(test)]
mod type_layers_tests {
    use super::*;
    use crate::wall_types::wall_type_values;
    use crate::walls::WallSettings;

    fn one_wall(name: &str) -> Wall {
        let values = wall_type_values(name).expect("a type");
        let runs = [(
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            WallSettings::default(),
            values,
        )];
        building(
            "House",
            "Ground floor",
            "2026-12-14T00:00:00",
            &runs,
            &[],
            Detail::default(),
        )
        .expect("the wall builds")
        .walls
        .remove(0)
    }

    #[test]
    fn a_concrete_wall_is_load_bearing_with_its_layer_centred_on_the_line() {
        let wall = one_wall("Concrete 200");
        assert_eq!(wall.load_bearing, Some(true));
        assert_eq!(
            wall.is_external, None,
            "the type does not say, so nothing is written"
        );
        assert_eq!(
            wall.layers,
            [Layer {
                material: "reinforced_concrete".into(),
                thickness: 200.0
            }]
        );
        assert_eq!(wall.layer_offset, Some(100.0));
    }

    #[test]
    fn an_external_wall_gives_its_flags_and_its_layers_in_the_types_order() {
        let wall = one_wall("External cavity wall, brick / insulation / block");
        assert_eq!(wall.is_external, Some(true));
        assert_eq!(wall.load_bearing, Some(true));
        let materials: Vec<&str> = wall.layers.iter().map(|l| l.material.as_str()).collect();
        assert_eq!(
            materials,
            ["brick_masonry", "mineral_wool", "concrete_block", "plaster"],
            "the type's order: front to back, as OPO keeps it"
        );
        assert!((wall.layers[0].thickness - 102.5).abs() < 1e-6);
    }

    /// The distance from the path to the front face: the path's place in the layers, by its
    /// location line. The external type's core is its concrete (after 130 mm of finish and
    /// insulation, 200 mm thick).
    #[test]
    fn the_layers_are_placed_by_the_location_line() {
        let offset = |line: &str| {
            let mut values = wall_type_values("External, concrete 200 + 120 insulation and render")
                .expect("a type");
            values.insert("location_line".into(), serde_json::json!(line));
            let runs = [(
                vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
                WallSettings::default(),
                values,
            )];
            building(
                "House",
                "Ground floor",
                "2026-12-14T00:00:00",
                &runs,
                &[],
                Detail::default(),
            )
            .expect("the wall builds")
            .walls[0]
                .layer_offset
        };
        let total = 345.0;
        assert!((offset("wall_centre").expect("an offset") - total / 2.0).abs() < 1e-6);
        assert!((offset("finish_left").expect("an offset") - 0.0).abs() < 1e-6);
        assert!((offset("finish_right").expect("an offset") - total).abs() < 1e-6);
        assert!((offset("core_left").expect("an offset") - 130.0).abs() < 1e-6);
        assert!((offset("core_centre").expect("an offset") - 230.0).abs() < 1e-6);
        assert!((offset("core_right").expect("an offset") - 330.0).abs() < 1e-6);
        // An unknown location line is refused, not read as no offset.
        let mut values =
            wall_type_values("External, concrete 200 + 120 insulation and render").expect("a type");
        values.insert("location_line".into(), serde_json::json!("some_other_line"));
        let runs = [(
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            WallSettings::default(),
            values,
        )];
        assert!(
            building(
                "House",
                "Ground floor",
                "2026-12-14T00:00:00",
                &runs,
                &[],
                Detail::default(),
            )
            .is_err()
        );
    }
}
