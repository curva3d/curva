//! An imported file's walls, slabs, doors and windows as Curva's own objects. A product becomes a Curva
//! wall only when it is a straight, vertical extrusion of a rectangle with no clip, cut or hole; a slab
//! when it is a vertical extrusion of a flat outline with holes; a door or window when its centre lies
//! in such a wall. Everything else stays a solid.

use crate::convert::MM;
use crate::doors::{DOOR_TYPE, DoorSize};
use crate::slabs::{self, BOUNDARY, SLAB_TYPE, hole};
use crate::walls::{WALL_TYPE, WallSettings};
use crate::windows::{Kind, WINDOW_TYPE, Window};
use curva_document::Document;
use curva_document::opo::{Host, OpoObject, PATH};
use curva_ifc::import::{Cut, Imported, LayerStack, Outline, Prism};
use serde_json::{Value, json};
use std::collections::BTreeMap;

type P = [f64; 3];

/// How far, in millimetres, a corner or an edge may be off and still count as on it.
const TOL: f64 = 1.0;

/// The material a layer gets when Curva has no material of its name. Curva has no neutral material
/// yet; this name has no hatch, so it shows plain.
pub(crate) const NEUTRAL: &str = "neutral";

/// The materials Curva has by name. An IFC material whose name matches one of these (ignoring case,
/// spaces and hyphens) takes it; any other becomes [`NEUTRAL`].
const KNOWN: [&str; 9] = [
    "concrete_block",
    "reinforced_concrete",
    "plaster",
    "plasterboard",
    "brick_masonry",
    "rigid_insulation",
    "mineral_wool",
    "render",
    "cement_screed",
];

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

/// A flat slab: its outline and holes at its base, its base height and its thickness (its depth).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SlabPlan {
    pub outer: Vec<P>,
    pub holes: Vec<Vec<P>>,
    pub base: f64,
    pub thickness: f64,
}

impl SlabPlan {
    /// The area of the slab in square millimetres: the outline less its holes.
    pub(crate) fn area(&self) -> f64 {
        ring_area(&self.outer) - self.holes.iter().map(|h| ring_area(h)).sum::<f64>()
    }
}

/// The layers of an object, from its front to its back: each one's Curva material, its thickness in
/// millimetres, and the material name the file gave it (empty when it gave none). `note` says why the
/// layers were not kept as the file gives them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stack {
    pub layers: Vec<(String, f64, String)>,
    pub note: Option<&'static str>,
}

/// The layers of an object as drawn. The file's layers run along their direction; they are drawn from
/// the front, the side `front` points to, so they are reversed when they run the other way. A set
/// that does not add up to the thickness is drawn as one neutral layer, with a note.
pub(crate) fn stack_of(thickness: f64, layers: Option<&LayerStack>, front: P) -> Stack {
    let single = || Stack {
        layers: vec![(NEUTRAL.to_owned(), thickness, String::new())],
        note: None,
    };
    let Some(set) = layers.filter(|s| !s.layers.is_empty()) else {
        return single();
    };
    let total: f64 = set.layers.iter().map(|l| l.thickness).sum();
    if (total - thickness).abs() > TOL {
        return Stack {
            note: Some("its layers do not add up to its thickness; drawn as one neutral layer"),
            ..single()
        };
    }
    let mut layers: Vec<(String, f64, String)> = set
        .layers
        .iter()
        .map(|l| (curva_material(&l.material), l.thickness, l.material.clone()))
        .collect();
    if dot(set.direction, front) < 0.0 {
        layers.reverse();
    }
    Stack { layers, note: None }
}

/// The Curva material for an IFC material name, or [`NEUTRAL`] when Curva has none of that name.
fn curva_material(name: &str) -> String {
    let key: String = name
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c == ' ' || c == '-' { '_' } else { c })
        .collect();
    if KNOWN.contains(&key.as_str()) {
        key
    } else {
        NEUTRAL.to_owned()
    }
}

/// The layers as a wall or slab keeps them: material, thickness in metres, and function.
fn layers_json(stack: &Stack) -> Value {
    Value::Array(
        stack
            .layers
            .iter()
            .map(|(material, mm, _)| {
                json!({"material": material, "thickness": mm / MM, "function": "structure"})
            })
            .collect(),
    )
}

/// The wall a prism is, when it is one: a rectangle, extruded straight up (or down), with nothing cut.
pub(crate) fn wall_of(prism: &Prism) -> Option<WallPlan> {
    // Its openings (cuts) are checked on the wall by `openings_ok`: a filled one is left to its door
    // or window, which makes the hole itself.
    if !prism.holes.is_empty() || !prism.clips.is_empty() || prism.depth <= 0.0 {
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

/// The slab a prism is, when it is one: a vertical extrusion of a flat polygon outline with polygon
/// holes, with nothing cut or clipped.
pub(crate) fn slab_of(prism: &Prism) -> Option<SlabPlan> {
    if !prism.clips.is_empty() || prism.depth <= 0.0 {
        return None;
    }
    let Outline::Polygon(outer) = &prism.outer else {
        return None;
    };
    let mut holes = prism
        .holes
        .iter()
        .map(|h| match h {
            Outline::Polygon(points) => Some(points.clone()),
            Outline::Circle { .. } => None,
        })
        .collect::<Option<Vec<_>>>()?;
    let d = unit(prism.direction)?;
    if d[0].abs() > 1e-9 || d[1].abs() > 1e-9 || outer.len() < 3 {
        return None;
    }
    let base_z = outer[0][2];
    if outer
        .iter()
        .chain(holes.iter().flatten())
        .any(|p| (p[2] - base_z).abs() > TOL)
    {
        return None;
    }
    // An opening through the slab is a hole in its outline.
    for cut in &prism.cuts {
        holes.push(cut_footprint(cut, base_z, prism.depth)?);
    }
    let base = if d[2] < 0.0 {
        base_z - prism.depth
    } else {
        base_z
    };
    Some(SlabPlan {
        outer: outer.clone(),
        holes,
        base,
        thickness: prism.depth,
    })
}

/// The outline an opening makes in a slab's plane at height `z`, when the opening is horizontal and as
/// deep as the slab (`depth`). An opening that runs at an angle or only part way keeps the slab solid.
fn cut_footprint(cut: &Cut, z: f64, depth: f64) -> Option<Vec<P>> {
    if cut.x[2].abs() > 1e-9 || cut.y[2].abs() > 1e-9 || cut.size[2] < depth - TOL {
        return None;
    }
    let (ox, oy) = (cut.corner[0], cut.corner[1]);
    let at = |s: f64, t: f64| {
        [
            ox + cut.x[0] * s + cut.y[0] * t,
            oy + cut.x[1] * s + cut.y[1] * t,
            z,
        ]
    };
    let (a, b) = (cut.size[0], cut.size[1]);
    Some(vec![at(0.0, 0.0), at(a, 0.0), at(a, b), at(0.0, b)])
}

/// The object a slab plan becomes: Curva's slab, referenced to its bottom, with its outline and holes
/// at its base and its layers.
pub(crate) fn slab_object(plan: &SlabPlan, stack: &Stack) -> OpoObject {
    let at = |ring: &[P]| -> Vec<P> { ring.iter().map(|p| [p[0], p[1], plan.base]).collect() };
    let mut object = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, at(&plan.outer));
    for (i, h) in plan.holes.iter().enumerate() {
        object = object.with_input(&hole(i), at(h));
    }
    for (name, value) in slabs::values("bottom", 0.0) {
        object = object.with_value(&name, value);
    }
    object.with_value("layers", layers_json(stack))
}

/// The object a wall plan becomes: Curva's wall, on its centre line, with its layers.
pub(crate) fn wall_object(plan: &WallPlan, stack: &Stack) -> OpoObject {
    let mut values = WallSettings {
        height: plan.height,
        ..WallSettings::default()
    }
    .values();
    values.insert("layers".into(), layers_json(stack));
    let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, vec![plan.start, plan.end]);
    for (name, value) in values {
        object = object.with_value(&name, value);
    }
    object
}

/// Whether a wall's openings can all be left to Curva: each one must be filled by a door or window
/// that is hosted in this wall, and be a box through the wall. Anything else keeps the wall a solid,
/// with its cuts, and the reason is counted.
pub(crate) fn openings_ok(plan: &WallPlan, cuts: &[Cut], items: &[Imported]) -> Result<(), String> {
    for cut in cuts {
        // TODO(opening): an opening with nothing in it stays a hole in the solid until Curva has
        // Opening (on check/window-kind, not in main yet); then it becomes that object.
        let Some(filler) = cut.filler else {
            return Err("an opening with nothing in it is kept as a hole in the solid".to_owned());
        };
        if !through(plan, cut) {
            return Err(
                "an opening that is not a box through its wall is kept in the solid".to_owned(),
            );
        }
        let hosted = items
            .iter()
            .find(|i| i.id == filler)
            .and_then(|i| i.opening.as_ref().map(|o| (i, o)))
            .is_some_and(|(i, o)| {
                let x = unit(i.x_axis).unwrap_or([1.0, 0.0, 0.0]);
                let centre = add(i.origin, scale(x, o.width.unwrap_or(0.0) / 2.0));
                host_of(std::slice::from_ref(plan), centre).is_some()
            });
        if !hosted {
            return Err(
                "an opening whose door or window is not in this wall is kept in the solid"
                    .to_owned(),
            );
        }
    }
    Ok(())
}

/// Whether an opening's box runs through a wall: its three axes are the wall's run, its thickness
/// and up, and its size across the thickness is at least the thickness.
fn through(plan: &WallPlan, cut: &Cut) -> bool {
    let run = unit([
        plan.end[0] - plan.start[0],
        plan.end[1] - plan.start[1],
        0.0,
    ])
    .unwrap_or([1.0, 0.0, 0.0]);
    let frames = [run, [-run[1], run[0], 0.0], [0.0, 0.0, 1.0]];
    let axes = [cut.x, cut.y, cross(cut.x, cut.y)];
    let mut sizes = [0.0; 3];
    let mut used = [false; 3];
    for (i, axis) in axes.iter().enumerate() {
        let Some(j) = (0..3).find(|&j| dot(*axis, frames[j]).abs() > 1.0 - 1e-6) else {
            return false;
        };
        if used[j] {
            return false;
        }
        used[j] = true;
        sizes[j] = cut.size[i];
    }
    sizes[1] >= plan.thickness - TOL
}

fn cross(a: P, b: P) -> P {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The side of a wall its front is on: the left of its run, as Curva draws layers from the front.
fn front_of(plan: &WallPlan) -> P {
    let run = [
        plan.end[0] - plan.start[0],
        plan.end[1] - plan.start[1],
        0.0,
    ];
    let d = unit(run).unwrap_or([1.0, 0.0, 0.0]);
    [-d[1], d[0], 0.0]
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

/// Builds the walls, slabs, then the doors and windows that sit in the walls, as Curva's own objects.
/// Returns the pairs of an item's index and the object it became, so the caller can label each one.
/// The IFC material names are kept on each object. A door whose operation Curva does not have becomes
/// a single swing door, and that is counted in `simplified`, as a layer set that does not fit is.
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
            if let Err(reason) = openings_ok(&plan, &item.prisms[0].cuts, items) {
                *simplified.entry((item.class.clone(), reason)).or_insert(0) += 1;
                continue;
            }
            let stack = stack_of(plan.thickness, item.layers.as_ref(), front_of(&plan));
            count_note(simplified, &item.class, &stack);
            let id = doc.add_opo(wall_object(&plan, &stack));
            name_layers(doc, id, &stack);
            made.push((i, id));
            plans.push(plan);
            ids.push(id);
        }
    }
    for (i, item) in items.iter().enumerate() {
        if item.class != "IFCSLAB" || !item.faces.is_empty() || item.prisms.len() != 1 {
            continue;
        }
        if let Some(plan) = slab_of(&item.prisms[0]) {
            let stack = stack_of(plan.thickness, item.layers.as_ref(), [0.0, 0.0, -1.0]);
            count_note(simplified, &item.class, &stack);
            let id = doc.add_opo(slab_object(&plan, &stack));
            name_layers(doc, id, &stack);
            made.push((i, id));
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
            if let Some(op) = opening.operation.as_deref()
                && op != "SINGLE_SWING_LEFT"
                && op != "SINGLE_SWING_RIGHT"
            {
                let note = format!("operation {op} is drawn as a single swing door");
                *simplified.entry((item.class.clone(), note)).or_insert(0) += 1;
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

/// Counts a layer set that was drawn other than as the file gives it.
fn count_note(simplified: &mut BTreeMap<(String, String), u32>, class: &str, stack: &Stack) {
    if let Some(note) = stack.note {
        *simplified
            .entry((class.to_owned(), note.to_owned()))
            .or_insert(0) += 1;
    }
}

/// Keeps the file's material names on an object, so the IFC layers can be read back from it.
fn name_layers(doc: &mut Document, id: u64, stack: &Stack) {
    // A layer the file gives no material, or the neutral one, is shown as "No material".
    let names: Vec<String> = stack
        .layers
        .iter()
        .map(
            |(material, _, name)| match (name.as_str(), material.as_str()) {
                ("", NEUTRAL) => "No material".to_owned(),
                ("", _) => material.clone(),
                _ => name.clone(),
            },
        )
        .collect();
    if !names.is_empty() {
        doc.set_user_text(&[id], "IFC material", &names.join(" / "));
    }
}

fn ring_area(ring: &[P]) -> f64 {
    let n = ring.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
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

    fn layer(material: &str, mm: f64) -> curva_ifc::import::MaterialLayer {
        curva_ifc::import::MaterialLayer {
            material: material.to_owned(),
            name: String::new(),
            thickness: mm,
        }
    }

    fn names(stack: &Stack) -> Vec<String> {
        stack.layers.iter().map(|l| l.0.clone()).collect()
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
            host_of(std::slice::from_ref(&plan), [1450.0, 100.0, 0.0]),
            Some((0, 1450.0))
        );
        assert_eq!(host_of(&[plan], [5000.0, 100.0, 0.0]), None);
    }

    #[test]
    fn a_wall_object_carries_its_height_and_its_layers() {
        let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
        let stack = stack_of(plan.thickness, None, front_of(&plan));
        let object = wall_object(&plan, &stack);
        assert_eq!(object.opo_type, WALL_TYPE);
        assert_eq!(object.values["layers"][0]["material"], json!("neutral"));
        assert_eq!(object.values["layers"][0]["thickness"], json!(0.2));
        assert_eq!(object.values["unconnected_height"], json!(3.0));
    }

    #[test]
    fn a_three_layer_wall_comes_back_with_its_layers_on_the_right_side() {
        let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
        let file_layers = LayerStack {
            layers: vec![
                layer("Plaster", 50.0),
                layer("Concrete block", 100.0),
                layer("Render", 50.0),
            ],
            direction: [0.0, 1.0, 0.0],
            offset: 0.0,
        };
        // The file runs its layers toward +y, the left of this wall (its front): the order is kept.
        let toward_front = stack_of(plan.thickness, Some(&file_layers), front_of(&plan));
        assert_eq!(
            names(&toward_front),
            ["plaster", "concrete_block", "render"]
        );
        // Run away from the front: the order is reversed, so the file's last layer is at the front.
        let away = LayerStack {
            direction: [0.0, -1.0, 0.0],
            ..file_layers
        };
        let reversed = stack_of(plan.thickness, Some(&away), front_of(&plan));
        assert_eq!(names(&reversed), ["render", "concrete_block", "plaster"]);
    }

    #[test]
    fn a_layer_set_that_does_not_add_up_is_one_neutral_layer_with_a_note() {
        let short = LayerStack {
            layers: vec![layer("Plaster", 50.0)],
            direction: [0.0, 1.0, 0.0],
            offset: 0.0,
        };
        let stack = stack_of(200.0, Some(&short), [0.0, 1.0, 0.0]);
        assert_eq!(names(&stack), [NEUTRAL]);
        assert!(stack.note.is_some());
    }

    /// A 2100 mm high, 900 mm wide door at x = 1000 on the wall of `rectangle` (its centre at x = 1450).
    fn door_at(id: u32, x: f64) -> Imported {
        Imported {
            id,
            class: "IFCDOOR".to_owned(),
            name: String::new(),
            global_id: String::new(),
            storey: None,
            colour: None,
            properties: Vec::new(),
            prisms: Vec::new(),
            faces: Vec::new(),
            origin: [x, 0.0, 0.0],
            x_axis: [1.0, 0.0, 0.0],
            opening: Some(curva_ifc::import::Opening {
                width: Some(900.0),
                height: Some(2100.0),
                operation: None,
            }),
            layers: None,
        }
    }

    /// An opening box along the wall: 900 by 2100 mm, through a 200 mm wall, filled by `filler`.
    fn cut_through(filler: Option<u32>, across: f64) -> Cut {
        Cut {
            corner: [1000.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 0.0, 1.0],
            size: [900.0, 2100.0, across],
            opening: 1,
            filler,
        }
    }

    #[test]
    fn a_filled_opening_through_the_wall_leaves_the_wall_to_its_door() {
        let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
        let items = vec![door_at(7, 1000.0)];
        assert_eq!(
            openings_ok(&plan, &[cut_through(Some(7), 200.0)], &items),
            Ok(())
        );
    }

    #[test]
    fn an_unfilled_or_niche_opening_keeps_the_wall_a_solid() {
        let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
        let items = vec![door_at(7, 1000.0)];
        assert!(openings_ok(&plan, &[cut_through(None, 200.0)], &items).is_err());
        assert!(openings_ok(&plan, &[cut_through(Some(7), 100.0)], &items).is_err());
    }

    #[test]
    fn a_slab_with_an_opening_through_it_loses_the_opening_from_its_area() {
        let outer = vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 2000.0, 0.0],
            [0.0, 2000.0, 0.0],
        ];
        let slab = Prism {
            outer: Outline::Polygon(outer),
            holes: Vec::new(),
            direction: [0.0, 0.0, 1.0],
            depth: 200.0,
            simplified: None,
            cuts: vec![Cut {
                corner: [500.0, 500.0, 0.0],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                size: [1000.0, 1000.0, 200.0],
                opening: 2,
                filler: None,
            }],
            clips: Vec::new(),
        };
        let plan = slab_of(&slab).expect("a slab");
        assert!((plan.area() - (8e6 - 1e6)).abs() < 1.0, "{}", plan.area());
    }

    #[test]
    fn an_l_slab_with_a_square_hole_has_the_area_of_its_outline_less_the_hole() {
        let outer = vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 2000.0, 0.0],
            [2000.0, 2000.0, 0.0],
            [2000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        let square = vec![
            [500.0, 500.0, 0.0],
            [1500.0, 500.0, 0.0],
            [1500.0, 1500.0, 0.0],
            [500.0, 1500.0, 0.0],
        ];
        let slab = Prism {
            outer: Outline::Polygon(outer),
            holes: vec![Outline::Polygon(square)],
            direction: [0.0, 0.0, 1.0],
            depth: 200.0,
            simplified: None,
            cuts: Vec::new(),
            clips: Vec::new(),
        };
        let plan = slab_of(&slab).expect("a slab");
        assert_eq!(plan.thickness, 200.0);
        assert!((plan.area() - 11e6).abs() < 1.0, "{}", plan.area());
    }
}
