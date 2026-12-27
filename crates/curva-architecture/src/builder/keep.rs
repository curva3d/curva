//! The solids a wall keeps: how they are cut into the wall, and how they follow it.

use super::*;

/// Tells the user, once per rebuild, about solids a wall keeps that could not be applied: the
/// wall is built without them.
pub(super) fn report_solids() {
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
pub(super) fn grown_openings(
    openings: &[Body],
    path: &[Point],
    margin: f64,
) -> Result<Vec<Body>, String> {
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
pub(super) fn solids_applied(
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
pub(super) fn with_solids(
    doc: &Document,
    wall: u64,
    shapes: Vec<Shape>,
    openings: &[Body],
) -> Vec<Shape> {
    let Some(recipe) = doc.recipe_of(wall).filter(Recipe::is_solids) else {
        return shapes;
    };
    let (mut added, mut cut) = (Vec::new(), Vec::new());
    for input in recipe.inputs() {
        if let LoftInput::Solid { role, body } = input {
            match role {
                SolidRole::Added => added.push(body.clone()),
                SolidRole::Cut => cut.push(body.clone()),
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

pub(super) fn group_inputs(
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
pub(super) fn moved_or_stored(
    doc: &Document,
    id: u64,
    moved: &[(u64, Vec<Point>)],
) -> Result<Vec<Point>, WallError> {
    match moved.iter().find(|(wall, _)| *wall == id) {
        Some((_, path)) => Ok(path.clone()),
        None => wall_path(doc, id),
    }
}
