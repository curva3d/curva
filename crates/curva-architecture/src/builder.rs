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

use crate::curtain_walls::{self, CURTAIN_TYPE};
use crate::doors::{DoorPlacement, DoorSize, PlacedDoor, is_opening};
use crate::hatch_defs;
use crate::joins::{self, Bounds};
use crate::slabs::{self, SLAB_TYPE};
use crate::solids::{cut_in_turn, cutter_groups, united};
use crate::walls::{Built, Detail, Run, WALL_TYPE, WallError, build_runs};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{Host, PATH, Rebuilt, fitted_distance, host_frame};
use curva_document::plan::{HatchDef, Level, PlanCurve, PlanData, PlanHatch, PlanPart};
use curva_document::{Document, LoftInput, Recipe, Shape, SolidRole};
use curva_kernel::{Body, Curve, KernelError, Point};
use std::collections::{BTreeSet, HashSet};

/// How near, in millimetres, the end of a wall must come to another wall to meet it.
const TOUCHING: f64 = 1.0;

/// The notice, as a catalogue key, that a wall or door could not be rebuilt (`ui.wall_not_rebuilt`
/// in the catalogue of `curva-commands`).
pub const NOT_REBUILT: &str = "ui.wall_not_rebuilt";
/// The notice that some walls are built plain because their corners could not be joined.
pub const NOT_JOINED: &str = "ui.wall_corners_not_joined";
/// Said once when a solid a wall keeps cannot be added to it or cut from it (architecture solids).
pub const SOLID_NOT_APPLIED: &str = "ui.solid_not_applied";

thread_local! {
    /// The walls built plain in the last rebuild, because their corners could not be joined.
    static UNJOINED_NOW: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The same, as the rebuild before.
    static UNJOINED_BEFORE: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The objects of the groups that failed in the last rebuild. Kept per thread: the app
    /// rebuilds on its interface thread, for the one document open there. A second document
    /// rebuilt on the same thread would share this list, so its ids could quieten or say a
    /// failure of the first; the app has one document open at a time.
    static FAILING: std::cell::RefCell<Vec<u64>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The solids a rebuild could not apply, one line each, for `report_solids`.
    static SOLIDS_NOT_APPLIED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Tells the user about the groups that failed in this rebuild, and keeps their objects for the
/// next one. A failure is said, and its reason logged, when a group has an object that was not
/// failing before; a drag repeating the same failure says nothing. Objects that are fixed or gone
/// drop out of the list.
/// Tells the user, once, about walls built plain because their corners could not be joined.
fn report_unjoined() {
    let now = UNJOINED_NOW.with(|now| std::mem::take(&mut *now.borrow_mut()));
    let before =
        UNJOINED_BEFORE.with(|before| std::mem::replace(&mut *before.borrow_mut(), now.clone()));
    let new: Vec<u64> = now.into_iter().filter(|id| !before.contains(id)).collect();
    if !new.is_empty() {
        let log = format!(
            "Walls built plain, their corners not joined: objects {new:?}; their joins could not be worked out with the walls they cross"
        );
        curva_document::log_file::say(NOT_JOINED, Vec::new(), &log);
    }
}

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
        UNJOINED_BEFORE.with(|before| before.borrow_mut().clear());
        return Vec::new();
    }
    UNJOINED_NOW.with(|now| now.borrow_mut().clear());
    let mut walls = BTreeSet::new();
    let (mut floors, mut curtains) = (Vec::new(), Vec::new());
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
            None if object.opo_type == CURTAIN_TYPE => curtains.push(id),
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
    let mut failed: Vec<(Vec<u64>, String)> = Vec::new();
    let mut out: Vec<Rebuilt> = joins::groups(&all, &walls, &was, TOUCHING / unit)
        .into_iter()
        // A group that cannot be built keeps its old copies; the user is told, once.
        .filter_map(|group| match rebuild_group(doc, &group, unit, None, &[]) {
            Ok(made) => Some(made),
            Err(error) => {
                failed.push((group, error.to_string()));
                None
            }
        })
        .flatten()
        .collect();
    report_unjoined();
    report_solids();
    slabs::rebuild_each(doc, &floors, unit, &mut out, &mut failed);
    curtain_walls::rebuild_each(doc, &curtains, unit, &mut out, &mut failed);
    report(&failed);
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
    out
}

/// Tells the user, once per rebuild, about solids a wall keeps that could not be applied: the
/// wall is built without them.
fn report_solids() {
    let notes = SOLIDS_NOT_APPLIED.with(|notes| std::mem::take(&mut *notes.borrow_mut()));
    for note in notes {
        curva_document::log_file::say(SOLID_NOT_APPLIED, Vec::new(), &note);
    }
}

/// Each door opening grown across its wall's depth, so that an added solid is cut through its whole
/// depth where the opening meets it, not only through the wall's thickness. The opening keeps its
/// span along the wall and its height; across the wall it runs `margin` past each face. Each opening
/// takes the segment of `path` whose line passes nearest its middle. With no path, the openings are
/// returned as they are.
fn grown_openings(openings: &[Body], path: &[Point], margin: f64) -> Result<Vec<Body>, String> {
    let segments: Vec<(Point, [f64; 2])> = path
        .windows(2)
        .filter_map(|w| {
            let d = [w[1][0] - w[0][0], w[1][1] - w[0][1]];
            let len = d[0].hypot(d[1]);
            (len > f64::EPSILON).then(|| (w[0], [d[0] / len, d[1] / len]))
        })
        .collect();
    if segments.is_empty() {
        return Ok(openings.to_vec());
    }
    let line_gap = |p0: Point, u: [f64; 2], at: [f64; 2]| {
        let d = [at[0] - p0[0], at[1] - p0[1]];
        (d[0] * u[1] - d[1] * u[0]).abs()
    };
    let mut grown = Vec::with_capacity(openings.len());
    for opening in openings {
        let (lo, hi) = opening.bounds().map_err(|e| e.to_string())?;
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let &(p0, u) = segments
            .iter()
            .min_by(|a, b| line_gap(a.0, a.1, mid).total_cmp(&line_gap(b.0, b.1, mid)))
            .ok_or("a wall has no path")?;
        let n = [-u[1], u[0]];
        let (mut s0, mut s1, mut t0, mut t1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for corner in 0..8 {
            let x = if corner & 1 == 0 { lo[0] } else { hi[0] };
            let y = if corner & 2 == 0 { lo[1] } else { hi[1] };
            let d = [x - p0[0], y - p0[1]];
            let (s, t) = (d[0] * u[0] + d[1] * u[1], d[0] * n[0] + d[1] * n[1]);
            s0 = s0.min(s);
            s1 = s1.max(s);
            t0 = t0.min(t);
            t1 = t1.max(t);
        }
        let corner = [
            p0[0] + u[0] * s0 + n[0] * (t0 - margin),
            p0[1] + u[1] * s0 + n[1] * (t0 - margin),
            lo[2],
        ];
        let size = [s1 - s0, t1 - t0 + 2.0 * margin, hi[2] - lo[2]];
        grown.push(
            Body::cuboid_on(corner, [u[0], u[1], 0.0], [n[0], n[1], 0.0], size)
                .map_err(|e| e.to_string())?,
        );
    }
    Ok(grown)
}

/// The wall's body with the solids it keeps (`curva_document`'s `SOLIDS` record), in model
/// coordinates. Each added solid is cut by the door openings first, so a door stays open, then
/// joined to the wall; then the cut solids are taken away. `Ok(None)` when nothing is left.
fn solids_applied(
    wall: &Body,
    added: &[Body],
    cut: &[Body],
    openings: &[Body],
    path: &[Point],
) -> Result<Option<Body>, String> {
    let fail = |e: KernelError| e.to_string();
    let mut body = Some(wall.clone());
    if !added.is_empty() {
        // Grown across the depth by the largest added solid's size, so each one is met whole.
        let margin = added
            .iter()
            .filter_map(|s| s.bounds().ok())
            .map(|(lo, hi)| (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum::<f64>().sqrt())
            .fold(0.0_f64, f64::max);
        let grown = grown_openings(openings, path, margin)?;
        let cutters =
            cutter_groups(grown.iter().map(|o| (0, o.clone())).collect()).map_err(fail)?;
        let mut pieces = Vec::new();
        for solid in added {
            let boxed = solid.bounds().map_err(fail)?;
            if let Some(part) = cut_in_turn(solid.clone(), &boxed, &cutters).map_err(fail)? {
                pieces.push((0, part));
            }
        }
        let Some(current) = body.take() else {
            return Ok(None);
        };
        let mut all = vec![(0, current)];
        all.extend(pieces);
        body = Some(
            united(&all)
                .map_err(fail)?
                .ok_or("an added solid does not touch the wall")?,
        );
    }
    if !cut.is_empty() {
        let Some(current) = body.take() else {
            return Ok(None);
        };
        let groups = cutter_groups(cut.iter().map(|c| (0, c.clone())).collect()).map_err(fail)?;
        let boxed = current.bounds().map_err(fail)?;
        body = cut_in_turn(current, &boxed, &groups).map_err(fail)?;
    }
    Ok(body)
}

/// The shapes of a wall with the solids its object keeps applied. The shapes come back unchanged
/// when it keeps none, or when one cannot be applied: the wall is then built plain, and the
/// reason is noted for the user.
fn with_solids(doc: &Document, wall: u64, shapes: Vec<Shape>, openings: &[Body]) -> Vec<Shape> {
    let Some(recipe) = doc.recipe_of(wall).filter(Recipe::is_solids) else {
        return shapes;
    };
    let (mut added, mut cut) = (Vec::new(), Vec::new());
    for input in recipe.inputs() {
        if let LoftInput::Solid { role, body } = input {
            match role {
                SolidRole::Added => added.push(body.clone()),
                SolidRole::Cut | SolidRole::Interference => cut.push(body.clone()),
            }
        }
    }
    let bodies: Vec<Body> = shapes.iter().filter_map(|s| s.body().cloned()).collect();
    let [wall_body] = bodies.as_slice() else {
        return shapes;
    };
    let path: Vec<Point> = doc
        .opo_object(wall)
        .and_then(|o| o.inputs.get(PATH).cloned())
        .unwrap_or_default();
    match solids_applied(wall_body, &added, &cut, openings, &path) {
        Ok(Some(body)) => vec![Shape::Body(body)],
        Ok(None) => Vec::new(),
        Err(error) => {
            SOLIDS_NOT_APPLIED.with(|notes| {
                notes.borrow_mut().push(format!("object {wall}: {error}"));
            });
            shapes
        }
    }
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
    let group = joins::groups(
        &joins::walls(doc),
        &BTreeSet::from([wall]),
        &[],
        TOUCHING / unit,
    )
    .into_iter()
    .next()
    .unwrap_or_else(|| vec![wall]);
    let mut shapes = Vec::new();
    for made in rebuild_group(doc, &group, unit, Some((door, size)), &[])? {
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
    unit: f64,
    new_door: Option<(Host, DoorSize)>,
    moved: &[(u64, Vec<Point>)],
) -> Result<Vec<Rebuilt>, WallError> {
    let (mut runs, doors, hosted, _starts) = group_inputs(doc, walls, unit, new_door, moved)?;
    let walls_of_runs = walls.to_vec();
    // The walls are joined about a local origin near their middle, so that a group far from the
    // model's origin (survey coordinates) is joined as one; the result is moved back by the same
    // offset.
    let origin = local_origin(&runs);
    for (path, _, _) in &mut runs {
        for p in path.iter_mut() {
            *p = [p[0] - origin[0], p[1] - origin[1], p[2]];
        }
    }
    let pieces = build_pieces(&runs, &doors)?;
    if pieces.len() > 1 {
        // The walls built on their own had their corners left unjoined.
        UNJOINED_NOW.with(|now| {
            now.borrow_mut().extend(
                pieces
                    .iter()
                    .filter(|p| p.runs.len() == 1)
                    .map(|p| walls_of_runs[p.runs[0]]),
            );
        });
    }
    let to_model = offset(scaled(1.0 / unit, 0.0), origin.map(|c| c / unit));
    let mut out = Vec::new();
    // The door openings of every piece of the group, in model units as the walls' shapes are after
    // `to_model`: an added solid is cut by all of them, not only by its own piece's.
    let openings: Vec<Body> = pieces
        .iter()
        .flat_map(|piece| piece.built.openings.iter())
        .map(|o| o.transformed(to_model).map_err(fail))
        .collect::<Result<_, _>>()?;
    for piece in &pieces {
        for (k, &run) in piece.runs.iter().enumerate() {
            let range = piece.solids[k].clone();
            let mut shapes = Vec::new();
            for (body, wall) in piece.built.solids.iter().zip(&piece.built.solid_walls) {
                if range.contains(wall) {
                    shapes.push(Shape::Body(body.transformed(to_model).map_err(fail)?));
                }
            }
            // A wall's plan is its layers' hatches (medium detail, #987): each layer's outlines,
            // in the model's frame, with the material's definition.
            let hatches = wall_hatches(&piece.built, &range, to_model)?;
            let shapes = with_solids(doc, walls[run], shapes, &openings);
            // A wall that keeps solids is hatched in plan as it stands after they are cut (plan_clip);
            // an ordinary wall keeps its layers' hatches as they are.
            let keeps = doc
                .recipe_of(walls[run])
                .is_some_and(|r| r.is_solids() && !r.inputs().is_empty());
            let hatches = if keeps {
                let bodies: Vec<Body> = shapes.iter().filter_map(|s| s.body().cloned()).collect();
                crate::plan_clip::clipped_hatches(hatches, &bodies, unit)
            } else {
                hatches
            };
            out.push(Rebuilt {
                object: walls[run],
                key: format!("wall {}", walls[run]),
                shapes: Some(shapes),
                placement: Some(PLACED_AS_IS),
                opo_type: None,
                plan: Some(PlanData {
                    hatches,
                    ..PlanData::default()
                }),
            });
        }
        for (j, &door) in piece.doors.iter().enumerate() {
            out.push(door_copy(
                hosted[door],
                doors[door].swing_flipped,
                &piece.built.placed[j],
                unit,
            )?);
        }
    }
    Ok(out)
}

/// One build of some of a group's walls, with the doors in them.
struct Piece {
    /// The group's runs this build holds, in its order.
    runs: Vec<usize>,
    /// The group's doors this build holds, in its order.
    doors: Vec<usize>,
    /// Each run's solids in the build: the range of their indices.
    solids: Vec<std::ops::Range<usize>>,
    built: Built,
}

/// Builds a group's walls: all joined as one, as they are; when that fails, the walls whose
/// interiors cross are built plain, each on its own, and the rest joined; when even that fails,
/// every wall is built plain. A plain wall has no cleaned corners.
fn build_pieces(runs: &[Run], doors: &[DoorPlacement]) -> Result<Vec<Piece>, WallError> {
    let all: Vec<usize> = (0..runs.len()).collect();
    if let Ok(piece) = build_piece(runs, doors, &all) {
        return Ok(vec![piece]);
    }
    let crossing = crossing_runs(runs);
    let (cross, rest): (Vec<usize>, Vec<usize>) = all.iter().partition(|&&i| crossing[i]);
    let mut pieces = Vec::new();
    match (!rest.is_empty()).then(|| build_piece(runs, doors, &rest)) {
        Some(Ok(piece)) => pieces.push(piece),
        Some(Err(_)) => {
            for &i in &rest {
                pieces.push(build_piece(runs, doors, &[i])?);
            }
        }
        None => {}
    }
    for &i in &cross {
        pieces.push(build_piece(runs, doors, &[i])?);
    }
    Ok(pieces)
}

/// Builds the walls `idx` of `runs` joined as one, with the doors in them, as the builder does.
/// A build that panics in the joins is an error, not a crash.
fn build_piece(runs: &[Run], doors: &[DoorPlacement], idx: &[usize]) -> Result<Piece, WallError> {
    // Where each run's pieces start, counted over all runs, as doors count them.
    let mut first = Vec::with_capacity(runs.len());
    let mut count = 0;
    for (path, _, _) in runs {
        first.push(count);
        count += path.len().saturating_sub(1);
    }
    let mut local_runs = Vec::new();
    let mut local_first = Vec::new();
    let mut count = 0;
    for &i in idx {
        local_runs.push(runs[i].clone());
        local_first.push((i, count));
        count += runs[i].0.len().saturating_sub(1);
    }
    let mut local_doors = Vec::new();
    let mut door_ids = Vec::new();
    for (g, door) in doors.iter().enumerate() {
        let Some(&(i, start)) = local_first.iter().find(|(i, _)| {
            let pieces = runs[*i].0.len().saturating_sub(1);
            (first[*i]..first[*i] + pieces).contains(&door.wall)
        }) else {
            continue;
        };
        local_doors.push(DoorPlacement {
            wall: start + (door.wall - first[i]),
            at: door.at,
            hinge_flipped: door.hinge_flipped,
            swing_flipped: door.swing_flipped,
            size: door.size.clone(),
        });
        door_ids.push(g);
    }
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        build_runs(&local_runs, &local_doors, Detail::Medium)
    }))
    .map_err(|_| WallError("the wall joins could not be worked out".to_owned()))??;
    // Each run's solids are the pieces of its path at least a millimetre long, in order.
    let mut solids = Vec::with_capacity(local_runs.len());
    let mut at = 0;
    for (path, _, _) in &local_runs {
        let n = path
            .windows(2)
            .filter(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) >= 1.0)
            .count();
        solids.push(at..at + n);
        at += n;
    }
    // A wall the joins leave out altogether is a failure, not a wall that is not there.
    for range in &solids {
        if !range.is_empty() && !built.solid_walls.iter().any(|w| range.contains(w)) {
            return Err(WallError("a wall came out of the joins empty".to_owned()));
        }
    }
    Ok(Piece {
        runs: idx.to_vec(),
        doors: door_ids,
        solids,
        built,
    })
}

/// For each run, whether one of its straight pieces properly crosses a piece of another run.
fn crossing_runs(runs: &[Run]) -> Vec<bool> {
    let mut crossing = vec![false; runs.len()];
    let segments: Vec<Vec<[[f64; 2]; 2]>> = runs
        .iter()
        .map(|(path, _, _)| {
            path.windows(2)
                .map(|w| [[w[0][0], w[0][1]], [w[1][0], w[1][1]]])
                .collect()
        })
        .collect();
    for i in 0..runs.len() {
        for j in i + 1..runs.len() {
            let hit = segments[i]
                .iter()
                .any(|a| segments[j].iter().any(|b| proper_crossing(a, b)));
            if hit {
                crossing[i] = true;
                crossing[j] = true;
            }
        }
    }
    crossing
}

/// Whether two segments cross at a point inside both.
fn proper_crossing(a: &[[f64; 2]; 2], b: &[[f64; 2]; 2]) -> bool {
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (d1, d2) = (side(a[0], a[1], b[0]), side(a[0], a[1], b[1]));
    let (d3, d4) = (side(b[0], b[1], a[0]), side(b[0], b[1], a[1]));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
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
    let key = format!(
        "{} {:016x} {across_um} {lift_um} {unit}",
        placed.kind, placed.copy.key
    );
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
/// The walls' middle, in millimetres, about which a group is joined: the middle of its bounds in
/// plan, at height zero so that levels keep their heights.
fn local_origin(runs: &[Run]) -> [f64; 3] {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for (path, _, _) in runs {
        for p in path {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    if lo[0] > hi[0] {
        return [0.0; 3];
    }
    [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, 0.0]
}

/// A transform moved by `by` after it: a point goes through `m`, then `by`.
fn offset(mut m: [[f64; 4]; 4], by: [f64; 3]) -> [[f64; 4]; 4] {
    for k in 0..3 {
        m[3][k] += by[k];
    }
    m
}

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

#[cfg(test)]
#[path = "builder_join_tests.rs"]
mod join_tests;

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
            let host = object.host?;
            // Cut where it is placed: kept whole in the wall, as the placement keeps it.
            let distance = fitted_distance(&path, object, 1.0, host.distance * unit) / unit;
            Some((door, Host { distance, ..host }, size))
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
    rebuild_group(doc, walls, unit, None, moved)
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
