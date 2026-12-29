//! Importing a file's products, in millimetres: each product's exact extrusions (profile with holes,
//! swept along a direction, as a solid to build) and its triangulated face sets (as meshes), with its
//! class, name, GlobalId, storey, colour and property sets, and a count of what came in and what did
//! not. Anything else is counted by its type name with the reason it was not read.

use crate::attributes::{colours_of, properties_of};
use crate::body::{self, Item, Profile, item_ids_of};
use crate::levels::{storey_of_products, storeys};
use crate::model::{Frame, Lookup, PRODUCTS, length_unit_metres, placement, product_frame};
use crate::place;
use crate::read::{Entity, File, Value};
use std::collections::BTreeMap;

/// A point in millimetres.
pub type Point = [f64; 3];

/// A profile in the world, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub enum Outline {
    /// A closed polygon, corners in order and not repeating the first.
    Polygon(Vec<Point>),
    /// A circle: its centre, its radius, and two unit axes in its plane.
    Circle {
        /// The centre.
        centre: Point,
        /// The radius.
        radius: f64,
        /// The x.
        x: Point,
        /// The y.
        y: Point,
    },
}

/// An exact extrusion: an outline with any holes, swept along a unit `direction` by `depth`, in
/// millimetres. A hole lies inside the outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Prism {
    /// The outer.
    pub outer: Outline,
    /// The holes.
    pub holes: Vec<Outline>,
    /// The direction.
    pub direction: Point,
    /// The depth.
    pub depth: f64,
    /// A simplification made to draw it, such as rounded corners drawn square; `None` when it is exact.
    pub simplified: Option<String>,
    /// Half-spaces that cut it, in the order they apply.
    pub clips: Vec<Clip>,
    /// Boxes taken out of it, such as its openings, in millimetres.
    pub cuts: Vec<Cut>,
}

/// A box taken out of a solid, such as an opening: its corner, two unit axes, and its size along
/// those axes and along their cross product, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    /// The corner.
    pub corner: Point,
    /// The x.
    pub x: Point,
    /// The y.
    pub y: Point,
    /// The size.
    pub size: Point,
    /// The opening element this box came from, by its number.
    pub opening: u32,
    /// The door or window that fills the opening (IFCRELFILLSELEMENT), by its number, if any.
    pub filler: Option<u32>,
}

/// A half-space cutting a solid: the points `(x - origin) · normal >= 0`, in millimetres. The solid
/// loses them when `remove`, and keeps only them when not.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    /// The origin.
    pub origin: Point,
    /// The normal.
    pub normal: Point,
    /// The remove.
    pub remove: bool,
    /// For a bounded half-space, the outline of its bound (the half-space is the prism over it, along
    /// `normal`); `None` for a plane that is not bounded.
    pub boundary: Option<Vec<Point>>,
}

impl Prism {
    /// Its volume in cubic millimetres before any clip: the outer area less the holes, times the depth.
    #[must_use]
    pub fn volume(&self) -> f64 {
        let holes: f64 = self.holes.iter().map(outline_area).sum();
        (outline_area(&self.outer) - holes) * self.depth
    }
}

/// One product as imported: what it is, what it is given, and its solids and meshes.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    /// The id.
    pub id: u32,
    /// The class.
    pub class: String,
    /// The name.
    pub name: String,
    /// The global id.
    pub global_id: String,
    /// The storey.
    pub storey: Option<String>,
    /// The colour.
    pub colour: Option<[f32; 3]>,
    /// The property sets, as `(set.property, value)` text.
    pub properties: Vec<(String, String)>,
    /// Exact extrusions: solids to build, not meshes.
    pub prisms: Vec<Prism>,
    /// Planar faces, with their holes, in millimetres. They are triangulated where they are drawn.
    pub faces: Vec<Face>,
    /// Where the product's own frame starts, in millimetres.
    pub origin: Point,
    /// The unit direction of the product's own x axis (its width, for a door or window).
    pub x_axis: Point,
    /// A door's or window's size and operation, for a product that is an opening.
    pub opening: Option<Opening>,
    /// The product's material layers, when its layer set is given.
    pub layers: Option<LayerStack>,
    /// A slab's IFC predefined type, such as `ROOF`; `None` for other products.
    pub predefined: Option<String>,
    /// The wall, by its number, whose opening this door or window fills, when the file's relations
    /// (IFCRELVOIDSELEMENT and IFCRELFILLSELEMENT) say so.
    pub host: Option<u32>,
}

/// An opening's size in millimetres, and its operation as the file names it (for a door, such as
/// `SINGLE_SWING_LEFT`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opening {
    /// Width in millimetres, when the file gives one.
    pub width: Option<f64>,
    /// Height in millimetres, when the file gives one.
    pub height: Option<f64>,
    /// The operation the file names, when it gives one.
    pub operation: Option<String>,
}

pub use crate::body::Face;
pub use crate::materials::MaterialLayer;

/// A product's material layers, as its layer set gives them: each layer in the order the file lists
/// them, the unit world direction they run in (already signed by the file's sense), and the set's
/// offset from the reference line, in millimetres.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerStack {
    /// The layers, in the order the file lists them.
    pub layers: Vec<MaterialLayer>,
    /// Unit world direction the layers run in, signed by the file's sense.
    pub direction: Point,
    /// Offset from the reference line, in millimetres.
    pub offset: f64,
}

fn layer_stack(set: &crate::materials::LayerSet, frame: &Frame) -> LayerStack {
    let axis = match set.direction.as_str() {
        "AXIS1" => frame.x,
        "AXIS3" => frame.z,
        _ => frame.y,
    };
    let sense = if set.sense_positive { 1.0 } else { -1.0 };
    LayerStack {
        layers: set.layers.clone(),
        direction: axis.map(|c| c * sense),
        offset: set.offset,
    }
}

/// What the import read, and what it did not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Products {
    /// The imported.
    pub imported: Vec<Imported>,
    /// What was left out, by class (or item type) and the reason.
    pub left_out: BTreeMap<(String, String), u32>,
    /// Solids drawn with a named simplification, by class and the simplification (such as rounded
    /// corners drawn square).
    pub simplified: BTreeMap<(String, String), u32>,
    /// Imported products that lie in no storey.
    pub without_storey: u32,
    /// The move applied to bring a far-off model near the origin, in millimetres.
    pub shift_mm: Option<Point>,
}

/// The bodies of one product, in model units in the root frame.
#[derive(Default)]
struct Bodies {
    /// The product's openings, each as the box it takes out, or the reason it cannot be.
    openings: Vec<Result<Cut, String>>,
    prisms: Vec<Prism>,
    faces: Vec<Face>,
    /// What was not read, as (class or item type, reason).
    unread: Vec<(String, String)>,
}

/// Reads the products of a file, in millimetres.
///
/// # Errors
///
/// When the file declares no length unit, so its size cannot be known.
pub fn products(file: &File) -> Result<Products, String> {
    let metres = length_unit_metres(file).ok_or("the file declares no length unit")?;
    let lookup = Lookup::new(file);
    let names: BTreeMap<u32, String> = storeys(file).into_iter().map(|s| (s.id, s.name)).collect();
    let storey_of = storey_of_products(file);
    let voids = openings_of(file);
    let fills = fillers_of(file);
    let hosts = hosts_of_fillers(&voids, &fills);
    let layer_sets = crate::materials::layer_sets_of(file, metres * 1000.0);
    let colours = colours_of(file);
    let props = properties_of(file);
    let mut out = Products::default();
    // Model units until the shift is known.
    let mut found: Vec<(Imported, Point)> = Vec::new();
    for entity in &file.entities {
        if !PRODUCTS.contains(&entity.kind.as_str()) {
            continue;
        }
        let class = entity.kind.clone();
        if class == "IFCOPENINGELEMENT" {
            count(&mut out, class, "an opening, cut into its host".to_owned());
            continue;
        }
        let frame = match product_frame(&lookup, entity) {
            Ok(frame) => frame,
            Err(reason) => {
                count(&mut out, class, reason);
                continue;
            }
        };
        let opening_ids = voids.get(&entity.id).cloned().unwrap_or_default();
        let bodies = bodies(&lookup, entity, &frame, &opening_ids, &fills, &mut out);
        // A product with any part unread is left out whole: a wall drawn with a third of its body would
        // come in the wrong size without a word about it.
        if let Some((kind, reason)) = bodies.unread.first() {
            count(
                &mut out,
                class,
                format!("part of its body is not read yet: {kind}: {reason}"),
            );
            continue;
        }
        if bodies.prisms.is_empty() && bodies.faces.is_empty() {
            count(&mut out, class, "no body read".to_owned());
            continue;
        }
        let colour = item_ids_of(&lookup, entity)
            .iter()
            .find_map(|item| colours.get(item))
            .map(|c| c.map(|v| v as f32));
        let item = Imported {
            id: entity.id,
            class,
            name: text_arg(entity, 2),
            global_id: text_arg(entity, 0),
            storey: storey_of
                .get(&entity.id)
                .and_then(|s| names.get(s))
                .cloned(),
            colour,
            properties: props.get(&entity.id).cloned().unwrap_or_default(),
            prisms: bodies.prisms,
            faces: bodies.faces,
            origin: frame.origin,
            x_axis: frame.x,
            opening: opening_of(entity, metres * 1000.0),
            layers: layer_sets
                .get(&entity.id)
                .map(|set| layer_stack(set, &frame)),
            predefined: predefined_of(entity),
            host: hosts.get(&entity.id).copied(),
        };
        found.push((item, frame.origin));
    }
    settle(found, &mut out, metres);
    Ok(out)
}

/// Moves the products near the origin when the file is far off, and turns them into millimetres.
fn settle(found: Vec<(Imported, Point)>, out: &mut Products, metres: f64) {
    let to_mm = metres * 1000.0;
    let origins: Vec<Point> = found.iter().map(|(_, origin)| *origin).collect();
    let shift = place::shift_for(&origins, place::FAR_METRES / metres);
    for (mut item, _) in found {
        if item.storey.is_none() {
            out.without_storey += 1;
        }
        item.origin = place_point(item.origin, shift, to_mm);
        for face in &mut item.faces {
            move_face(face, shift, to_mm);
        }
        for prism in &mut item.prisms {
            move_prism(prism, shift, to_mm);
            if let Some(note) = &prism.simplified {
                *out.simplified
                    .entry((item.class.clone(), note.clone()))
                    .or_insert(0) += 1;
            }
        }
        out.imported.push(item);
    }
    out.shift_mm = shift.map(|s| s.map(|c| c * to_mm));
}

/// Every representation item of a product in model units in the root frame. What is not read is
/// recorded in `bodies.unread`, which leaves the whole product out.
fn bodies(
    lookup: &Lookup,
    entity: &Entity,
    frame: &Frame,
    opening_ids: &[u32],
    fills: &BTreeMap<u32, u32>,
    out: &mut Products,
) -> Bodies {
    let mut bodies = Bodies {
        openings: opening_ids
            .iter()
            .map(|id| {
                cut_of_opening(lookup, *id).map(|mut cut| {
                    cut.filler = fills.get(id).copied();
                    cut
                })
            })
            .collect(),
        ..Bodies::default()
    };
    for (kind, read) in body::items_of(lookup, entity) {
        add_item(kind, read, frame, &mut bodies);
    }
    // Openings are cut from solids only: a product drawn as faces comes in with its openings shut.
    if !opening_ids.is_empty() && !bodies.faces.is_empty() {
        *out.simplified
            .entry((entity.kind.clone(), CAME_WITHOUT_OPENINGS.to_owned()))
            .or_insert(0) += 1;
    }
    bodies
}

/// The note on a product that came in without its openings cut.
const CAME_WITHOUT_OPENINGS: &str = "came in without its openings";

/// A slab's predefined type (its `PredefinedType`, the ninth attribute), as the file names it.
fn predefined_of(entity: &Entity) -> Option<String> {
    match (entity.kind.as_str(), entity.args.get(8)) {
        ("IFCSLAB", Some(Value::Enum(name))) => Some(name.clone()),
        _ => None,
    }
}

/// Each product's openings, from the relations that void it.
fn openings_of(file: &File) -> BTreeMap<u32, Vec<u32>> {
    let mut out: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for rel in file
        .entities
        .iter()
        .filter(|e| e.kind == "IFCRELVOIDSELEMENT")
    {
        if let (Some(Value::Ref(host)), Some(Value::Ref(opening))) =
            (rel.args.get(4), rel.args.get(5))
        {
            out.entry(*host).or_default().push(*opening);
        }
    }
    out
}

/// The box an opening takes out of its host: an extrusion of a rectangle, straight along its own z.
/// Anything else is named as the reason it cannot be cut.
fn cut_of_opening(lookup: &Lookup, opening: u32) -> Result<Cut, String> {
    let entity = lookup.get(opening)?;
    let placed = match entity.args.get(5) {
        Some(Value::Ref(p)) => placement(lookup, *p, 0)?,
        _ => return Err("an opening has no placement".to_owned()),
    };
    let mut items = body::items_of(lookup, entity);
    if items.len() != 1 {
        return Err("an opening without exactly one body is not cut yet".to_owned());
    }
    let Item::Extrusion {
        position,
        direction,
        depth,
        profile: Profile::Polygon { outline, holes, .. },
    } = items.remove(0).1?
    else {
        return Err("an opening that is not a polygon extrusion is not cut yet".to_owned());
    };
    if !holes.is_empty() || outline.len() != 4 || direction != [0.0, 0.0, 1.0] {
        return Err(
            "an opening that is not a rectangle straight along its own z is not cut yet".to_owned(),
        );
    }
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in &outline {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    if outline
        .iter()
        .any(|p| (0..2).any(|i| p[i] != lo[i] && p[i] != hi[i]))
    {
        return Err("an opening that is not a rectangle is not cut yet".to_owned());
    }
    let frame = position.within(&placed);
    // The box runs along the cross of its x and y axes: start it at the end that makes that the
    // extrusion's way.
    let start_z = if dot(cross(frame.x, frame.y), frame.z) >= 0.0 {
        0.0
    } else {
        depth
    };
    Ok(Cut {
        corner: frame.apply([lo[0], lo[1], start_z]),
        x: frame.x,
        y: frame.y,
        size: [hi[0] - lo[0], hi[1] - lo[1], depth],
        opening,
        filler: None,
    })
}

/// The door or window that fills each opening, by the opening's number (IFCRELFILLSELEMENT).
fn fillers_of(file: &File) -> BTreeMap<u32, u32> {
    let mut out = BTreeMap::new();
    for rel in file
        .entities
        .iter()
        .filter(|e| e.kind == "IFCRELFILLSELEMENT")
    {
        if let (Some(Value::Ref(opening)), Some(Value::Ref(filler))) =
            (rel.args.get(4), rel.args.get(5))
        {
            out.insert(*opening, *filler);
        }
    }
    out
}

/// The wall each door or window is in, by the door or window's number: the wall that voids the
/// opening the door or window fills.
fn hosts_of_fillers(
    voids: &BTreeMap<u32, Vec<u32>>,
    fills: &BTreeMap<u32, u32>,
) -> BTreeMap<u32, u32> {
    let mut out = BTreeMap::new();
    for (wall, openings) in voids {
        for opening in openings {
            if let Some(filler) = fills.get(opening) {
                out.insert(*filler, *wall);
            }
        }
    }
    out
}

/// Gives a solid the cuts of its product's openings, all or none: a solid whose openings cannot all be
/// cut comes in without them, and is named as such.
fn apply_cuts(prism: &mut Prism, openings: &[Result<Cut, String>]) {
    if openings.is_empty() {
        return;
    }
    if openings.iter().all(Result::is_ok) {
        prism.cuts = openings.iter().flatten().cloned().collect();
    } else {
        prism.simplified = Some(match prism.simplified.take() {
            Some(note) => format!("{note}; {CAME_WITHOUT_OPENINGS}"),
            None => CAME_WITHOUT_OPENINGS.to_owned(),
        });
    }
}

/// One item read into `bodies`, placed by `frame` (its frame in the root). A mapped item's items go in
/// under its transform, which is itself placed by `frame`.
fn add_item(kind: String, read: Result<Item, String>, frame: &Frame, bodies: &mut Bodies) {
    match read {
        Ok(Item::Extrusion {
            position,
            direction,
            depth,
            profile,
        }) => match prism_of(&position.within(frame), direction, depth, &profile) {
            Ok(mut prism) => {
                apply_cuts(&mut prism, &bodies.openings);
                bodies.prisms.push(prism);
            }
            Err(reason) => bodies.unread.push((kind, reason)),
        },
        Ok(Item::Faces { faces }) => {
            bodies
                .faces
                .extend(faces.iter().map(|f| place_face(f, frame)));
        }
        Ok(Item::Mapped { transform, items }) => {
            let placed = transform.within(frame);
            for (inner_kind, inner) in items {
                add_item(inner_kind, inner, &placed, bodies);
            }
        }
        Ok(Item::Clipped {
            operand,
            half,
            remove,
            boundary,
        }) => {
            // The clip goes on the one extrusion it cuts. A clip on a chain of clips adds to the chain;
            // anything else is named, not guessed at.
            let mut inner = Bodies {
                openings: bodies.openings.clone(),
                ..Bodies::default()
            };
            add_item(kind.clone(), Ok(*operand), frame, &mut inner);
            bodies.unread.append(&mut inner.unread);
            if inner.faces.is_empty() && inner.prisms.len() == 1 {
                let placed = half.within(frame);
                let mut prism = inner.prisms.remove(0);
                prism.clips.push(Clip {
                    origin: placed.origin,
                    normal: placed.z,
                    remove,
                    boundary: boundary.map(|b| b.iter().map(|p| frame.apply(*p)).collect()),
                });
                bodies.prisms.push(prism);
            } else if !(inner.faces.is_empty() && inner.prisms.is_empty()) {
                bodies.unread.push((
                    kind,
                    "a clipping of something that is not one extrusion is not read yet".to_owned(),
                ));
            }
        }
        Err(reason) => bodies.unread.push((kind, reason)),
    }
}

mod geometry;
use geometry::*;

fn count(out: &mut Products, kind: String, reason: String) {
    *out.left_out.entry((kind, reason)).or_insert(0) += 1;
}

/// A door's or window's size and, for a door, its operation. IFC4 gives the overall height at
/// argument 8, the overall width at 9, and a door's operation type at 11. Lengths are in millimetres.
fn opening_of(entity: &Entity, to_mm: f64) -> Option<Opening> {
    if !matches!(entity.kind.as_str(), "IFCDOOR" | "IFCWINDOW") {
        return None;
    }
    let length = |at: usize| {
        entity
            .args
            .get(at)
            .and_then(crate::model::number)
            .map(|v| v * to_mm)
    };
    let operation = match entity.args.get(11) {
        Some(Value::Enum(name)) if entity.kind == "IFCDOOR" => Some(name.clone()),
        _ => None,
    };
    Some(Opening {
        width: length(9),
        height: length(8),
        operation,
    })
}

fn text_arg(entity: &Entity, at: usize) -> String {
    match entity.args.get(at) {
        Some(Value::Text(s)) => s.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests;
