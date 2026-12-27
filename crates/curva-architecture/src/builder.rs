//! The builder Curva's documents use for OPO objects (spec `docs/specs/opo-walls-and-doors.md`
//! §2, #988): what each wall and the doors in it look like, made with OPO and handed back as built
//! copies. The app sets it at start with `curva_document::opo::set_builder(builder::rebuild)`.
//!
//! A wall is built where it stands. A door is built in its own frame, the one
//! `curva_document::opo::host_frame` places it in: origin on the wall's path at the door's middle,
//! x along the wall, y to the path's left, mirrored there for hinge and swing. Doors alike share
//! one copy, kept under a key of what they are built from.
//!
//! So far the builder knows the built-in wall and door types; other types are left as they are.

use crate::doors::{DoorPlacement, DoorSize, PlacedDoor, is_opening};
use crate::hatch_defs;
use crate::joins::{self, Bounds};
use crate::slabs::{self, SLAB_TYPE};
use crate::walls::{Built, Detail, Run, WALL_TYPE, WallError, build_runs_wanted_on};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{Host, PATH, Rebuilt, host_frame};
use curva_document::plan::{HatchDef, Level, PlanCurve, PlanData, PlanHatch, PlanPart};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};
use std::collections::{BTreeSet, HashSet};

/// How near, in millimetres, the end of a wall must come to another wall to meet it.
const TOUCHING: f64 = 1.0;

/// The notice, as a catalogue key, that a wall or door could not be rebuilt (`ui.wall_not_rebuilt`
/// in the catalogue of `curva-commands`).
pub const NOT_REBUILT: &str = "ui.wall_not_rebuilt";

/// The notice that a wall was built without its joins, so it is shown with a square end.
pub const NOT_JOINED: &str = "ui.wall_not_joined";

thread_local! {
    /// The objects of the groups that failed in the last rebuild. Kept per thread: the app
    /// rebuilds on its interface thread, for the one document open there. A second document
    /// rebuilt on the same thread would share this list, so its ids could quieten or say a
    /// failure of the first; the app has one document open at a time.
    static FAILING: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The walls the last rebuild built without their joins, kept as `FAILING` is, so that the
    /// notice is said once and not on every drag step.
    static UNJOINED: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Tells the user about the walls built without their joins in this rebuild, once: a wall already
/// in the last rebuild's list is not said again. The reasons go to the log.
fn report_unjoined(unjoined: &[(u64, String)]) {
    let now: Vec<u64> = unjoined.iter().map(|(id, _)| *id).collect();
    let before = UNJOINED.with(|list| std::mem::replace(&mut *list.borrow_mut(), now));
    let lines: Vec<String> = unjoined
        .iter()
        .filter(|(id, _)| !before.contains(id))
        .map(|(id, reason)| format!("object {id}: {reason}"))
        .collect();
    if !lines.is_empty() {
        curva_document::log_file::say(
            NOT_JOINED,
            Vec::new(),
            &format!(
                "A wall was built without its joins and is shown with a square end; {}",
                lines.join("; ")
            ),
        );
    }
}

/// Tells the user about the groups that failed in this rebuild, and keeps their objects for the
/// next one. A failure is said, and its reason logged, when a group has an object that was not
/// failing before; a drag repeating the same failure says nothing. Objects that are fixed or gone
/// drop out of the list.
fn report(failed: &[(Vec<u64>, String)]) {
    let now: Vec<u64> = failed
        .iter()
        .flat_map(|(ids, _)| ids.iter().copied())
        .collect();
    let before = FAILING.with(|failing| std::mem::replace(&mut *failing.borrow_mut(), now));
    if let Some(log) = new_failures_log(&before, failed) {
        curva_document::log_file::say(NOT_REBUILT, Vec::new(), &log);
    }
}

/// The log line for the groups of `failed` that have an object not in `before`, or none when every
/// such group was failing already.
fn new_failures_log(before: &[u64], failed: &[(Vec<u64>, String)]) -> Option<String> {
    let lines: Vec<String> = failed
        .iter()
        .filter(|(ids, _)| ids.iter().any(|id| !before.contains(id)))
        .map(|(ids, reason)| format!("objects {ids:?}: {reason}"))
        .collect();
    (!lines.is_empty()).then(|| {
        format!(
            "A wall or door could not be rebuilt and keeps its old copy; {}",
            lines.join("; ")
        )
    })
}

/// What the objects out of date, and the walls and doors they change, now look like. A wall that
/// cannot be built, or one of a type the builder does not know, keeps its copy.
#[must_use]
pub fn rebuild(doc: &Document, stale: &[u64]) -> Vec<Rebuilt> {
    // Nothing stale: no wall is failing any more, since a failing wall stays stale until it builds.
    if stale.is_empty() {
        FAILING.with(|failing| failing.borrow_mut().clear());
        UNJOINED.with(|list| list.borrow_mut().clear());
        return Vec::new();
    }
    let mut walls = BTreeSet::new();
    let mut floors = Vec::new();
    for &id in stale {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        match object.host {
            // A door changes its wall's opening, and the wall its door's lining.
            Some(host) => {
                walls.insert(host.wall);
            }
            None if object.opo_type == WALL_TYPE => {
                walls.insert(id);
            }
            None if object.opo_type == SLAB_TYPE => floors.push(id),
            None => {}
        }
    }
    // Where the walls stood before, so the walls they met there let go of their corners: their
    // built copies as built, where they stood (a moved wall's placement has moved already).
    let was: Vec<Bounds> = walls
        .iter()
        .filter_map(|&wall| {
            let built = doc.opo_object(wall)?.built?;
            let copy = doc.definitions().iter().find(|d| d.id == built)?;
            copy.objects
                .iter()
                .filter_map(|o| o.shape.bounds())
                .reduce(|(lo, hi), (a, b)| {
                    (
                        std::array::from_fn(|k| lo[k].min(a[k])),
                        std::array::from_fn(|k| hi[k].max(b[k])),
                    )
                })
        })
        .collect();
    let unit = doc.state().unit.millimetres();
    let all = joins::walls(doc);
    let grid = joins::Grid::new(&all, TOUCHING / unit, joins::CELL_MM / unit);
    let mut failed: Vec<(Vec<u64>, String)> = Vec::new();
    let mut unjoined: Vec<(u64, String)> = Vec::new();
    let mut out = build_affected(
        doc,
        &grid,
        &grid.affected(&walls, &was),
        unit,
        &mut failed,
        &mut unjoined,
    );
    slabs::rebuild_each(doc, &floors, unit, &mut out, &mut failed);
    report(&failed);
    report_unjoined(&unjoined);
    // A door's copy is made once: later doors of the same key, and doors whose copy the
    // document already keeps, take that one.
    // A copy kept without its plan data (from before #987) is made again, not taken as it is.
    let mut given = HashSet::new();
    for made in &mut out {
        let kept_with_plan = doc
            .definitions()
            .iter()
            .any(|d| d.opo.as_deref() == Some(made.key.as_str()) && d.plan.is_some());
        if made.placement.is_none() && (!given.insert(made.key.clone()) || kept_with_plan) {
            made.shapes = None;
            made.plan = None;
        }
    }
    crate::timing::report();
    out
}

/// The most affected walls built together. A batch can fail to build as a whole, so a batch that
/// fails is split in halves. With the outlines tidied (`convert`), batches of this size build.
const BATCH: usize = 48;

/// The copies of the affected walls, and of the doors in them. They are built in batches of walls
/// near each other, each with the walls they meet. A wall that builds only without its neighbours
/// is `unjoined`; one that cannot be built even alone is reported and keeps its copy, so no wall
/// loses its body because another one failed.
fn build_affected(
    doc: &Document,
    grid: &joins::Grid<'_>,
    affected: &BTreeSet<u64>,
    unit: f64,
    failed: &mut Vec<(Vec<u64>, String)>,
    unjoined: &mut Vec<(u64, String)>,
) -> Vec<Rebuilt> {
    // Ordered by their grid cells, row by row, so that a batch is a strip of neighbouring walls.
    let mut order: Vec<((i64, i64), u64)> = affected
        .iter()
        .map(|&id| {
            let (x, y) = grid.place(id);
            ((y, x), id)
        })
        .collect();
    order.sort_unstable();
    let ordered: Vec<u64> = order.into_iter().map(|(_, id)| id).collect();
    let mut out = Vec::new();
    for batch in ordered.chunks(BATCH) {
        build_batch(doc, grid, batch, unit, failed, unjoined, &mut out);
    }
    out
}

/// Builds `walls` with the walls they meet. When that fails, the batch is halved, down to one wall.
/// A lone wall that fails with its neighbours is built alone and `unjoined`, or reported when it
/// fails alone too.
fn build_batch(
    doc: &Document,
    grid: &joins::Grid<'_>,
    walls: &[u64],
    unit: f64,
    failed: &mut Vec<(Vec<u64>, String)>,
    unjoined: &mut Vec<(u64, String)>,
    out: &mut Vec<Rebuilt>,
) {
    let keep: BTreeSet<u64> = walls.iter().copied().collect();
    let context = grid.context(&keep);
    crate::timing::batch(keep.len(), context.len().saturating_sub(keep.len()));
    let reason = match build_kept(doc, &context, &keep, unit) {
        Ok(made) => {
            out.extend(made);
            return;
        }
        Err(reason) => reason,
    };
    if let [wall] = walls {
        match build_kept(doc, &[*wall], &keep, unit) {
            Ok(made) => {
                unjoined.push((*wall, reason.to_string()));
                out.extend(made);
            }
            Err(error) => failed.push((vec![*wall], error.to_string())),
        }
        return;
    }
    crate::timing::halved();
    let (left, right) = walls.split_at(walls.len() / 2);
    build_batch(doc, grid, left, unit, failed, unjoined, out);
    build_batch(doc, grid, right, unit, failed, unjoined, out);
}

/// The copies of the walls in `keep`, and of the doors in them, built with the walls in `context`.
fn build_kept(
    doc: &Document,
    context: &[u64],
    keep: &BTreeSet<u64>,
    unit: f64,
) -> Result<Vec<Rebuilt>, WallError> {
    Ok(rebuild_group(doc, context, Some(keep), unit, None, &[])?
        .into_iter()
        .filter(|made| keep.contains(&owner(doc, made.object)))
        .collect())
}

/// The wall a built object belongs to: a door's wall, or the wall itself.
fn owner(doc: &Document, object: u64) -> u64 {
    doc.opo_object(object)
        .and_then(|o| o.host)
        .map_or(object, |host| host.wall)
}

/// A wall near a point, for placing a door in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallPick {
    /// The wall, by id.
    pub wall: u64,
    /// How far along its path, from the first point, the point of the path nearest is.
    pub distance: f64,
    /// Whether the point is to the left of the path, looking along it.
    pub left: bool,
}

/// The wall whose path passes nearest `p` in plan, within `reach` (both in the model's unit).
#[must_use]
pub fn wall_near(doc: &Document, p: Point, reach: f64) -> Option<WallPick> {
    let mut best: Option<(f64, WallPick)> = None;
    for object in &doc.state().objects {
        let Ok(path) = wall_path(doc, object.id) else {
            continue;
        };
        let mut walked = 0.0;
        for pair in path.windows(2) {
            let d = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
            let length = d[0].hypot(d[1]);
            if length <= f64::EPSILON {
                continue;
            }
            let to = [p[0] - pair[0][0], p[1] - pair[0][1]];
            let t = ((to[0] * d[0] + to[1] * d[1]) / (length * length)).clamp(0.0, 1.0);
            let gap = (to[0] - d[0] * t).hypot(to[1] - d[1] * t);
            if gap <= reach && best.is_none_or(|(g, _)| gap < g) {
                let pick = WallPick {
                    wall: object.id,
                    distance: walked + t * length,
                    left: d[0] * to[1] - d[1] * to[0] > 0.0,
                };
                best = Some((gap, pick));
            }
            walked += length;
        }
    }
    best.map(|(_, pick)| pick)
}

/// What placing a door in a wall would look like, for a command's preview: the wall with the
/// door's opening cut, and the door, of `size`, in the model's unit, where they stand.
///
/// # Errors
///
/// When the wall cannot be built or the door has no place on it.
pub fn door_preview(
    doc: &Document,
    wall: u64,
    door: Host,
    size: DoorSize,
) -> Result<Vec<Shape>, WallError> {
    let unit = doc.state().unit.millimetres();
    let path = wall_path(doc, wall)?;
    let frame =
        host_frame(&path, &door).ok_or_else(|| WallError(format!("no place on wall {wall}")))?;
    // The walls it meets too, so the corners show joined as they will be.
    let all = joins::walls(doc);
    let group = joins::Grid::new(&all, TOUCHING / unit, joins::CELL_MM / unit)
        .context(&BTreeSet::from([wall]));
    let mut shapes = Vec::new();
    for made in rebuild_group(doc, &group, None, unit, Some((door, size)), &[])? {
        let placed = made.object == NEW_DOOR;
        let a_wall = made.placement.is_some();
        for shape in made.shapes.into_iter().flatten() {
            shapes.push(match shape {
                Shape::Body(b) if placed => Shape::Body(b.transformed(frame).map_err(fail)?),
                Shape::Curve(c) if placed => Shape::Curve(c.mapped_affine(frame).map_err(fail)?),
                shape if a_wall => shape,
                _ => continue,
            });
        }
    }
    Ok(shapes)
}

/// The object id a door being placed, not yet in the document, goes by.
const NEW_DOOR: u64 = u64::MAX;

/// A wall object's path, in the model's unit.
fn wall_path(doc: &Document, id: u64) -> Result<Vec<Point>, WallError> {
    doc.opo_object(id)
        .filter(|o| o.opo_type == WALL_TYPE)
        .and_then(|o| o.inputs.get(PATH))
        .filter(|path| path.len() >= 2)
        .cloned()
        .ok_or_else(|| WallError(format!("{id} is no wall with a path")))
}

/// Walls that meet and the doors in them, built together so OPO joins them; with `new_door` too,
/// as [`NEW_DOOR`], when one is being placed in one of them.
fn rebuild_group(
    doc: &Document,
    walls: &[u64],
    keep: Option<&BTreeSet<u64>>,
    unit: f64,
    new_door: Option<(Host, DoorSize)>,
    moved: &[(u64, Vec<Point>)],
) -> Result<Vec<Rebuilt>, WallError> {
    let (runs, doors, hosted, starts) = group_inputs(doc, walls, unit, new_door, moved)?;
    // The walls that are not kept only join the others: their solids are not made.
    let wanted = wanted_solids(&starts, keep);
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let built = build_runs_wanted_on(&runs, &doors, Detail::Medium, threads, wanted.as_deref())?;
    let to_model = scaled(1.0 / unit, 0.0);
    let mut out = Vec::new();
    for (id, range) in starts {
        let mut shapes = Vec::new();
        for (body, wall) in built.solids.iter().zip(&built.solid_walls) {
            if range.contains(wall) {
                shapes.push(Shape::Body(body.transformed(to_model).map_err(fail)?));
            }
        }
        // A wall's plan is its layers' hatches (medium detail, #987): each layer's outlines, in
        // the model's frame, with the material's definition.
        let hatches = wall_hatches(&built, &range, to_model)?;
        out.push(Rebuilt {
            object: id,
            key: format!("wall {id}"),
            shapes: Some(shapes),
            placement: Some(PLACED_AS_IS),
            opo_type: None,
            plan: Some(PlanData {
                hatches,
                ..PlanData::default()
            }),
        });
    }
    for ((door, placement), placed) in hosted.into_iter().zip(&doors).zip(&built.placed) {
        out.push(door_copy(door, placement.swing_flipped, placed, unit)?);
    }
    Ok(out)
}

/// The solids of the walls in `keep`, by solid index, from each wall's range in `starts`; `None`
/// when every solid is wanted.
fn wanted_solids(
    starts: &[(u64, std::ops::Range<usize>)],
    keep: Option<&BTreeSet<u64>>,
) -> Option<Vec<bool>> {
    let keep = keep?;
    let total = starts.last().map_or(0, |(_, range)| range.end);
    let mut wanted = vec![false; total];
    for (id, range) in starts {
        if keep.contains(id) {
            for solid in range.clone() {
                wanted[solid] = true;
            }
        }
    }
    Some(wanted)
}

/// A door's copy in the frame the document places it in. That frame mirrors a door opening the
/// other way about the wall's path, but a door turns about the middle of its own depth, which
/// lies `depth` off the path when the wall is not drawn on its centre line: so the copy is moved
/// across by `depth`, the other way for a door opening the other way, and the two land the same.
fn door_copy(
    door: u64,
    swing_flipped: bool,
    placed: &PlacedDoor,
    unit: f64,
) -> Result<Rebuilt, WallError> {
    let across = if swing_flipped {
        -placed.depth
    } else {
        placed.depth
    };
    // Micrometres are as fine as door copies are told apart (doors::door_copy).
    let across_um = (across * 1000.0).round() + 0.0;
    // Doors on walls with other base_offsets are other copies: the lift is part of the key.
    let lift_um = (placed.lift * 1000.0).round() + 0.0;
    let key = format!("door {:016x} {across_um} {lift_um} {unit}", placed.copy.key);
    let mut m = scaled(1.0 / unit, across);
    // The door stands with its wall: the wall's base_offset above its path, in model units.
    m[3][2] = placed.lift / unit;
    let mut shapes = Vec::new();
    for body in &placed.copy.solids {
        shapes.push(Shape::Body(body.transformed(m).map_err(fail)?));
    }
    for curve in &placed.copy.symbols {
        shapes.push(Shape::Curve(curve.mapped_affine(m).map_err(fail)?));
    }
    let copy_plan = &placed.copy.plan;
    // The plan's areas are the open leaf at medium detail (the jambs are cut parts, not areas);
    // OPO does not give an area its own material key, so it takes the leaf's.
    let leaf = hatch_def(copy_plan.leaf_material.as_deref());
    let mut hatches = Vec::new();
    for loops in &copy_plan.areas {
        hatches.push(PlanHatch {
            loops: mapped(loops, m)?,
            layer: 0,
            level: Level::Medium,
            hatch: leaf.clone(),
        });
    }
    let mut curves = Vec::new();
    for (curve, role) in &copy_plan.curves {
        curves.push(PlanCurve {
            curve: curve.mapped_affine(m).map_err(fail)?,
            role: *role,
            category: "symbol".to_owned(),
            level: Level::Medium,
            hatch: None,
        });
    }
    let parts = copy_plan
        .parts
        .iter()
        .map(|(name, category, shape)| PlanPart {
            name: name.clone(),
            category: category.clone(),
            level: Level::Medium,
            shape: *shape,
        })
        .collect();
    Ok(Rebuilt {
        object: door,
        key,
        shapes: Some(shapes),
        placement: None,
        opo_type: None,
        plan: Some(PlanData {
            hatches,
            curves,
            parts,
            ..PlanData::default()
        }),
    })
}

/// A material's hatch definition: its key, and what its cut hatch draws when the built-in files
/// define it (#987). A key with no definition has no spec.
fn hatch_def(material: Option<&str>) -> HatchDef {
    let key = material.unwrap_or_default();
    hatch_defs::materials()
        .get(key)
        .cloned()
        .unwrap_or_else(|| HatchDef {
            material: key.to_owned(),
            spec: None,
        })
}

/// The curves mapped by an affine matrix, as an error when one cannot be.
fn mapped(curves: &[Curve], m: [[f64; 4]; 4]) -> Result<Vec<Curve>, WallError> {
    curves
        .iter()
        .map(|c| c.mapped_affine(m).map_err(fail))
        .collect()
}

/// Millimetres to the model's unit by `k`, after moving `across` millimetres along y.
fn scaled(k: f64, across: f64) -> [[f64; 4]; 4] {
    [
        [k, 0.0, 0.0, 0.0],
        [0.0, k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [0.0, across * k, 0.0, 1.0],
    ]
}

fn fail(e: impl std::fmt::Display) -> WallError {
    WallError(e.to_string())
}

/// Which straight piece of a path a distance along it falls on, counted as `walls::build` counts
/// them, and how far along that piece, in millimetres. Kept within the path, as the document
/// keeps a door within its wall.
pub(crate) fn piece_at(path: &[Point], distance: f64) -> Option<(usize, f64)> {
    let lengths: Vec<f64> = path
        .windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .collect();
    // Pieces under a millimetre are no walls (walls::pieces).
    let last = lengths.iter().rposition(|l| *l >= 1.0)?;
    let mut left = distance.max(0.0);
    for (i, length) in lengths.iter().enumerate() {
        if *length < 1.0 {
            continue;
        }
        if left <= *length || i == last {
            return Some((i, left.min(*length)));
        }
        left -= length;
    }
    None
}

#[cfg(test)]
#[path = "builder_tests.rs"]
mod tests;

/// A wall's plan at medium detail: its layers' hatches in the model's frame, each with its
/// material's definition (#987).
fn wall_hatches(
    built: &Built,
    range: &std::ops::Range<usize>,
    to_model: [[f64; 4]; 4],
) -> Result<Vec<PlanHatch>, WallError> {
    built
        .hatches
        .iter()
        .filter(|h| range.contains(&h.wall))
        .map(|hatch| {
            Ok(PlanHatch {
                loops: mapped(&hatch.loops, to_model)?,
                layer: u32::try_from(hatch.layer).unwrap_or(u32::MAX),
                level: Level::Medium,
                hatch: hatch_def(hatch.material.as_deref()),
            })
        })
        .collect()
}

/// Each wall's run and the doors in it, as the builder takes them, with the doors' documents and
/// each wall's range of solids.
type GroupInputs = (
    Vec<Run>,
    Vec<DoorPlacement>,
    Vec<u64>,
    Vec<(u64, std::ops::Range<usize>)>,
);

fn group_inputs(
    doc: &Document,
    walls: &[u64],
    unit: f64,
    new_door: Option<(Host, DoorSize)>,
    moved: &[(u64, Vec<Point>)],
) -> Result<GroupInputs, WallError> {
    let mut runs = Vec::new();
    let mut doors = Vec::new();
    let mut hosted = Vec::new();
    // Where each wall's pieces start, as doors count them (all) and as solids come (walls).
    let (mut first_piece, mut first_solid) = (0, 0);
    let mut starts = Vec::new();
    for &id in walls {
        let wall = doc
            .opo_object(id)
            .ok_or_else(|| WallError(format!("{id} is no wall")))?;
        let path: Vec<Point> = moved_or_stored(doc, id, moved)?
            .iter()
            .map(|p| p.map(|c| c * unit))
            .collect();
        let in_wall = doc.hosted_by(id).into_iter().filter_map(|door| {
            let object = doc.opo_object(door).filter(|o| is_opening(&o.opo_type))?;
            let size = DoorSize::of(&object.opo_type, &object.values);
            Some((door, object.host?, size))
        });
        let new = new_door
            .as_ref()
            .filter(|(h, _)| h.wall == id)
            .map(|(h, size)| (NEW_DOOR, *h, size.clone()));
        for (door, host, size) in in_wall.chain(new) {
            let Some((piece, at)) = piece_at(&path, host.distance * unit) else {
                continue;
            };
            doors.push(DoorPlacement {
                wall: first_piece + piece,
                at,
                hinge_flipped: host.hinge_flipped,
                swing_flipped: host.swing_flipped,
                size,
            });
            hosted.push(door);
        }
        let solids = path
            .windows(2)
            .filter(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]) >= 1.0)
            .count();
        starts.push((id, first_solid..first_solid + solids));
        first_piece += path.len() - 1;
        first_solid += solids;
        let base = path.first().map_or(0.0, |p| p[2]);
        let levels = &doc.state().levels;
        let values = crate::levels::values_on_level(levels, unit, wall.level, &wall.values, base);
        runs.push(crate::walls::run_of(path, &values));
    }
    Ok((runs, doors, hosted, starts))
}

/// A wall's path as it is to be built: its moved path when one is given, else as the document
/// keeps it.
fn moved_or_stored(
    doc: &Document,
    id: u64,
    moved: &[(u64, Vec<Point>)],
) -> Result<Vec<Point>, WallError> {
    match moved.iter().find(|(wall, _)| *wall == id) {
        Some((_, path)) => Ok(path.clone()),
        None => wall_path(doc, id),
    }
}

/// The solids the walls in `walls` and their doors would be built as, with the walls' paths moved
/// to `moved` (each by its id, in the model's unit): what a drag shows, the same as the release
/// builds. Each door is its own solid here; the release keeps one copy of doors built alike.
#[must_use]
pub fn preview_moved(
    doc: &Document,
    walls: &[u64],
    moved: &[(u64, Vec<Point>)],
) -> Vec<curva_kernel::Body> {
    let unit = doc.state().unit.millimetres();
    rebuild_group(doc, walls, None, unit, None, moved)
        .map(|rebuilt| {
            rebuilt
                .into_iter()
                .filter_map(|r| r.shapes)
                .flatten()
                .filter_map(|shape| match shape {
                    Shape::Body(body) => Some(body),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}
