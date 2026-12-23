//! Walls that follow other objects (ExtendUp and ExtendDown picking them): a wall's top is where
//! the nearest body above it lies, its bottom where the nearest body below it lies. The bodies are
//! read from the followed objects' built copies, as the document keeps them, in the same units as
//! the wall's path (millimetres). A wall keeps the last top and bottom it had from them, for when
//! the followed object is deleted or no longer lies there.

use crate::convert::MM;
use curva_document::Document;
use curva_kernel::rays::RayScene;
use curva_kernel::{Body, Point};
use serde_json::{Map, Value};

/// The objects a wall's top follows, by id.
pub const FOLLOW_UP: &str = "follow_up";
/// The objects a wall's bottom follows, by id.
pub const FOLLOW_DOWN: &str = "follow_down";
/// The top and bottom the wall last had from the objects it follows, in metres above its path.
pub const LAST_TOP: &str = "follow_last_top";
/// See [`LAST_TOP`].
pub const LAST_BOTTOM: &str = "follow_last_bottom";

/// How far the rays look, in millimetres: well past any building.
const FAR: f64 = 1.0e7;

/// The ids a wall's values list under `key`.
#[must_use]
pub fn ids(values: &Map<String, Value>, key: &str) -> Vec<u64> {
    values
        .get(key)
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default()
}

/// The bodies an object is built as: its built copy's solids. Empty when it has none.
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

/// The distance from `point` along the unit `way` to the nearest of `bodies`, within `FAR`.
/// Found by halving the distance the bodies block: `blocked` says only whether anything is.
#[must_use]
pub fn nearest(doc: &Document, ids: &[u64], point: Point, way: Point) -> Option<f64> {
    let bodies: Vec<Body> = ids.iter().flat_map(|&id| bodies(doc, id)).collect();
    if bodies.is_empty() {
        return None;
    }
    let mut scene = RayScene::new(&bodies).ok()?;
    if !scene.blocked(point, way, FAR) {
        return None;
    }
    let (mut lo, mut hi) = (0.0, FAR);
    for _ in 0..48 {
        let mid = (lo + hi) / 2.0;
        if scene.blocked(point, way, mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    Some(hi)
}

/// The wall's values with its top and bottom taken from the objects it follows. `path` is its
/// path in millimetres, `base` the height of that path in millimetres. A side that follows nothing,
/// or finds nothing, keeps what the values give (or, when they had no last, what it had).
#[must_use]
pub fn values_on_objects(
    doc: &Document,
    values: &Map<String, Value>,
    path: &[Point],
    base: f64,
) -> Map<String, Value> {
    let up = ids(values, FOLLOW_UP);
    let down = ids(values, FOLLOW_DOWN);
    let (Some(first), Some(last)) = (path.first(), path.last()) else {
        return values.clone();
    };
    if up.is_empty() && down.is_empty() {
        return values.clone();
    }
    let mut built = values.clone();
    let offset = |name: &str| values.get(name).and_then(Value::as_f64).unwrap_or(0.0) * MM;
    let own_base = base + offset("base_offset");
    let own_top = own_base + offset("unconnected_height");
    let point = [
        (first[0] + last[0]) / 2.0,
        (first[1] + last[1]) / 2.0,
        base + offset("base_offset"),
    ];
    let last_top = values.get(LAST_TOP).and_then(Value::as_f64).map(|m| m * MM);
    let last_bottom = values
        .get(LAST_BOTTOM)
        .and_then(Value::as_f64)
        .map(|m| m * MM);
    let top = if up.is_empty() {
        own_top
    } else {
        nearest(doc, &up, point, [0.0, 0.0, 1.0])
            .map_or(last_top.unwrap_or(own_top), |d| point[2] + d)
    };
    let bottom = if down.is_empty() {
        own_base
    } else {
        nearest(doc, &down, point, [0.0, 0.0, -1.0])
            .map_or(last_bottom.unwrap_or(own_base), |d| point[2] - d)
    };
    let height = top - bottom;
    if height >= 1.0 {
        built.insert("top_mode".into(), "unconnected".into());
        built.insert("base_offset".into(), ((bottom - base) / MM).into());
        built.insert("unconnected_height".into(), (height / MM).into());
    }
    built
}

/// Whether a wall's values follow any of `stale` objects, so that the wall is stale too.
#[must_use]
pub fn follows_any(values: &Map<String, Value>, stale: &[u64]) -> bool {
    ids(values, FOLLOW_UP)
        .into_iter()
        .chain(ids(values, FOLLOW_DOWN))
        .any(|id| stale.contains(&id))
}

/// Where a wall's top (`up`) or bottom would be now, from the objects picked to follow: the
/// height in millimetres, from the wall's path at `base` (in millimetres). None when they lie
/// nowhere on its way. The command records it, as the last height the wall had.
#[must_use]
pub fn reach_now(doc: &Document, ids: &[u64], path: &[Point], base: f64, up: bool) -> Option<f64> {
    let (first, last) = (path.first()?, path.last()?);
    let point = [(first[0] + last[0]) / 2.0, (first[1] + last[1]) / 2.0, base];
    let way = [0.0, 0.0, if up { 1.0 } else { -1.0 }];
    nearest(doc, ids, point, way).map(|d| base + way[2] * d)
}
