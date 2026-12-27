//! Solid helpers the architecture builds use: the boxes that tell whether solids can meet,
//! joining solids, and cutting one solid by many. Moved unchanged from the `BooleanUnion` and
//! `BooleanDifference` commands so that a wall, slab, roof or column can cut and add solids (the
//! solids are applied to the built body, in its own coordinates).

use curva_document::{LoftInput, SolidRole};
use curva_kernel::{Body, Combine, KernelError, Point};

/// The box around a solid: lowest and highest corner.
pub type Boxed = ([f64; 3], [f64; 3]);

/// Whether two boxes overlap or touch. Solids whose boxes do not touch cannot join or cut.
pub fn touch(a: &Boxed, b: &Boxed) -> bool {
    const EPS: f64 = 1e-9;
    (0..3).all(|k| a.0[k] <= b.1[k] + EPS && b.0[k] <= a.1[k] + EPS)
}

/// The bodies joined into one, or `None` when they do not all touch in one group.
///
/// Joins go in rounds: each round pairs every piece with the next touching piece, so solids stay
/// as small as they can and no piece grows onto one ever larger solid. Pieces whose boxes do not
/// touch are never combined.
pub fn united(bodies: &[(u64, Body)]) -> Result<Option<Body>, KernelError> {
    let mut slots = Vec::with_capacity(bodies.len());
    for (_, body) in bodies {
        slots.push(Some((body.clone(), body.bounds()?)));
    }
    if slots.is_empty() {
        return Ok(None);
    }
    while slots.iter().flatten().count() > 1 {
        let mut next = Vec::new();
        let mut joined = false;
        for i in 0..slots.len() {
            let Some(a) = slots[i].take() else { continue };
            let partner = (i + 1..slots.len()).find(|&j| {
                slots[j]
                    .as_ref()
                    .is_some_and(|b: &(Body, Boxed)| touch(&a.1, &b.1))
            });
            let Some(j) = partner else {
                next.push(Some(a));
                continue;
            };
            let Some((b, _)) = slots[j].take() else {
                continue;
            };
            let Some(made) = a.0.combined(&b, Combine::Union)? else {
                return Ok(None);
            };
            let bounds = made.bounds()?;
            next.push(Some((made, bounds)));
            joined = true;
        }
        if !joined {
            return Ok(None);
        }
        slots = next;
    }
    Ok(slots.into_iter().flatten().next().map(|(body, _)| body))
}

/// From this many touching cutters on one solid, the solid is cut through a grid instead.
const GRID_FROM: usize = 16;
/// About this many cutters per grid cell.
const PER_CELL: usize = 12;

/// Cuts `body` by each cutter that touches its box, in turn. A cutter whose box misses the box
/// cannot change the solid, so it is not run at all.
pub fn cut_in_turn(
    body: Body,
    boxed: &Boxed,
    cutters: &[Group],
) -> Result<Option<Body>, KernelError> {
    let mut left = Some(body);
    for group in cutters {
        let Some(current) = left.take() else { break };
        left = if touch(boxed, &group.boxed) {
            current.combined(&group.body, Combine::Difference)?
        } else {
            Some(current)
        };
    }
    Ok(left)
}

/// Cuts `body` through a grid of cells over its box: each cell's part is cut by the cutters that
/// touch that cell, and the parts are joined back. Each cut then runs on a small part rather
/// than on one ever larger solid. `None` when there are too few cutters for it, or when the parts
/// cannot be joined; the caller then cuts in turn.
pub fn cut_through_grid(
    boxed: &Boxed,
    body: &Body,
    cutters: &[Group],
) -> Result<Option<Body>, KernelError> {
    let touching: Vec<&Group> = cutters.iter().filter(|g| touch(boxed, &g.boxed)).collect();
    if touching.len() < GRID_FROM {
        return Ok(None);
    }
    let n = ((touching.len() as f64 / PER_CELL as f64).sqrt().ceil() as usize).max(2);
    let edge = |axis: usize, i: usize| {
        if i == n {
            boxed.1[axis]
        } else {
            boxed.0[axis] + (boxed.1[axis] - boxed.0[axis]) * i as f64 / n as f64
        }
    };
    let mut parts = Vec::new();
    for i in 0..n {
        for j in 0..n {
            let lo = [edge(0, i), edge(1, j), boxed.0[2] - 1.0];
            let hi = [edge(0, i + 1), edge(1, j + 1), boxed.1[2] + 1.0];
            let cell = Body::cuboid(lo, [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]])?;
            let cell_box = cell.bounds()?;
            let Some(part) = body.combined(&cell, Combine::Intersection)? else {
                continue;
            };
            let mut left = Some(part);
            for group in touching.iter().filter(|g| touch(&cell_box, &g.boxed)) {
                let Some(current) = left.take() else { break };
                left = current.combined(&group.body, Combine::Difference)?;
            }
            parts.extend(left.map(|body| (0u64, body)));
        }
    }
    if parts.is_empty() {
        return Ok(None);
    }
    // The cells leave a seam where two parts met: merge the flat faces so the result has the
    // faces of one cut.
    match united(&parts)? {
        Some(body) => Ok(Some(body.faces_merged()?)),
        None => Ok(None),
    }
}

/// A solid to cut with, and the ids of the inputs it stands for.
pub struct Group {
    /// The ids of the inputs the group stands for.
    pub ids: Vec<u64>,
    /// The solid itself.
    pub body: Body,
    /// Its box, for a quick test of what it touches.
    pub boxed: Boxed,
}

/// The cutters, with those that touch each other joined into one solid so that each group is
/// cut once. Cutting by a joined solid is the same as cutting by each in turn, and a cutter that
/// touches nothing stays as it is.
pub fn cutter_groups(bodies: Vec<(u64, Body)>) -> Result<Vec<Group>, KernelError> {
    let mut boxed = Vec::with_capacity(bodies.len());
    for (_, body) in &bodies {
        boxed.push(body.bounds()?);
    }
    let mut seen = vec![false; bodies.len()];
    let mut groups = Vec::new();
    for start in 0..bodies.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut members = vec![start];
        let mut at = 0;
        while at < members.len() {
            let current = members[at];
            at += 1;
            for other in 0..bodies.len() {
                if !seen[other] && touch(&boxed[current], &boxed[other]) {
                    seen[other] = true;
                    members.push(other);
                }
            }
        }
        let parts: Vec<(u64, Body)> = members.iter().map(|&m| bodies[m].clone()).collect();
        match if parts.len() > 1 {
            united(&parts)?
        } else {
            None
        } {
            Some(body) => groups.push(Group {
                ids: parts.iter().map(|(id, _)| *id).collect(),
                boxed: body.bounds()?,
                body,
            }),
            None => {
                for (id, body) in parts {
                    groups.push(Group {
                        ids: vec![id],
                        boxed: body.bounds()?,
                        body,
                    });
                }
            }
        }
    }
    Ok(groups)
}

/// How many of the solids a wall keeps as added solids no longer touch the wall once its path is
/// `path`: each is compared with the path's plan box, grown by half the wall's thickness (from its
/// layers, in metres, converted to the model's unit `unit`, in millimetres per unit). Height is not
/// checked, so this only says a solid is off the path in plan, which is what a path change moves.
#[must_use]
pub fn added_off_path(
    doc: &curva_document::Document,
    wall: u64,
    path: &[Point],
    unit: f64,
) -> usize {
    let Some(record) = doc
        .recipe_of(wall)
        .filter(curva_document::Recipe::is_solids)
    else {
        return 0;
    };
    let layers = doc
        .opo_object(wall)
        .and_then(|o| o.values.get("layers"))
        .and_then(serde_json::Value::as_array);
    let thickness_m: f64 = layers
        .map(|list| {
            list.iter()
                .filter_map(|l| l.get("thickness").and_then(serde_json::Value::as_f64))
                .sum()
        })
        .unwrap_or(0.0);
    let half = thickness_m * 1000.0 / unit / 2.0;
    let mut reach: Boxed = (
        [f64::MAX, f64::MAX, f64::MIN],
        [f64::MIN, f64::MIN, f64::MAX],
    );
    for p in path {
        for (k, &coord) in p.iter().take(2).enumerate() {
            reach.0[k] = reach.0[k].min(coord - half);
            reach.1[k] = reach.1[k].max(coord + half);
        }
    }
    record
        .inputs()
        .iter()
        .filter(|input| {
            let LoftInput::Solid { role, body } = input else {
                return false;
            };
            *role == SolidRole::Added && body.bounds().is_ok_and(|b| !touch(&reach, &b))
        })
        .count()
}
