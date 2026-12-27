//! The bodies of products: the representation items of a product, read into the shapes the file draws
//! them with. Read: extruded area solids whose profile is a rectangle, a hollow rectangle, an I-shape, a
//! circle, a hollow circle, a closed polyline, or a polyline with voids; and triangulated face sets.
//! Every other item is counted by its type name with the reason it was not read. Positions are in the
//! frame of the product's placement, not yet moved to the root.

use crate::model::{Frame, Lookup, axis2, direction, number, point};

/// How deep mapped items may nest before they are taken for a loop.
const MAX_MAPPED: u32 = 16;
use crate::read::{Entity, Value};

/// One representation item, read as far as this reader goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// An extruded area solid: the profile (in the plane of `position`, model units) swept along
    /// `direction` by `depth`.
    Extrusion {
        position: Frame,
        direction: [f64; 3],
        depth: f64,
        profile: Profile,
    },
    /// A triangulated face set: points, and triangles of indices into them (counted from 0).
    Faces {
        points: Vec<[f64; 3]>,
        triangles: Vec<[usize; 3]>,
    },
    /// A mapped item: the items of a shared representation, each read, placed by `transform` (the
    /// target of the mapping) in the frame of the product.
    Mapped {
        transform: Frame,
        items: Vec<(String, Result<Item, String>)>,
    },
    /// A solid cut by a half-space: `operand` with the half-space removed when `remove`, or kept
    /// (intersected) when not. The half-space is the points `(x - origin) · z >= 0` of `half`, in the
    /// frame of the product.
    Clipped {
        operand: Box<Item>,
        half: Frame,
        remove: bool,
    },
}

/// A profile in its own plane, in model units, about its origin.
#[derive(Clone, Debug, PartialEq)]
pub enum Profile {
    /// A closed outline with any holes in it, corners in order and not repeating the first. `simplified`
    /// names a simplification made to draw it (rounded corners drawn square), if any.
    Polygon {
        outline: Vec<[f64; 2]>,
        holes: Vec<Vec<[f64; 2]>>,
        simplified: Option<String>,
    },
    /// A circle of `radius`, with a round hole of radius `inner` in it when it is a ring.
    Circle { radius: f64, inner: Option<f64> },
}

/// The representation items of a product, each with its type name, read or not.
#[must_use]
pub fn items_of(lookup: &Lookup, product: &Entity) -> Vec<(String, Result<Item, String>)> {
    match representations(lookup, product) {
        Ok(items) => items,
        Err(reason) => vec![("representation".to_owned(), Err(reason))],
    }
}

/// The ids of the representation items of a product, in file order.
#[must_use]
pub fn item_ids_of(lookup: &Lookup, product: &Entity) -> Vec<u32> {
    let Some(Value::Ref(shape)) = product.args.get(6) else {
        return Vec::new();
    };
    let Ok(shape) = lookup.get(*shape) else {
        return Vec::new();
    };
    let Some(Value::List(reps)) = shape.args.get(2) else {
        return Vec::new();
    };
    reps.iter()
        .filter_map(|rep| match rep {
            Value::Ref(id) => lookup.get(*id).ok(),
            _ => None,
        })
        .filter_map(|rep| match rep.args.get(3) {
            Some(Value::List(items)) => Some(items),
            _ => None,
        })
        .flatten()
        .filter_map(|item| match item {
            Value::Ref(id) => Some(*id),
            _ => None,
        })
        .collect()
}

fn representations(
    lookup: &Lookup,
    product: &Entity,
) -> Result<Vec<(String, Result<Item, String>)>, String> {
    let Some(Value::Ref(shape)) = product.args.get(6) else {
        return Ok(Vec::new());
    };
    let shape = lookup.get(*shape)?;
    let Some(Value::List(reps)) = shape.args.get(2) else {
        return Err("its shape has no representations".to_owned());
    };
    let mut out = Vec::new();
    for rep in reps {
        let Value::Ref(rep_id) = rep else { continue };
        let rep = lookup.get(*rep_id)?;
        let Some(Value::List(items)) = rep.args.get(3) else {
            continue;
        };
        for item in items {
            if let Value::Ref(id) = item {
                let kind = lookup
                    .get(*id)
                    .map_or_else(|_| "unknown".to_owned(), |e| e.kind.clone());
                out.push((kind, read_item(lookup, *id)));
            }
        }
    }
    Ok(out)
}

/// Reads one representation item.
///
/// # Errors
///
/// When the item is of a kind this reader does not read yet, or is malformed; the reason names it.
pub fn read_item(lookup: &Lookup, id: u32) -> Result<Item, String> {
    read_at(lookup, id, 0)
}

/// An item read `depth` mapped items deep, so a mapped item that maps itself is refused.
fn read_at(lookup: &Lookup, id: u32, depth: u32) -> Result<Item, String> {
    if depth > MAX_MAPPED {
        return Err("mapped items nest too deep, or loop".to_owned());
    }
    let entity = lookup.get(id)?;
    match entity.kind.as_str() {
        "IFCEXTRUDEDAREASOLID" => extrusion(lookup, entity),
        "IFCTRIANGULATEDFACESET" => faces(lookup, entity),
        "IFCMAPPEDITEM" => mapped(lookup, entity, depth),
        "IFCBOOLEANCLIPPINGRESULT" => clipped(lookup, entity, depth),
        "IFCPOLYGONALFACESET" => polygonal(lookup, entity),
        "IFCFACETEDBREP" => brep(lookup, entity),
        "IFCSHELLBASEDSURFACEMODEL" => surface_model(lookup, entity),
        other => Err(format!("{other} is not read yet")),
    }
}

fn extrusion(lookup: &Lookup, entity: &Entity) -> Result<Item, String> {
    let profile = read_profile(lookup, reference(entity, 0)?)?;
    let position = match entity.args.get(1) {
        Some(Value::Ref(axes)) => axis2(lookup, *axes)?,
        _ => Frame::ROOT,
    };
    let Some(Value::Ref(dir)) = entity.args.get(2) else {
        return Err("an extrusion has no direction".to_owned());
    };
    let direction = direction(lookup, *dir)?;
    let depth = entity
        .args
        .get(3)
        .and_then(number)
        .ok_or_else(|| "an extrusion has no depth".to_owned())?;
    Ok(Item::Extrusion {
        position,
        direction,
        depth,
        profile,
    })
}

/// A profile definition, read to its outline (and holes) or its circle.
fn read_profile(lookup: &Lookup, id: u32) -> Result<Profile, String> {
    let entity = lookup.get(id)?;
    let kind = entity.kind.as_str();
    match kind {
        "IFCRECTANGLEPROFILEDEF" => {
            centred(entity)?;
            let (x, y) = (dimension(entity, 3)?, dimension(entity, 4)?);
            Ok(Profile::Polygon {
                outline: rectangle(x / 2.0, y / 2.0),
                holes: Vec::new(),
                simplified: None,
            })
        }
        "IFCRECTANGLEHOLLOWPROFILEDEF" => {
            centred(entity)?;
            let simplified = rounded_note(entity, 6);
            let (x, y) = (dimension(entity, 3)?, dimension(entity, 4)?);
            let t = dimension(entity, 5)?;
            Ok(Profile::Polygon {
                outline: rectangle(x / 2.0, y / 2.0),
                holes: vec![rectangle(x / 2.0 - t, y / 2.0 - t)],
                simplified,
            })
        }
        "IFCISHAPEPROFILEDEF" => {
            centred(entity)?;
            let simplified = rounded_note(entity, 7);
            let width = dimension(entity, 3)?;
            let depth = dimension(entity, 4)?;
            let web = dimension(entity, 5)?;
            let flange = dimension(entity, 6)?;
            Ok(Profile::Polygon {
                outline: i_outline(width / 2.0, depth / 2.0, web / 2.0, flange),
                holes: Vec::new(),
                simplified,
            })
        }
        "IFCCIRCLEPROFILEDEF" => {
            centred(entity)?;
            Ok(Profile::Circle {
                radius: dimension(entity, 3)?,
                inner: None,
            })
        }
        "IFCCIRCLEHOLLOWPROFILEDEF" => {
            centred(entity)?;
            let radius = dimension(entity, 3)?;
            let wall = dimension(entity, 4)?;
            Ok(Profile::Circle {
                radius,
                inner: Some(radius - wall),
            })
        }
        "IFCARBITRARYCLOSEDPROFILEDEF" => Ok(Profile::Polygon {
            outline: polyline(lookup, reference(entity, 2)?)?,
            holes: Vec::new(),
            simplified: None,
        }),
        "IFCARBITRARYPROFILEDEFWITHVOIDS" => {
            let outline = polyline(lookup, reference(entity, 2)?)?;
            let Some(Value::List(inner)) = entity.args.get(3) else {
                return Err("a profile with voids has no list of voids".to_owned());
            };
            let holes = inner
                .iter()
                .map(|v| match v {
                    Value::Ref(hole) => polyline(lookup, *hole),
                    _ => Err("a void is not a reference".to_owned()),
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(Profile::Polygon {
                outline,
                holes,
                simplified: None,
            })
        }
        other => Err(format!("a profile of {other} is not read yet")),
    }
}

/// A profile placed at its origin: the position argument (index 2) must be empty.
fn centred(entity: &Entity) -> Result<(), String> {
    match entity.args.get(2) {
        None | Some(Value::Nil) => Ok(()),
        _ => Err(format!(
            "a {} placed off its origin is not read yet",
            entity.kind
        )),
    }
}

/// The note to keep when a profile's corners are rounded (an argument from `from` on is not zero):
/// the corners are drawn square, and the report says so.
fn rounded_note(entity: &Entity, from: usize) -> Option<String> {
    let rounded = (from..entity.args.len()).any(|at| match entity.args.get(at) {
        Some(Value::Real(r)) => *r != 0.0,
        Some(Value::Int(r)) => *r != 0,
        _ => false,
    });
    rounded.then(|| "rounded corners drawn square".to_owned())
}

fn dimension(entity: &Entity, at: usize) -> Result<f64, String> {
    entity
        .args
        .get(at)
        .and_then(number)
        .ok_or_else(|| format!("{} has no dimension at place {at}", entity.kind))
}

/// A rectangle of half-sizes `hx` and `hy` about the origin, its corners in order.
fn rectangle(hx: f64, hy: f64) -> Vec<[f64; 2]> {
    vec![[-hx, -hy], [hx, -hy], [hx, hy], [-hx, hy]]
}

/// An I-shape of half-width `hw` and half-depth `hd`, its web `hweb` thick each side of the middle and
/// its flanges `flange` thick, its corners in order.
fn i_outline(hw: f64, hd: f64, hweb: f64, flange: f64) -> Vec<[f64; 2]> {
    vec![
        [-hw, -hd],
        [hw, -hd],
        [hw, -hd + flange],
        [hweb, -hd + flange],
        [hweb, hd - flange],
        [hw, hd - flange],
        [hw, hd],
        [-hw, hd],
        [-hw, hd - flange],
        [-hweb, hd - flange],
        [-hweb, -hd + flange],
        [-hw, -hd + flange],
    ]
}

/// A polyline's corners, with a repeated closing corner dropped.
fn polyline(lookup: &Lookup, id: u32) -> Result<Vec<[f64; 2]>, String> {
    let curve = lookup.get(id)?;
    if curve.kind != "IFCPOLYLINE" {
        return Err(format!(
            "a profile with a {} outline is not read yet",
            curve.kind
        ));
    }
    let Some(Value::List(points)) = curve.args.first() else {
        return Err("a polyline has no points".to_owned());
    };
    let mut outline = points
        .iter()
        .map(|p| -> Result<[f64; 2], String> {
            let Value::Ref(id) = p else {
                return Err("a polyline point is not a reference".to_owned());
            };
            let c = point(lookup, *id)?;
            Ok([c[0], c[1]])
        })
        .collect::<Result<Vec<_>, String>>()?;
    if outline.len() > 1 && outline.first() == outline.last() {
        outline.pop();
    }
    Ok(outline)
}

/// A triangulated face set: its points (an `IFCCARTESIANPOINTLIST3D`) and its triangles, whose
/// indices in the file count from 1.
fn faces(lookup: &Lookup, entity: &Entity) -> Result<Item, String> {
    let points = point_list(lookup, reference(entity, 0)?)?;
    let Some(Value::List(rows)) = entity.args.get(3) else {
        return Err("a face set has no triangles".to_owned());
    };
    let triangles = rows
        .iter()
        .map(|row| -> Result<[usize; 3], String> {
            let Value::List(ix) = row else {
                return Err("a triangle is not a list".to_owned());
            };
            let indices: Option<Vec<usize>> = ix
                .iter()
                .map(|i| match i {
                    Value::Int(k) if *k >= 1 => usize::try_from(*k - 1).ok(),
                    _ => None,
                })
                .collect();
            match indices.as_deref() {
                Some([a, b, c]) if *a < points.len() && *b < points.len() && *c < points.len() => {
                    Ok([*a, *b, *c])
                }
                _ => Err("a triangle does not name three points of the set".to_owned()),
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Item::Faces { points, triangles })
}

fn reference(entity: &Entity, at: usize) -> Result<u32, String> {
    match entity.args.get(at) {
        Some(Value::Ref(id)) => Ok(*id),
        _ => Err(format!("{} has no reference at place {at}", entity.kind)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Lookup, survey};
    use crate::read::read;

    /// A wall whose body is a 2000 by 230 rectangle extruded 2700 up, a face set of one triangle, and
    /// a column of a trapezium, which is not read.
    const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCCARTESIANPOINT((0.,0.,0.));\n\
#2=IFCAXIS2PLACEMENT3D(#1,$,$);\n\
#3=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);\n\
#4=IFCDIRECTION((0.,0.,1.));\n\
#5=IFCEXTRUDEDAREASOLID(#3,#2,#4,2700.);\n\
#6=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#5));\n\
#7=IFCPRODUCTDEFINITIONSHAPE($,$,(#6));\n\
#8=IFCLOCALPLACEMENT($,#2);\n\
#9=IFCWALL('g',$,$,$,$,#8,#7,$);\n\
#10=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1.,0.,0.),(0.,1.,0.)));\n\
#11=IFCTRIANGULATEDFACESET(#10,$,.T.,((1,2,3)),$);\n\
#12=IFCSHAPEREPRESENTATION($,'Body','Tessellation',(#11));\n\
#13=IFCPRODUCTDEFINITIONSHAPE($,$,(#12));\n\
#14=IFCSLAB('s',$,$,$,$,#8,#13,$);\n\
#15=IFCTRAPEZIUMPROFILEDEF(.AREA.,$,$,100.,50.,20.,$);\n\
#16=IFCEXTRUDEDAREASOLID(#15,#2,#4,100.);\n\
#17=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#16));\n\
#18=IFCPRODUCTDEFINITIONSHAPE($,$,(#17));\n\
#19=IFCCOLUMN('c',$,$,$,$,#8,#18,$);\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn an_extruded_rectangle_is_read_with_its_depth_and_centred_outline() {
        let file = read(FILE).expect("a file");
        let lookup = Lookup::new(&file);
        let wall = lookup.get(9).expect("a wall");
        let items = items_of(&lookup, wall);
        assert_eq!(items.len(), 1);
        let Ok(Item::Extrusion {
            depth,
            direction,
            profile: Profile::Polygon { outline, holes, .. },
            ..
        }) = &items[0].1
        else {
            panic!("an extrusion: {:?}", items[0]);
        };
        assert_eq!(*depth, 2700.0);
        assert_eq!(*direction, [0.0, 0.0, 1.0]);
        assert_eq!(outline[0], [-1000.0, -115.0]);
        assert_eq!(outline.len(), 4);
        assert!(holes.is_empty());
    }

    #[test]
    fn a_triangulated_face_set_is_read_with_its_indices_from_zero() {
        let file = read(FILE).expect("a file");
        let lookup = Lookup::new(&file);
        let slab = lookup.get(14).expect("a slab");
        let items = items_of(&lookup, slab);
        let Ok(Item::Faces { points, triangles }) = &items[0].1 else {
            panic!("a face set: {:?}", items[0]);
        };
        assert_eq!(points.len(), 3);
        assert_eq!(triangles, &vec![[0, 1, 2]]);
    }

    #[test]
    fn a_profile_not_read_is_counted_with_its_type_name() {
        let file = read(FILE).expect("a file");
        let report = survey(&file);
        assert_eq!(report.items.get("IFCEXTRUDEDAREASOLID"), Some(&1));
        assert_eq!(
            report.items_left_out.get(&(
                "IFCEXTRUDEDAREASOLID".to_owned(),
                "a profile of IFCTRAPEZIUMPROFILEDEF is not read yet".to_owned()
            )),
            Some(&1)
        );
    }

    #[test]
    fn an_i_shape_has_the_outline_of_its_flanges_and_web() {
        // 200 wide, 300 deep, 10 web, 15 flanges: 2 flanges of 200 by 15 and a web of 270 by 10.
        let outline = i_outline(100.0, 150.0, 5.0, 15.0);
        assert_eq!(outline.len(), 12);
        let area = shoelace(&outline);
        assert!((area - 8700.0).abs() < 1e-9, "{area}");
    }

    /// The area of a closed planar outline, by the shoelace formula.
    fn shoelace(points: &[[f64; 2]]) -> f64 {
        let n = points.len();
        let twice: f64 = (0..n)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        twice.abs() / 2.0
    }
}

/// A mapped item: the representation it shares, each item read, placed by the transform of its target.
/// Only a mapping origin at the root is read; any other is named.
fn mapped(lookup: &Lookup, entity: &Entity, depth: u32) -> Result<Item, String> {
    let map = lookup.get(reference(entity, 0)?)?;
    if map.kind != "IFCREPRESENTATIONMAP" {
        return Err(format!("a mapped item of {} is not read yet", map.kind));
    }
    let origin = axis2(lookup, reference(map, 0)?)?;
    if origin != Frame::ROOT {
        return Err("a mapping origin off the root is not read yet".to_owned());
    }
    let shape = lookup.get(reference(map, 1)?)?;
    let transform = operator(lookup, reference(entity, 1)?)?;
    let items = representation_items(lookup, shape, depth)?;
    Ok(Item::Mapped { transform, items })
}

/// The items of a shape representation, each read at `depth`.
fn representation_items(
    lookup: &Lookup,
    shape: &Entity,
    depth: u32,
) -> Result<Vec<(String, Result<Item, String>)>, String> {
    let Some(Value::List(items)) = shape.args.get(3) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in items {
        let Value::Ref(id) = item else { continue };
        let kind = lookup
            .get(*id)
            .map_or_else(|_| "unknown".to_owned(), |e| e.kind.clone());
        out.push((kind, read_at(lookup, *id, depth + 1)));
    }
    Ok(out)
}

/// A Cartesian transformation operator as a frame: its axes and origin. A scale other than one is not
/// read.
fn operator(lookup: &Lookup, id: u32) -> Result<Frame, String> {
    let target = lookup.get(id)?;
    if target.kind != "IFCCARTESIANTRANSFORMATIONOPERATOR3D" {
        return Err(format!(
            "a mapping target of {} is not read yet",
            target.kind
        ));
    }
    if let Some(scale) = target.args.get(3).and_then(number) {
        if (scale - 1.0).abs() > 1e-12 {
            return Err("a mapped item scaled is not read yet".to_owned());
        }
    }
    let x = unit_or(optional_direction(lookup, target, 0)?, [1.0, 0.0, 0.0])?;
    let y_hint = optional_direction(lookup, target, 1)?.unwrap_or([0.0, 1.0, 0.0]);
    let z = match optional_direction(lookup, target, 4)? {
        Some(z) => unit_or(Some(z), [0.0, 0.0, 1.0])?,
        None => unit_or(Some(cross(x, y_hint)), [0.0, 0.0, 1.0])?,
    };
    let y = cross(z, x);
    Ok(Frame {
        origin: point(lookup, reference(target, 2)?)?,
        x,
        y,
        z,
    })
}

/// The direction an optional argument names, if it names one.
fn optional_direction(
    lookup: &Lookup,
    entity: &Entity,
    at: usize,
) -> Result<Option<[f64; 3]>, String> {
    match entity.args.get(at) {
        Some(Value::Ref(id)) => direction(lookup, *id).map(Some),
        _ => Ok(None),
    }
}

/// The unit vector of `v`, or of `fallback` when `v` is absent.
fn unit_or(v: Option<[f64; 3]>, fallback: [f64; 3]) -> Result<[f64; 3], String> {
    let v = v.unwrap_or(fallback);
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length < 1e-12 {
        return Err("a mapping axis has no length".to_owned());
    }
    Ok(v.map(|c| c / length))
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A point list (`IFCCARTESIANPOINTLIST3D`) read to its points, in file order.
fn point_list(lookup: &Lookup, id: u32) -> Result<Vec<[f64; 3]>, String> {
    let list = lookup.get(id)?;
    if list.kind != "IFCCARTESIANPOINTLIST3D" {
        return Err(format!("a point list of {} is not read yet", list.kind));
    }
    let Some(Value::List(rows)) = list.args.first() else {
        return Err("a point list has no points".to_owned());
    };
    rows.iter()
        .map(|row| -> Result<[f64; 3], String> {
            let Value::List(xyz) = row else {
                return Err("a point is not a list".to_owned());
            };
            match xyz
                .iter()
                .map(number)
                .collect::<Option<Vec<f64>>>()
                .as_deref()
            {
                Some([x, y, z]) => Ok([*x, *y, *z]),
                _ => Err("a point does not have three numbers".to_owned()),
            }
        })
        .collect()
}

/// The ids of the entities in the list at argument `at` of `entity`.
fn list_refs(entity: &Entity, at: usize) -> Result<Vec<u32>, String> {
    let Some(Value::List(items)) = entity.args.get(at) else {
        return Err(format!("a {} has no list at argument {at}", entity.kind));
    };
    items
        .iter()
        .map(|v| match v {
            Value::Ref(id) => Ok(*id),
            _ => Err(format!(
                "a {} lists something that is not a reference",
                entity.kind
            )),
        })
        .collect()
}

/// A polygonal face set (`IFCPOLYGONALFACESET`): its points, and faces, each a list of point numbers
/// counted from 1 (`IFCINDEXEDPOLYGONALFACE`).
fn polygonal(lookup: &Lookup, entity: &Entity) -> Result<Item, String> {
    let points = point_list(lookup, reference(entity, 1)?)?;
    let mut loops = Vec::new();
    for face_id in list_refs(entity, 2)? {
        let face = lookup.get(face_id)?;
        if face.kind != "IFCINDEXEDPOLYGONALFACE" {
            return Err(format!("a face of {} is not read yet", face.kind));
        }
        let Some(Value::List(indices)) = face.args.first() else {
            return Err("a face has no point numbers".to_owned());
        };
        let corners = indices
            .iter()
            .map(|v| match v {
                Value::Int(n) => usize::try_from(*n - 1)
                    .ok()
                    .and_then(|i| points.get(i).copied())
                    .ok_or_else(|| "a face names a point that is not in the set".to_owned()),
                _ => Err("a point number is not a whole number".to_owned()),
            })
            .collect::<Result<Vec<_>, String>>()?;
        loops.push(corners);
    }
    faces_from_loops(loops)
}

/// A faceted brep (`IFCFACETEDBREP`): its closed shell, read as triangles.
fn brep(lookup: &Lookup, entity: &Entity) -> Result<Item, String> {
    faces_from_loops(shell_loops(lookup, reference(entity, 0)?)?)
}

/// A shell-based surface model (`IFCSHELLBASEDSURFACEMODEL`): its shells, read as triangles.
fn surface_model(lookup: &Lookup, entity: &Entity) -> Result<Item, String> {
    let mut loops = Vec::new();
    for shell in list_refs(entity, 0)? {
        loops.extend(shell_loops(lookup, shell)?);
    }
    faces_from_loops(loops)
}

/// The corner loops of the faces of a shell, each reversed where its bound says so. A face with holes
/// is not read yet.
fn shell_loops(lookup: &Lookup, id: u32) -> Result<Vec<Vec<[f64; 3]>>, String> {
    let shell = lookup.get(id)?;
    if !matches!(
        shell.kind.as_str(),
        "IFCCLOSEDSHELL" | "IFCOPENSHELL" | "IFCCONNECTEDFACESET"
    ) {
        return Err(format!("a shell of {} is not read yet", shell.kind));
    }
    let mut loops = Vec::new();
    for face_id in list_refs(shell, 0)? {
        let face = lookup.get(face_id)?;
        let bounds = list_refs(face, 0)?;
        if bounds.len() != 1 {
            return Err("a face with holes is not read yet".to_owned());
        }
        let bound = lookup.get(bounds[0])?;
        let mut corners = loop_points(lookup, reference(bound, 0)?)?;
        if matches!(bound.args.get(1), Some(Value::Enum(e)) if e == "F") {
            corners.reverse();
        }
        loops.push(corners);
    }
    Ok(loops)
}

/// The corners of a polyline loop (`IFCPOLYLOOP`).
fn loop_points(lookup: &Lookup, id: u32) -> Result<Vec<[f64; 3]>, String> {
    let poly = lookup.get(id)?;
    if poly.kind != "IFCPOLYLOOP" {
        return Err(format!("a loop of {} is not read yet", poly.kind));
    }
    list_refs(poly, 0)?
        .into_iter()
        .map(|p| point(lookup, p))
        .collect()
}

/// Triangles for face loops, each fanned from its first corner. A loop that is not convex is not read
/// yet, since a fan would cut it wrongly.
fn faces_from_loops(loops: Vec<Vec<[f64; 3]>>) -> Result<Item, String> {
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    for corners in loops {
        if corners.len() < 3 {
            return Err("a face with fewer than three corners".to_owned());
        }
        if !convex(&corners) {
            return Err("a face that is not convex is not read yet".to_owned());
        }
        let base = points.len();
        triangles.extend((1..corners.len() - 1).map(|k| [base, base + k, base + k + 1]));
        points.extend(corners);
    }
    if triangles.is_empty() {
        return Err("a face set with no faces".to_owned());
    }
    Ok(Item::Faces { points, triangles })
}

/// Whether a planar loop turns the same way at every corner, by the Newell normal.
fn convex(corners: &[[f64; 3]]) -> bool {
    let n = corners.len();
    let mut normal = [0.0; 3];
    for i in 0..n {
        let c = cross(corners[i], corners[(i + 1) % n]);
        normal = [normal[0] + c[0], normal[1] + c[1], normal[2] + c[2]];
    }
    let size = dot(normal, normal);
    (0..n).all(|i| {
        let prev = corners[(i + n - 1) % n];
        let (cur, next) = (corners[i], corners[(i + 1) % n]);
        let turn = cross(minus(cur, prev), minus(next, cur));
        dot(turn, normal) >= -1e-9 * size
    })
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// A boolean clipping result (`IFCBOOLEANCLIPPINGRESULT`) of a solid and a half-space
/// (`IFCHALFSPACESOLID` on an `IFCPLANE`). Only a difference or an intersection is read; the clipped
/// solid is read at `depth` like any other item.
fn clipped(lookup: &Lookup, entity: &Entity, depth: u32) -> Result<Item, String> {
    let remove = match entity.args.first() {
        Some(Value::Enum(e)) if e == "DIFFERENCE" => true,
        Some(Value::Enum(e)) if e == "INTERSECTION" => false,
        _ => return Err("a clipping of this operator is not read yet".to_owned()),
    };
    let operand = read_at(lookup, reference(entity, 1)?, depth + 1)?;
    let space = lookup.get(reference(entity, 2)?)?;
    if space.kind != "IFCHALFSPACESOLID" {
        return Err(format!("a clipping by {} is not read yet", space.kind));
    }
    let surface = lookup.get(reference(space, 0)?)?;
    if surface.kind != "IFCPLANE" {
        return Err(format!("a half-space on {} is not read yet", surface.kind));
    }
    let mut half = axis2(lookup, reference(surface, 0)?)?;
    // The agreement flag says whether the half-space lies on the side the plane's normal points to.
    if matches!(space.args.get(1), Some(Value::Enum(e)) if e == "F") {
        half.z = half.z.map(|c| -c);
    }
    Ok(Item::Clipped {
        operand: Box::new(operand),
        half,
        remove,
    })
}
