//! Importing a file's products, in millimetres: each product's exact extrusions (profile with holes,
//! swept along a direction, as a solid to build) and its triangulated face sets (as meshes), with its
//! class, name, GlobalId, storey, colour and property sets, and a count of what came in and what did
//! not. Anything else is counted by its type name with the reason it was not read.

use crate::attributes::{colours_of, properties_of};
use crate::body::{self, Item, item_ids_of};
use crate::levels::{storey_of_products, storeys};
use crate::model::{Frame, Lookup, PRODUCTS, length_unit_metres, product_frame};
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
        centre: Point,
        radius: f64,
        x: Point,
        y: Point,
    },
}

/// An exact extrusion: an outline with any holes, swept along a unit `direction` by `depth`, in
/// millimetres. A hole lies inside the outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Prism {
    pub outer: Outline,
    pub holes: Vec<Outline>,
    pub direction: Point,
    pub depth: f64,
    /// A simplification made to draw it, such as rounded corners drawn square; `None` when it is exact.
    pub simplified: Option<String>,
    /// Half-spaces that cut it, in the order they apply.
    pub clips: Vec<Clip>,
}

/// A half-space cutting a solid: the points `(x - origin) · normal >= 0`, in millimetres. The solid
/// loses them when `remove`, and keeps only them when not.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub origin: Point,
    pub normal: Point,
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
    pub id: u32,
    pub class: String,
    pub name: String,
    pub global_id: String,
    pub storey: Option<String>,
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
}

/// An opening's size in millimetres, and its operation as the file names it (for a door, such as
/// `SINGLE_SWING_LEFT`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opening {
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub operation: Option<String>,
}

pub use crate::body::Face;

/// What the import read, and what it did not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Products {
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
    let to_mm = metres * 1000.0;
    let lookup = Lookup::new(file);
    let names: BTreeMap<u32, String> = storeys(file).into_iter().map(|s| (s.id, s.name)).collect();
    let storey_of = storey_of_products(file);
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
        let bodies = bodies(&lookup, entity, &frame);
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
            opening: opening_of(entity, to_mm),
        };
        found.push((item, frame.origin));
    }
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
    Ok(out)
}

/// Every representation item of a product in model units in the root frame. What is not read is
/// recorded in `bodies.unread`, which leaves the whole product out.
fn bodies(lookup: &Lookup, entity: &Entity, frame: &Frame) -> Bodies {
    let mut bodies = Bodies::default();
    for (kind, read) in body::items_of(lookup, entity) {
        add_item(kind, read, frame, &mut bodies);
    }
    bodies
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
            Ok(prism) => bodies.prisms.push(prism),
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
            let mut inner = Bodies::default();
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
