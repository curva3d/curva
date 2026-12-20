//! Where a stair needs head room under a floor above it (spec `docs/specs/stairs.md`): the plan
//! outline of every tread whose walking surface, with `clearance` over it, would reach a ceiling.
//! `SlabSubtractStairClearance` cuts it from the slab, `StairClearanceContour` draws it.
//!
//! The treads come from what OPO derives for the stair: its tread positions and heights, in the
//! stair's own frame. Each tread is a rectangle or, for winders, a quadrilateral, so a tread's
//! outline is exact and the union of the treads is the opening.

use crate::convert::MM;
use crate::stairs::{self, L_SHAPED, PATH, STRAIGHT, Values, WALKLINE};
use crate::walls::WallError;
use curva_document::opo::OpoObject;
use curva_kernel::Point;
use geo::{BooleanOps, Coord, LineString, MultiPolygon, Polygon};
use serde_json::Value;

/// One tread: its corners in the stair's frame (metres) and the height of its surface above the
/// stair's bottom.
struct Tread {
    corners: Vec<[f64; 2]>,
    z: f64,
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(0.0)
}

fn numbers(value: &Value) -> Vec<f64> {
    value
        .as_array()
        .map(|a| a.iter().map(number).collect())
        .unwrap_or_default()
}

fn point(value: &Value) -> Option<[f64; 2]> {
    let a = value.as_array()?;
    Some([number(a.first()?), number(a.get(1)?)])
}

fn rectangle(x: [f64; 2], y: [f64; 2]) -> Vec<[f64; 2]> {
    vec![[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]]
}

/// The treads of a straight stair: each from its front to its back, as wide as the stair.
fn straight_treads(stair: &Derived<'_>) -> Result<Vec<Tread>, WallError> {
    let x = numbers(&stair.get("tread_x")?);
    let depth = numbers(&stair.get("tread_d")?);
    let riser = number(&stair.get("riser")?);
    let half = number(&stair.get("hw")?);
    Ok(x.iter()
        .zip(&depth)
        .enumerate()
        .map(|(n, (x, d))| Tread {
            corners: rectangle([*x, x + d], [-half, half]),
            z: (n as f64 + 1.0) * riser,
        })
        .collect())
}

/// The treads of an L-shaped stair, for a left turn and mirrored for a right one: the first
/// flight, the landing or winders, then the second flight, which climbs along +y.
fn l_shaped_treads(stair: &Derived<'_>) -> Result<Vec<Tread>, WallError> {
    let k = number(&stair.get("k")?).round() as usize;
    let n2 = number(&stair.get("n2")?).round() as usize;
    let winders = number(&stair.get("wn")?).round() as usize;
    let (riser, going) = (number(&stair.get("riser")?), stair.parameter("going", 0.28));
    let (half, run1) = (number(&stair.get("hw")?), number(&stair.get("run1")?));
    let width = half * 2.0;
    let z_land = number(&stair.get("z_land")?);
    let mut treads = Vec::new();
    for j in 1..k {
        let x = (j as f64 - 1.0) * going;
        treads.push(Tread {
            corners: rectangle([x, x + going], [-half, half]),
            z: j as f64 * riser,
        });
    }
    if winders <= 1 {
        treads.push(Tread {
            corners: rectangle([run1, run1 + width], [-half, half]),
            z: z_land,
        });
    } else {
        let polys = stair.get("winder_polys")?;
        for (n, poly) in polys.as_array().into_iter().flatten().enumerate() {
            let corners: Vec<[f64; 2]> = poly
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(point)
                .collect();
            treads.push(Tread {
                corners,
                z: z_land + n as f64 * riser,
            });
        }
    }
    let z2 = z_land + (winders.max(1) as f64 - 1.0) * riser;
    for i in 1..n2 {
        let y = half + (i as f64 - 1.0) * going;
        treads.push(Tread {
            corners: rectangle([run1, run1 + width], [y, y + going]),
            z: z2 + i as f64 * riser,
        });
    }
    if stair.text("turn") == "right" {
        for tread in &mut treads {
            tread.corners.iter_mut().for_each(|c| c[1] = -c[1]);
        }
    }
    Ok(treads)
}

/// The treads of a walkline stair, as OPO lists them: the corners and height of each.
fn walkline_treads(stair: &Derived<'_>) -> Result<Vec<Tread>, WallError> {
    let list = stair.get("treads_xy")?;
    Ok(list
        .as_array()
        .into_iter()
        .flatten()
        .map(|tread| Tread {
            corners: tread
                .get("poly")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(point)
                .collect(),
            z: tread.get("z").map_or(0.0, number),
        })
        .collect())
}

/// A stair evaluated, for reading what OPO derives.
struct Derived<'a> {
    stair: &'a OpoObject,
    path: &'a [Point],
    unit: f64,
}

impl Derived<'_> {
    fn get(&self, name: &str) -> Result<Value, WallError> {
        stairs::value(
            &self.stair.opo_type,
            self.path,
            &self.stair.values,
            self.unit,
            name,
        )
    }

    /// A setting the stair has, or the type's own.
    fn parameter(&self, name: &str, otherwise: f64) -> f64 {
        self.stair
            .values
            .get(name)
            .and_then(Value::as_f64)
            .or_else(|| self.get(name).ok().and_then(|v| v.as_f64()))
            .unwrap_or(otherwise)
    }

    fn text(&self, name: &str) -> String {
        let own: &Values = &self.stair.values;
        own.get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .or_else(|| self.get(name).ok().and_then(|v| v.as_str().map(str::to_owned)))
            .unwrap_or_default()
    }
}

/// The plan outlines, in the model's unit and where the stair stands, of every part of `stair`
/// whose surface is higher than `ceiling` less `clearance` (both heights in the model's unit,
/// `ceiling` the underside of the floor above): the opening that floor needs. Touching treads
/// are one outline.
///
/// # Errors
///
/// When the object is not a stair or OPO cannot evaluate it.
pub fn footprint(
    stair: &OpoObject,
    unit: f64,
    ceiling: f64,
    clearance: f64,
) -> Result<Vec<Vec<Point>>, WallError> {
    let path = stair
        .inputs
        .get(PATH)
        .filter(|p| p.len() >= 2)
        .ok_or_else(|| WallError("the stair has no path".into()))?;
    let derived = Derived {
        stair,
        path,
        unit,
    };
    let treads = match stair.opo_type.as_str() {
        STRAIGHT => straight_treads(&derived)?,
        L_SHAPED => l_shaped_treads(&derived)?,
        WALKLINE => walkline_treads(&derived)?,
        other => return Err(WallError(format!("{other} is not a stair"))),
    };
    let (origin, angle) = stairs::frame_of(&stair.opo_type, path, &stair.values, unit)?;
    let (sin, cos) = angle.sin_cos();
    let base = origin[2];
    let reach = ceiling - clearance;
    let place = |c: &[f64; 2]| -> Coord<f64> {
        let (x, y) = (c[0] * MM / unit, c[1] * MM / unit);
        Coord {
            x: origin[0] + x * cos - y * sin,
            y: origin[1] + x * sin + y * cos,
        }
    };
    let mut open: Option<MultiPolygon<f64>> = None;
    for tread in treads
        .iter()
        .filter(|t| base + t.z * MM / unit > reach + 1e-6 && t.corners.len() >= 3)
    {
        let ring: Vec<Coord<f64>> = tread.corners.iter().map(place).collect();
        let polygon = MultiPolygon::new(vec![Polygon::new(LineString::new(ring), Vec::new())]);
        open = Some(match open {
            Some(so_far) => so_far.union(&polygon),
            None => polygon,
        });
    }
    let z = base;
    Ok(open
        .into_iter()
        .flat_map(|m| m.0)
        .map(|polygon| {
            let mut ring: Vec<Point> = polygon
                .exterior()
                .coords()
                .map(|c| [c.x, c.y, z])
                .collect();
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            ring
        })
        .filter(|ring| ring.len() >= 3)
        .collect())
}


/// The parts of `rings` that lie inside `outline`, in plan, as rings of their own at the height
/// of `outline`'s first point: the openings a floor takes from a stair, kept to the floor.
#[must_use]
pub fn within(outline: &[Point], rings: &[Vec<Point>]) -> Vec<Vec<Point>> {
    let polygon = |ring: &[Point]| {
        let coords: Vec<Coord<f64>> = ring.iter().map(|p| Coord { x: p[0], y: p[1] }).collect();
        MultiPolygon::new(vec![Polygon::new(LineString::new(coords), Vec::new())])
    };
    let z = outline.first().map_or(0.0, |p| p[2]);
    let floor = polygon(outline);
    rings
        .iter()
        .flat_map(|ring| floor.intersection(&polygon(ring)).0)
        .map(|polygon| {
            let mut ring: Vec<Point> = polygon
                .exterior()
                .coords()
                .map(|c| [c.x, c.y, z])
                .collect();
            if ring.len() > 1 && ring.first() == ring.last() {
                ring.pop();
            }
            ring
        })
        .filter(|ring| ring.len() >= 3)
        .collect()
}

/// A stair's rise in the model's unit, as OPO takes it from its settings.
///
/// # Errors
///
/// When the stair cannot be evaluated.
pub fn rise(stair: &OpoObject, unit: f64) -> Result<f64, WallError> {
    let path = stair
        .inputs
        .get(PATH)
        .ok_or_else(|| WallError("the stair has no path".into()))?;
    let metres = stairs::value(&stair.opo_type, path, &stair.values, unit, "total_rise")?;
    Ok(metres.as_f64().unwrap_or(0.0) * MM / unit)
}
