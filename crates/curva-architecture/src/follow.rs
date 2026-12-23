//! Walls that follow other objects (ExtendUp and ExtendDown picking them). An OPO wall has one flat
//! top and one flat bottom, so a wall takes the lowest point its top reaches under the followed
//! objects (and the highest point its bottom reaches above them): sampled along its path, at its
//! ends, and every few hundred millimetres between, so that a sloping underside is met at its
//! low end. Where nothing is reached, the wall keeps the last height it had from them, or its own.
//! The bodies are the followed objects' solids as they are being rebuilt in this pass, else as the
//! document keeps them. Paths and bodies are in millimetres.

use crate::convert::MM;
use curva_document::Document;
use curva_document::opo::Rebuilt;
use curva_kernel::rays::RayScene;
use curva_kernel::{Body, Point};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// The objects a wall's top follows, by id.
pub const FOLLOW_UP: &str = "follow_up";
/// The objects a wall's bottom follows, by id.
pub const FOLLOW_DOWN: &str = "follow_down";
/// The top the wall last had from the objects it follows, in metres above its path.
pub const LAST_TOP: &str = "follow_last_top";
/// The bottom the wall last had from them, in metres above its path.
pub const LAST_BOTTOM: &str = "follow_last_bottom";

/// How far the rays look, in millimetres: well past any building.
const FAR: f64 = 1.0e7;
/// The spacing of the samples along a wall's path, in millimetres.
const STEP: f64 = 250.0;

/// The ids a wall's values list under `key`.
#[must_use]
pub fn ids(values: &Map<String, Value>, key: &str) -> Vec<u64> {
    values
        .get(key)
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

/// Whether a wall's values follow any of `stale` objects, so that the wall is stale too.
#[must_use]
pub fn follows_any(values: &Map<String, Value>, stale: &[u64]) -> bool {
    ids(values, FOLLOW_UP)
        .into_iter()
        .chain(ids(values, FOLLOW_DOWN))
        .any(|id| stale.contains(&id))
}

/// The solids an object is built as in the document: its built copy's bodies.
#[must_use]
pub fn bodies(doc: &Document, id: u64) -> Vec<Body> {
    let Some(built) = doc.opo_object(id).and_then(|object| object.built) else {
        return Vec::new();
    };
    doc.definitions()
        .iter()
        .find(|definition| definition.id == built)
        .map(|copy| {
            copy.objects
                .iter()
                .filter_map(|object| object.shape.body().cloned())
                .collect()
        })
        .unwrap_or_default()
}

/// The solids of the objects that are rebuilt in this pass, by object id, from what the rebuild made.
#[must_use]
pub fn fresh_bodies(rebuilt: &[Rebuilt]) -> HashMap<u64, Vec<Body>> {
    rebuilt
        .iter()
        .filter_map(|made| {
            made.shapes.as_ref().map(|shapes| {
                (
                    made.object,
                    shapes.iter().filter_map(|s| s.body().cloned()).collect(),
                )
            })
        })
        .collect()
}

/// The bodies of the followed objects: the fresh ones where the pass made them, else the document's.
#[must_use]
pub fn bodies_for(doc: &Document, fresh: &HashMap<u64, Vec<Body>>, ids: &[u64]) -> Vec<Body> {
    ids.iter()
        .flat_map(|id| fresh.get(id).cloned().unwrap_or_else(|| bodies(doc, *id)))
        .collect()
}

/// The points a wall's path is sampled at, at height `z`: each vertex, and points every `STEP`
/// along each piece between them.
fn samples(path: &[Point], z: f64) -> Vec<Point> {
    let mut points = Vec::new();
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (length / STEP).ceil().max(1.0) as usize;
        for i in 0..n {
            let t = i as f64 / n as f64;
            points.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, z]);
        }
    }
    if let Some(last) = path.last() {
        points.push([last[0], last[1], z]);
    }
    points
}

/// The lowest and the highest heights, in millimetres, that a wall's top (`up`) or bottom reaches under
/// or over `bodies`, from its path at `z` (model units). None when the bodies lie nowhere on its way.
/// Each sample is found by halving the distance the bodies block.
#[must_use]
pub fn reach_span(
    bodies: &[Body],
    path: &[Point],
    z: f64,
    up: bool,
    unit_mm: f64,
) -> Option<(f64, f64)> {
    if bodies.is_empty() {
        return None;
    }
    let mut scene = RayScene::new(bodies).ok()?;
    let way = [0.0, 0.0, if up { 1.0 } else { -1.0 }];
    let mut span: Option<(f64, f64)> = None;
    for point in samples(path, z) {
        if !scene.blocked(point, way, FAR) {
            continue;
        }
        let (mut lo, mut hi) = (0.0, FAR);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if scene.blocked(point, way, mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let height = (z + way[2] * hi) * unit_mm;
        span = Some(match span {
            None => (height, height),
            Some((low, high)) => (low.min(height), high.max(height)),
        });
    }
    span
}

/// The height, in millimetres, a wall's top (`up`) or bottom reaches: the lowest for a top, the highest
/// for a bottom, so that the wall never goes through what it reaches. None when it reaches nothing.
#[must_use]
pub fn reach(bodies: &[Body], path: &[Point], z: f64, up: bool, unit_mm: f64) -> Option<f64> {
    reach_span(bodies, path, z, up, unit_mm).map(|(low, high)| if up { low } else { high })
}

/// Whether the height a wall reaches varies along its path, so that it is taken flat at one of them: the
/// lowest for a top, the highest for a bottom. Heights within a millimetre are the same.
#[must_use]
pub fn is_uneven(
    doc: &Document,
    ids: &[u64],
    path: &[Point],
    base: f64,
    up: bool,
    unit_mm: f64,
) -> bool {
    reach_span(
        &bodies_for(doc, &HashMap::new(), ids),
        path,
        base,
        up,
        unit_mm,
    )
    .is_some_and(|(low, high)| high - low > 1.0)
}

/// Where a wall's top (`up`) or bottom would be now, from the objects picked to follow, in
/// millimetres. The command records it as the last height the wall had.
#[must_use]
pub fn reach_now(
    doc: &Document,
    ids: &[u64],
    path: &[Point],
    base: f64,
    up: bool,
    unit_mm: f64,
) -> Option<f64> {
    reach(
        &bodies_for(doc, &HashMap::new(), ids),
        path,
        base,
        up,
        unit_mm,
    )
}

/// The wall's values with its top and bottom taken from the objects it follows. `path` is its path in
/// model units, `base` the height of that path in model units, and `unit_mm` the model's unit in
/// millimetres. A side that follows nothing, or reaches nothing, keeps its last height from them, or
/// else its own. Values are written as the level rule writes them: heights and offsets in metres.
#[must_use]
pub fn values_on_objects(
    doc: &Document,
    fresh: &HashMap<u64, Vec<Body>>,
    values: &Map<String, Value>,
    path: &[Point],
    base: f64,
    unit_mm: f64,
) -> Map<String, Value> {
    let up = ids(values, FOLLOW_UP);
    let down = ids(values, FOLLOW_DOWN);
    if path.len() < 2 || (up.is_empty() && down.is_empty()) {
        return values.clone();
    }
    let mut built = values.clone();
    // Millimetres, as the values are read: an offset is stored in metres.
    let offset = |name: &str| values.get(name).and_then(Value::as_f64).unwrap_or(0.0) * MM;
    let own_base = base * unit_mm + offset("base_offset");
    let own_top = own_base + offset("unconnected_height");
    // The rays start at the wall's own base, in model units.
    let z = own_base / unit_mm;
    let last_top = values.get(LAST_TOP).and_then(Value::as_f64).map(|m| m * MM);
    let last_bottom = values
        .get(LAST_BOTTOM)
        .and_then(Value::as_f64)
        .map(|m| m * MM);
    let top = if up.is_empty() {
        own_top
    } else {
        reach(&bodies_for(doc, fresh, &up), path, z, true, unit_mm)
            .unwrap_or(last_top.unwrap_or(own_top))
    };
    let bottom = if down.is_empty() {
        own_base
    } else {
        reach(&bodies_for(doc, fresh, &down), path, z, false, unit_mm)
            .unwrap_or(last_bottom.unwrap_or(own_base))
    };
    let height = top - bottom;
    if height >= 1.0 {
        built.insert("top_mode".into(), "unconnected".into());
        built.insert(
            "base_offset".into(),
            ((bottom - base * unit_mm) / MM).into(),
        );
        built.insert("unconnected_height".into(), (height / MM).into());
    }
    built
}
