//! Plans and solids of walls as groups: their hatches, their inputs, and the preview of a drag.

use super::*;

/// A wall's plan at medium detail: its layers' hatches in the model's frame, each with its
/// material's definition (#987).
pub(super) fn wall_hatches(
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
pub(super) type GroupInputs = (
    Vec<Run>,
    Vec<DoorPlacement>,
    Vec<u64>,
    Vec<(u64, std::ops::Range<usize>)>,
);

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
        let mut values =
            crate::levels::values_on_level(levels, unit, wall.level, &wall.values, base);
        // A wall that follows an object takes its top from the object's solids as they are now;
        // one whose object is gone keeps the top line it was last given.
        let top = crate::wall_follow::top_line_of_wall(doc.state(), wall, unit)
            .or_else(|| wall.inputs.get(crate::wall_follow::TOP_LINE).cloned());
        if let Some(top) = top {
            values.insert(
                crate::wall_follow::TOP_LINE.to_owned(),
                serde_json::json!(top),
            );
        }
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
