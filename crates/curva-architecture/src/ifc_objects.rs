//! An imported file's walls, doors and windows as Curva's own objects. A product becomes a Curva wall
//! only when it is a straight, vertical extrusion of a rectangle with no clip and no hole; a door or
//! window becomes one only when its centre lies in such a wall. Everything else stays a solid.

use crate::convert::MM;
use crate::doors::{DOOR_TYPE, DoorSize};
use crate::walls::{WALL_TYPE, WallSettings};
use crate::windows::{Kind, WINDOW_TYPE, Window};
use curva_document::Document;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_ifc::import::{Imported, Outline, Prism};
use serde_json::json;
use std::collections::BTreeMap;

type P = [f64; 3];

/// How far, in millimetres, a corner or an edge may be off and still count as on it.
const TOL: f64 = 1.0;

/// A wall read from a rectangle: its centre line from `start` to `end` (both at its base), its base
/// height, its height and its thickness, all in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WallPlan {
    pub start: P,
    pub end: P,
    pub base: f64,
    pub height: f64,
    pub thickness: f64,
}

/// The wall a prism is, when it is one: a rectangle, extruded straight up (or down), with nothing cut.
pub(crate) fn wall_of(prism: &Prism) -> Option<WallPlan> {
    // A wall with openings cut into it stays a solid: its openings are the kernel's cuts, and a door in
    // one is drawn in the hole, not cut again.
    if !prism.holes.is_empty()
        || !prism.clips.is_empty()
        || !prism.cuts.is_empty()
        || prism.depth <= 0.0
    {
        return None;
    }
    let Outline::Polygon(c) = &prism.outer else {
        return None;
    };
    if c.len() != 4 {
        return None;
    }
    let d = unit(prism.direction)?;
    if d[0].abs() > 1e-9 || d[1].abs() > 1e-9 {
        return None;
    }
    let mut base = c[0][2];
    if c.iter().any(|p| (p[2] - base).abs() > TOL) {
        return None;
    }
    if d[2] < 0.0 {
        base -= prism.depth;
    }
    let e: Vec<P> = (0..4).map(|i| sub(c[(i + 1) % 4], c[i])).collect();
    for i in 0..4 {
        let (a, b) = (e[i], e[(i + 1) % 4]);
        if dot(a, b).abs() > TOL * length(a).max(length(b)) {
            return None;
        }
        if length(add(e[i], e[(i + 2) % 4])) > TOL {
            return None;
        }
    }
    let (l0, l1) = (length(e[0]), length(e[1]));
    if l0.min(l1) <= TOL || l0.max(l1) <= 2.0 * TOL || (l0 - l1).abs() <= TOL {
        return None;
    }
    let (start, end, thickness) = if l0 > l1 {
        (mid(c[3], c[0]), mid(c[1], c[2]), l1)
    } else {
        (mid(c[0], c[1]), mid(c[2], c[3]), l0)
    };
    Some(WallPlan {
        start: [start[0], start[1], base],
        end: [end[0], end[1], base],
        base,
        height: prism.depth,
        thickness,
    })
}

/// The object a wall plan becomes: Curva's wall, on its centre line, with one layer of its thickness.
pub(crate) fn wall_object(plan: &WallPlan) -> OpoObject {
    let mut values = WallSettings {
        height: plan.height,
        ..WallSettings::default()
    }
    .values();
    values.insert(
        "layers".into(),
        json!([{
            "material": "concrete_block",
            "thickness": plan.thickness / MM,
            "function": "structure",
            "core": true
        }]),
    );
    let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, vec![plan.start, plan.end]);
    for (name, value) in values {
        object = object.with_value(&name, value);
    }
    object
}

/// The wall an opening's centre lies in, and how far along that wall it is from the wall's start.
/// The nearest wall wins when more than one holds it.
pub(crate) fn host_of(walls: &[WallPlan], centre: P) -> Option<(usize, f64)> {
    walls
        .iter()
        .enumerate()
        .filter_map(|(k, w)| {
            let run = sub(w.end, w.start);
            let len = length(run);
            let dir = unit(run)?;
            let rel = [centre[0] - w.start[0], centre[1] - w.start[1], 0.0];
            let along = dot(rel, dir);
            let across = length(sub(rel, scale(dir, along)));
            let inside = along >= -TOL && along <= len + TOL;
            (inside && across <= w.thickness / 2.0 + TOL).then_some((across, k, along))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, k, along)| (k, along))
}

/// Builds the walls, then the doors and windows that sit in them, as Curva's own objects. Returns the
/// pairs of an item's index and the object it became, so the caller can label each one. A door whose
/// operation Curva does not have becomes a single swing door, and that is counted in `simplified`.
pub(crate) fn build(
    doc: &mut Document,
    items: &[Imported],
    simplified: &mut BTreeMap<(String, String), u32>,
) -> Vec<(usize, u64)> {
    let mut made = Vec::new();
    let mut plans = Vec::new();
    let mut ids = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if !matches!(item.class.as_str(), "IFCWALL" | "IFCWALLSTANDARDCASE")
            || !item.faces.is_empty()
            || item.prisms.len() != 1
        {
            continue;
        }
        if let Some(plan) = wall_of(&item.prisms[0]) {
            let id = doc.add_opo(wall_object(&plan));
            made.push((i, id));
            plans.push(plan);
            ids.push(id);
        }
    }
    for (i, item) in items.iter().enumerate() {
        let window = match item.class.as_str() {
            "IFCDOOR" => false,
            "IFCWINDOW" => true,
            _ => continue,
        };
        let Some(opening) = item.opening.as_ref() else {
            continue;
        };
        let x = unit(item.x_axis).unwrap_or([1.0, 0.0, 0.0]);
        let centre = add(item.origin, scale(x, opening.width.unwrap_or(0.0) / 2.0));
        let Some((k, distance)) = host_of(&plans, centre) else {
            continue;
        };
        let hinge_flipped = opening
            .operation
            .as_deref()
            .is_some_and(|op| op.ends_with("RIGHT"));
        let kind = if window {
            Kind::Window(Window {
                sill: Some((item.origin[2] - plans[k].base).max(0.0)),
                panels: None,
                opens: None,
            })
        } else {
            if let Some(op) = opening.operation.as_deref() {
                if op != "SINGLE_SWING_LEFT" && op != "SINGLE_SWING_RIGHT" {
                    let note = format!("operation {op} is drawn as a single swing door");
                    *simplified.entry((item.class.clone(), note)).or_insert(0) += 1;
                }
            }
            Kind::Door
        };
        let size = DoorSize {
            width: opening.width,
            height: opening.height,
            kind,
        };
        let host = Host {
            hinge_flipped,
            ..Host::new(ids[k], distance)
        };
        let base = if window { WINDOW_TYPE } else { DOOR_TYPE };
        let mut object = OpoObject::new(base).hosted(host);
        for (name, value) in size.values() {
            object = object.with_value(&name, value);
        }
        made.push((i, doc.add_opo(object)));
    }
    made
}

fn unit(v: P) -> Option<P> {
    let n = length(v);
    (n > 1e-12).then(|| scale(v, 1.0 / n))
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn mid(a: P, b: P) -> P {
    scale(add(a, b), 0.5)
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: P) -> f64 {
    dot(a, a).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rectangle(z: f64) -> Vec<P> {
        vec![
            [0.0, 0.0, z],
            [4000.0, 0.0, z],
            [4000.0, 200.0, z],
            [0.0, 200.0, z],
        ]
    }

    fn prism(outer: Vec<P>, direction: P) -> Prism {
        Prism {
            outer: Outline::Polygon(outer),
            holes: Vec::new(),
            direction,
            depth: 3000.0,
            simplified: None,
            cuts: Vec::new(),
            clips: Vec::new(),
        }
    }

    #[test]
    fn a_straight_vertical_rectangle_is_a_wall_on_its_centre_line() {
        let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
        assert_eq!(plan.start, [0.0, 100.0, 0.0]);
        assert_eq!(plan.end, [4000.0, 100.0, 0.0]);
        assert_eq!(plan.thickness, 200.0);
        assert_eq!(plan.height, 3000.0);
    }

    #[test]
    fn a_wall_standing_on_a_lower_base_takes_its_base_from_the_extrusion_direction() {
        let plan = wall_of(&prism(rectangle(3000.0), [0.0, 0.0, -1.0])).expect("a wall");
        assert_eq!(plan.base, 0.0);
    }

    #[test]
    fn a_sloped_extrusion_stays_a_solid() {
        assert!(wall_of(&prism(rectangle(0.0), [0.0, 0.5, 1.0])).is_none());
    }

    #[test]
    fn a_square_pier_and_a_wall_with_a_clip_stay_solids() {
        let square = vec![
            [0.0, 0.0, 0.0],
            [200.0, 0.0, 0.0],
            [200.0, 200.0, 0.0],
            [0.0, 200.0, 0.0],
        ];
        assert!(wall_of(&prism(square, [0.0, 0.0, 1.0])).is_none());
        let mut clipped = prism(rectangle(0.0), [0.0, 0.0, 1.0]);
        clipped.clips.push(curva_ifc::import::Clip {
            origin: [0.0, 0.0, 1350.0],
            normal: [0.0, 0.0, 1.0],
            remove: true,
            boundary: None,
        });
        assert!(wall_of(&clipped).is_none());
    }

    #[test]
    fn an_opening_centred_in_a_wall_is_hosted_at_its_distance_along_it() {
        let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
        assert_eq!(
            host_of(&[plan.clone()], [1450.0, 100.0, 0.0]),
            Some((0, 1450.0))
        );
        assert_eq!(host_of(&[plan], [5000.0, 100.0, 0.0]), None);
    }

    #[test]
    fn a_wall_object_carries_its_height_and_one_layer_of_its_thickness() {
        let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
        let object = wall_object(&plan);
        assert_eq!(object.opo_type, WALL_TYPE);
        assert_eq!(object.values["layers"][0]["thickness"], json!(0.2));
        assert_eq!(object.values["unconnected_height"], json!(3.0));
    }
}
