//! Importing a file's products: each product as one mesh in millimetres, with its class, name, GlobalId,
//! storey, colour and property sets, and a count of what came in and what did not. Extrusions with a
//! rectangle or a convex polyline outline, and triangulated face sets, are read; anything else is
//! counted by its type name with the reason it was not read.

use crate::attributes::{colours_of, properties_of};
use crate::body::{self, Item, item_ids_of};
use crate::levels::{storey_of_products, storeys};
use crate::model::{Frame, Lookup, PRODUCTS, length_unit_metres, placement, product_frame};
use crate::openings::{self, Block};
use crate::place;
use crate::read::{Entity, File, Value};
use std::collections::BTreeMap;

/// A point in millimetres.
pub type Point = [f64; 3];

/// One product as imported: what it is, what it is given, and its mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Imported {
    /// The entity number in the file.
    pub id: u32,
    /// The product class, such as `IFCWALL`.
    pub class: String,
    /// The product name, empty when it has none.
    pub name: String,
    /// The GlobalId, as the file gives it.
    pub global_id: String,
    /// Its building storey, when it lies in one.
    pub storey: Option<String>,
    /// Its colour from its surface style, when it has one.
    pub colour: Option<[f32; 3]>,
    /// The property sets, as `(set.property, value)` text.
    pub properties: Vec<(String, String)>,
    /// The points of the body, in millimetres.
    pub points: Vec<Point>,
    /// Triangles of indices into `points`.
    pub triangles: Vec<[u32; 3]>,
}

/// What the import read, and what it did not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Products {
    /// The products read, in file order.
    pub imported: Vec<Imported>,
    /// What was left out, by class (or item type) and the reason.
    pub left_out: BTreeMap<(String, String), u32>,
    /// Imported products that lie in no storey.
    pub without_storey: u32,
    /// The move applied to bring a far-off model near the origin, in millimetres.
    pub shift_mm: Option<Point>,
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
        let openings = voids.get(&entity.id).cloned().unwrap_or_default();
        let (points, triangles, unread) = bodies(&lookup, entity, &frame, &openings);
        // A product with any part unread is left out whole: a wall drawn with a third of its body
        // would come in the wrong size without a word about it.
        if let Some(reason) = unread.first() {
            count(
                &mut out,
                class,
                format!("part of its body is not read yet: {reason}"),
            );
            continue;
        }
        if triangles.is_empty() {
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
            points,
            triangles,
        };
        found.push((item, frame.origin));
    }
    settle(found, &mut out, metres);
    Ok(out)
}

/// Moves the products near the origin if the file is far off, and turns them into millimetres.
fn settle(found: Vec<(Imported, Point)>, out: &mut Products, metres: f64) {
    let to_mm = metres * 1000.0;
    let origins: Vec<Point> = found.iter().map(|(_, origin)| *origin).collect();
    let shift = place::shift_for(&origins, place::FAR_METRES / metres);
    for (mut item, _) in found {
        if item.storey.is_none() {
            out.without_storey += 1;
        }
        if let Some(s) = shift {
            for p in &mut item.points {
                *p = [p[0] + s[0], p[1] + s[1], p[2] + s[2]];
            }
        }
        for p in &mut item.points {
            *p = p.map(|c| c * to_mm);
        }
        out.imported.push(item);
    }
    out.shift_mm = shift.map(|s| s.map(|c| c * to_mm));
}

/// Every representation item of a product, as one mesh in model units in the root frame, and the
/// reason each item that is not read gives (none when the whole body is read).
fn bodies(
    lookup: &Lookup,
    entity: &Entity,
    frame: &Frame,
    openings: &[u32],
) -> (Vec<[f64; 3]>, Vec<[u32; 3]>, Vec<String>) {
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    let mut unread = Vec::new();
    for (kind, read) in body::items_of(lookup, entity) {
        match read.and_then(|item| mesh_of_cut(lookup, &item, frame, openings)) {
            Ok((p, t)) => {
                let base = u32::try_from(points.len()).unwrap_or(u32::MAX);
                points.extend(p);
                triangles.extend(
                    t.into_iter()
                        .map(|[a, b, c]| [a + base, b + base, c + base]),
                );
            }
            Err(reason) => unread.push(format!("{kind}: {reason}")),
        }
    }
    (points, triangles, unread)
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

/// One item as a mesh in the root frame, with the openings of its product taken out of it. Only a
/// rectangular extrusion swept along its own z can have openings cut; anything else is refused.
fn mesh_of_cut(
    lookup: &Lookup,
    item: &Item,
    product: &Frame,
    openings: &[u32],
) -> Result<Mesh, String> {
    if openings.is_empty() {
        return mesh_of(item, product);
    }
    let Item::Extrusion {
        position,
        direction,
        depth,
        outline,
    } = item
    else {
        return Err(
            "an opening in a body that is not a rectangle extrusion is not cut yet".to_owned(),
        );
    };
    if *direction != [0.0, 0.0, 1.0] {
        return Err(
            "an opening in an extrusion not swept along its own z is not cut yet".to_owned(),
        );
    }
    let local = position.within(product);
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in outline {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    if outline.len() != 4
        || outline
            .iter()
            .any(|p| (0..2).any(|i| p[i] != lo[i] && p[i] != hi[i]))
    {
        return Err("an opening in a profile that is not a rectangle is not cut yet".to_owned());
    }
    let whole = Block {
        lo: [lo[0], lo[1], 0.0],
        hi: [hi[0], hi[1], *depth],
    };
    let holes = openings
        .iter()
        .map(|opening| opening_box(lookup, *opening, &local))
        .collect::<Result<Vec<Block>, String>>()?;
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    for piece in openings::subtract(whole, &holes) {
        let (p, t) = openings::block_mesh(&local, piece);
        let base = u32::try_from(points.len()).unwrap_or(u32::MAX);
        points.extend(p);
        triangles.extend(
            t.into_iter()
                .map(|[a, b, c]| [a + base, b + base, c + base]),
        );
    }
    Ok((points, triangles))
}

/// The box an opening takes out of a wall, in the wall's frame.
fn opening_box(lookup: &Lookup, opening: u32, wall: &Frame) -> Result<Block, String> {
    let entity = lookup.get(opening)?;
    // Not product_frame: that leaves openings out, and this reads one.
    let frame = match entity.args.get(5) {
        Some(Value::Ref(p)) => placement(lookup, *p, 0)?,
        _ => return Err("an opening has no placement".to_owned()),
    };
    let mut points = Vec::new();
    for (_, read) in body::items_of(lookup, entity) {
        let (p, _) = read.and_then(|item| mesh_of(&item, &frame))?;
        points.extend(p);
    }
    openings::box_in(wall, &points)
}

/// Points and triangles of indices into them.
type Mesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// One representation item as a mesh in the root frame, with its triangles counted from 0.
fn mesh_of(item: &Item, product: &Frame) -> Result<Mesh, String> {
    match item {
        Item::Faces { points, triangles } => {
            let world = points.iter().map(|p| product.apply(*p)).collect();
            let mut tris = Vec::with_capacity(triangles.len());
            for t in triangles {
                tris.push([index(t[0])?, index(t[1])?, index(t[2])?]);
            }
            Ok((world, tris))
        }
        Item::Extrusion {
            position,
            direction,
            depth,
            outline,
        } => prism(&position.within(product), *direction, *depth, outline),
    }
}

/// An extruded outline as a closed mesh: the outline at the bottom and at the top, with side quads
/// and fan caps. Only a convex outline is read; the caps of any other would be wrong.
fn prism(
    local: &Frame,
    direction: [f64; 3],
    depth: f64,
    outline: &[[f64; 2]],
) -> Result<Mesh, String> {
    if !is_convex(outline) {
        return Err("a non-convex profile is not read yet".to_owned());
    }
    let length =
        (direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2])
            .sqrt();
    if length < 1e-12 {
        return Err("an extrusion has a zero direction".to_owned());
    }
    let d = direction.map(|c| c / length * depth);
    let n = outline.len();
    let mut points: Vec<[f64; 3]> = outline
        .iter()
        .map(|p| local.apply([p[0], p[1], 0.0]))
        .collect();
    points.extend(
        outline
            .iter()
            .map(|p| local.apply([p[0] + d[0], p[1] + d[1], d[2]])),
    );
    let mut tris: Vec<[u32; 3]> = Vec::with_capacity(4 * n);
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (index(i)?, index(j)?);
        let (ta, tb) = (index(n + i)?, index(n + j)?);
        tris.push([a, b, tb]);
        tris.push([a, tb, ta]);
    }
    // Each cap runs against the side edge it meets, so the mesh is closed and one way round.
    for i in 1..n - 1 {
        tris.push([index(0)?, index(i + 1)?, index(i)?]);
        tris.push([index(n)?, index(n + i)?, index(n + i + 1)?]);
    }
    if openings::signed_volume(&points, &tris) < 0.0 {
        for t in &mut tris {
            t.swap(1, 2);
        }
    }
    Ok((points, tris))
}

/// Whether a closed outline turns one way at every corner.
fn is_convex(outline: &[[f64; 2]]) -> bool {
    let n = outline.len();
    if n < 3 {
        return false;
    }
    let mut sign = 0.0_f64;
    for i in 0..n {
        let a = outline[i];
        let b = outline[(i + 1) % n];
        let c = outline[(i + 2) % n];
        let turn = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if turn.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = turn.signum();
        } else if turn.signum() != sign {
            return false;
        }
    }
    sign != 0.0
}

fn index(i: usize) -> Result<u32, String> {
    u32::try_from(i).map_err(|_| "a body has too many points".to_owned())
}

fn count(out: &mut Products, kind: String, reason: String) {
    *out.left_out.entry((kind, reason)).or_insert(0) += 1;
}

fn text_arg(entity: &Entity, at: usize) -> String {
    match entity.args.get(at) {
        Some(Value::Text(s)) => s.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::read;

    /// A 2000 by 230 wall of height 2700 in millimetres, placed at the origin of a storey named
    /// `Level 1`, with a colour and a property set.
    const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n\
#2=IFCCARTESIANPOINT((0.,0.,0.));\n\
#3=IFCAXIS2PLACEMENT3D(#2,$,$);\n\
#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);\n\
#5=IFCDIRECTION((0.,0.,1.));\n\
#6=IFCEXTRUDEDAREASOLID(#4,#3,#5,2700.);\n\
#7=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#6));\n\
#8=IFCPRODUCTDEFINITIONSHAPE($,$,(#7));\n\
#9=IFCLOCALPLACEMENT($,#3);\n\
#10=IFCWALL('2wall',$,'Wall A',$,$,#9,#8,$);\n\
#11=IFCBUILDINGSTOREY('s',$,'Level 1',$,$,$,$,$,.ELEMENT.,0.);\n\
#12=IFCRELCONTAINEDINSPATIALSTRUCTURE('r',$,$,$,#11,(#10));\n\
#13=IFCCOLOURRGB($,1.,0.,0.);\n\
#14=IFCSURFACESTYLERENDERING(#13,$,$,$,$,$,$,$,.FLAT.);\n\
#15=IFCSURFACESTYLE('st',.BOTH.,(#14));\n\
#16=IFCPRESENTATIONSTYLEASSIGNMENT((#15));\n\
#17=IFCSTYLEDITEM(#6,(#16),$);\n\
#18=IFCPROPERTYSINGLEVALUE('FireRating',$,IFCLABEL('60'),$);\n\
#19=IFCPROPERTYSET('g',$,'Pset_WallCommon',$,(#18));\n\
#20=IFCRELDEFINESBYPROPERTIES('p',$,$,$,(#10),#19);\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn a_wall_comes_in_as_a_mesh_in_millimetres_with_its_storey_colour_and_properties() {
        let file = read(FILE).expect("a file");
        let found = products(&file).expect("products");
        assert_eq!(found.imported.len(), 1);
        let wall = &found.imported[0];
        assert_eq!(wall.class, "IFCWALL");
        assert_eq!(wall.name, "Wall A");
        assert_eq!(wall.global_id, "2wall");
        assert_eq!(wall.storey.as_deref(), Some("Level 1"));
        assert_eq!(wall.colour, Some([1.0, 0.0, 0.0]));
        assert_eq!(
            wall.properties,
            vec![("Pset_WallCommon.FireRating".to_owned(), "60".to_owned())]
        );
        assert_eq!(wall.points.len(), 8);
        assert_eq!(wall.triangles.len(), 12);
        assert!(wall.points.contains(&[1000.0, 115.0, 2700.0]));
        assert!(wall.points.contains(&[-1000.0, -115.0, 0.0]));
        assert_eq!(found.without_storey, 0);
    }

    #[test]
    fn a_wall_read_from_a_file_encloses_its_full_volume_with_faces_out() {
        let file = read(FILE).expect("a file");
        let found = products(&file).expect("products");
        let wall = &found.imported[0];
        // 2000 long, 230 thick, 2700 high, in millimetres.
        let volume = openings::signed_volume(&wall.points, &wall.triangles);
        assert!((volume - 2000.0 * 230.0 * 2700.0).abs() < 1.0, "{volume}");
    }

    #[test]
    fn a_file_without_a_length_unit_is_refused() {
        let text = FILE.replace("#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);", "");
        let file = read(&text).expect("a file");
        assert!(products(&file).is_err());
    }

    #[test]
    fn a_concave_outline_is_counted_as_not_read() {
        let outline = [[0.0, 0.0], [2.0, 0.0], [1.0, 0.5], [2.0, 2.0], [0.0, 2.0]];
        assert!(!is_convex(&outline));
    }
}
