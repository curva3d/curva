//! The bodies of products: the representation items of a product, read into the shapes the file draws
//! them with. Read so far: extruded area solids with a rectangle or a closed polyline profile (no
//! holes yet), and triangulated face sets. Every other item is counted by its type name with the reason
//! it was not read. Positions are in the frame of the product's placement, not yet moved to the root.

use crate::model::{Lookup, axis2, direction, number, point};
use crate::read::{Entity, Value};

/// One representation item, read as far as this reader goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// An extruded area solid: the profile (in the plane of `position`, model units) swept along
    /// `direction` by `depth`.
    Extrusion {
        /// Where the profile lies: its origin and axes.
        position: crate::model::Frame,
        /// The direction the profile is swept along.
        direction: [f64; 3],
        /// How far it is swept, in model units.
        depth: f64,
        /// The profile, in the plane of `position`.
        outline: Vec<[f64; 2]>,
    },
    /// A triangulated face set: points, and triangles of indices into them (counted from 0).
    Faces {
        /// The points, in model units.
        points: Vec<[f64; 3]>,
        /// Triangles, as indices into `points`.
        triangles: Vec<[usize; 3]>,
    },
}

/// A representation item's type name, with the item read or the reason it was not.
pub type ItemOutcome = (String, Result<Item, String>);

/// The representation items of a product, each with its type name, read or not.
#[must_use]
pub fn items_of(lookup: &Lookup, product: &Entity) -> Vec<(String, Result<Item, String>)> {
    match representations(lookup, product) {
        Ok(items) => items,
        Err(reason) => vec![("representation".to_owned(), Err(reason))],
    }
}

fn representations(lookup: &Lookup, product: &Entity) -> Result<Vec<ItemOutcome>, String> {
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
        // Only the body is the product's solid: an axis, box or footprint is not read here.
        if matches!(rep.args.get(1), Some(Value::Text(identifier)) if identifier != "Body") {
            continue;
        }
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
    let entity = lookup.get(id)?;
    match entity.kind.as_str() {
        "IFCEXTRUDEDAREASOLID" => extrusion(lookup, entity),
        "IFCTRIANGULATEDFACESET" => faces(lookup, entity),
        other => Err(format!("{other} is not read yet")),
    }
}

fn extrusion(lookup: &Lookup, entity: &Entity) -> Result<Item, String> {
    let outline = profile(lookup, reference(entity, 0)?)?;
    let position = match entity.args.get(1) {
        Some(Value::Ref(axes)) => axis2(lookup, *axes)?,
        _ => crate::model::Frame::ROOT,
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
        outline,
    })
}

/// The outline of a profile, in its own plane: a rectangle centred on its origin, or a closed
/// polyline. Anything else is named in the reason.
fn profile(lookup: &Lookup, id: u32) -> Result<Vec<[f64; 2]>, String> {
    let entity = lookup.get(id)?;
    match entity.kind.as_str() {
        "IFCRECTANGLEPROFILEDEF" => {
            let [cx, cy] = match entity.args.get(2) {
                Some(Value::Nil) | None => [0.0, 0.0],
                Some(Value::Ref(placement)) => placement_2d(lookup, *placement)?,
                Some(_) => return Err("a rectangle profile has an odd placement".to_owned()),
            };
            let x = entity
                .args
                .get(3)
                .and_then(number)
                .ok_or("a rectangle has no width")?
                / 2.0;
            let y = entity
                .args
                .get(4)
                .and_then(number)
                .ok_or("a rectangle has no depth")?
                / 2.0;
            Ok(vec![
                [cx - x, cy - y],
                [cx + x, cy - y],
                [cx + x, cy + y],
                [cx - x, cy + y],
            ])
        }
        "IFCARBITRARYCLOSEDPROFILEDEF" => {
            let curve = lookup.get(reference(entity, 2)?)?;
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
            // A closed polyline often repeats its first corner at the end.
            if outline.len() > 1 && outline.first() == outline.last() {
                outline.pop();
            }
            Ok(outline)
        }
        other => Err(format!("a profile of {other} is not read yet")),
    }
}

/// Where a 2D placement puts a profile's centre. Only placements whose x axis is the world's
/// x axis are read: that is what Curva writes, and any other axis is named in the reason.
fn placement_2d(lookup: &Lookup, id: u32) -> Result<[f64; 2], String> {
    let placement = lookup.get(id)?;
    if placement.kind != "IFCAXIS2PLACEMENT2D" {
        return Err(format!(
            "a rectangle placed by {} is not read yet",
            placement.kind
        ));
    }
    if let Some(Value::Ref(axis)) = placement.args.get(1) {
        let axis = lookup.get(*axis)?;
        let turned = match axis.args.first() {
            Some(Value::List(xy)) => xy.iter().filter_map(number).collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        if turned.len() != 2 || turned[0] != 1.0 || turned[1] != 0.0 {
            return Err("a rectangle profile turned in its plane is not read yet".to_owned());
        }
    }
    let at = point(lookup, reference(placement, 0)?)?;
    Ok([at[0], at[1]])
}

/// A triangulated face set: its points (an `IFCCARTESIANPOINTLIST3D`) and its triangles, whose
/// indices in the file count from 1.
fn faces(lookup: &Lookup, entity: &Entity) -> Result<Item, String> {
    let list = lookup.get(reference(entity, 0)?)?;
    if list.kind != "IFCCARTESIANPOINTLIST3D" {
        return Err(format!(
            "a face set with {} points is not read yet",
            list.kind
        ));
    }
    let Some(Value::List(rows)) = list.args.first() else {
        return Err("a point list has no points".to_owned());
    };
    let points = rows
        .iter()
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
        .collect::<Result<Vec<_>, String>>()?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Lookup, survey};
    use crate::read::read;

    /// A wall whose body is a 2000 by 230 rectangle extruded 2700 up, and a face set of one triangle.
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
#15=IFCCIRCLEPROFILEDEF(.AREA.,$,$,50.);\n\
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
            outline,
            ..
        }) = &items[0].1
        else {
            panic!("an extrusion: {:?}", items[0]);
        };
        assert_eq!(*depth, 2700.0);
        assert_eq!(*direction, [0.0, 0.0, 1.0]);
        assert_eq!(outline[0], [-1000.0, -115.0]);
        assert_eq!(outline.len(), 4);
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
    fn a_circle_profile_is_counted_with_its_type_name_not_read_silently() {
        let file = read(FILE).expect("a file");
        let report = survey(&file);
        assert_eq!(report.items.get("IFCEXTRUDEDAREASOLID"), Some(&1));
        assert_eq!(
            report.items_left_out.get(&(
                "IFCEXTRUDEDAREASOLID".to_owned(),
                "a profile of IFCCIRCLEPROFILEDEF is not read yet".to_owned()
            )),
            Some(&1)
        );
    }
}
