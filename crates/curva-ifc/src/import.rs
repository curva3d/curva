//! Importing a file's products, in millimetres: each product's exact extrusions (profile with holes,
//! swept along a direction, as a solid to build) and its triangulated face sets (as meshes), with its
//! class, name, GlobalId, storey, colour and property sets, and a count of what came in and what did
//! not. Anything else is counted by its type name with the reason it was not read.

use crate::attributes::{colours_of, properties_of};
use crate::body::{self, Item, Profile, item_ids_of};
use crate::levels::{storey_of_products, storeys};
use crate::model::{Frame, Lookup, PRODUCTS, length_unit_metres, product_frame};
use crate::place;
use crate::read::{Entity, File, Value};
use std::collections::BTreeMap;
use std::f64::consts::PI;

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

/// A face with its loops placed in the root frame.
fn place_face(face: &Face, frame: &Frame) -> Face {
    Face {
        outer: face.outer.iter().map(|p| frame.apply(*p)).collect(),
        holes: face
            .holes
            .iter()
            .map(|h| h.iter().map(|p| frame.apply(*p)).collect())
            .collect(),
    }
}

/// An extrusion in the root frame: its profile as outlines, and its direction as a unit vector in the
/// root frame. `local` is the position of the profile in the root frame.
fn prism_of(
    local: &Frame,
    direction: [f64; 3],
    depth: f64,
    profile: &Profile,
) -> Result<Prism, String> {
    let length = dot(direction, direction).sqrt();
    if length < 1e-12 {
        return Err("an extrusion has a zero direction".to_owned());
    }
    let unit = direction.map(|c| c / length);
    let world = sub(local.apply(unit), local.apply([0.0; 3]));
    let simplified = match profile {
        Profile::Polygon { simplified, .. } => simplified.clone(),
        Profile::Circle { .. } => None,
    };
    let (outer, holes) = match profile {
        Profile::Polygon { outline, holes, .. } => (
            Outline::Polygon(
                outline
                    .iter()
                    .map(|p| local.apply([p[0], p[1], 0.0]))
                    .collect(),
            ),
            holes
                .iter()
                .map(|h| {
                    Outline::Polygon(h.iter().map(|p| local.apply([p[0], p[1], 0.0])).collect())
                })
                .collect(),
        ),
        Profile::Circle { radius, inner } => {
            let centre = local.apply([0.0; 3]);
            let round = |r: f64| Outline::Circle {
                centre,
                radius: r,
                x: local.x,
                y: local.y,
            };
            (round(*radius), inner.iter().map(|r| round(*r)).collect())
        }
    };
    Ok(Prism {
        outer,
        holes,
        direction: world,
        depth,
        simplified,
        clips: Vec::new(),
    })
}

/// A point moved by `shift` (model units, if any) and scaled to millimetres.
fn place_point(p: Point, shift: Option<Point>, to_mm: f64) -> Point {
    let s = shift.unwrap_or([0.0; 3]);
    [
        (p[0] + s[0]) * to_mm,
        (p[1] + s[1]) * to_mm,
        (p[2] + s[2]) * to_mm,
    ]
}

/// Moves and scales a prism to millimetres. The direction is a unit vector and is not scaled.
fn move_prism(prism: &mut Prism, shift: Option<Point>, to_mm: f64) {
    move_outline(&mut prism.outer, shift, to_mm);
    for hole in &mut prism.holes {
        move_outline(hole, shift, to_mm);
    }
    prism.depth *= to_mm;
    for clip in &mut prism.clips {
        clip.origin = place_point(clip.origin, shift, to_mm);
        for p in clip.boundary.iter_mut().flatten() {
            *p = place_point(*p, shift, to_mm);
        }
    }
}

/// Moves and scales a face's loops to millimetres.
fn move_face(face: &mut Face, shift: Option<Point>, to_mm: f64) {
    for p in face.outer.iter_mut().chain(face.holes.iter_mut().flatten()) {
        *p = place_point(*p, shift, to_mm);
    }
}

fn move_outline(outline: &mut Outline, shift: Option<Point>, to_mm: f64) {
    match outline {
        Outline::Polygon(points) => {
            for p in points {
                *p = place_point(*p, shift, to_mm);
            }
        }
        Outline::Circle { centre, radius, .. } => {
            *centre = place_point(*centre, shift, to_mm);
            *radius *= to_mm;
        }
    }
}

/// The area of an outline in square millimetres.
fn outline_area(outline: &Outline) -> f64 {
    match outline {
        Outline::Circle { radius, .. } => PI * radius * radius,
        Outline::Polygon(points) => polygon_area(points),
    }
}

/// The area of a planar polygon: half the length of the sum of its corners' cross products.
fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    let mut sum = [0.0_f64; 3];
    for i in 0..n {
        let c = cross(points[i], points[(i + 1) % n]);
        sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
    }
    dot(sum, sum).sqrt() / 2.0
}

fn index(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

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
mod tests {
    use super::*;
    use crate::read::read;

    /// A 2000 by 230 wall of height 2700 in millimetres at the origin of a storey named `Level 1`, with a
    /// colour and a property set. Its body is the exact extrusion of the rectangle.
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
    fn a_wall_comes_in_as_an_exact_solid_with_its_storey_colour_and_properties() {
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
        assert_eq!(wall.prisms.len(), 1);
        assert!(wall.faces.is_empty());
        assert_eq!(found.without_storey, 0);
    }

    #[test]
    fn a_rectangle_extrusion_has_the_volume_of_its_box_in_cubic_millimetres() {
        let file = read(FILE).expect("a file");
        let found = products(&file).expect("products");
        let volume = found.imported[0].prisms[0].volume();
        assert!((volume - 2000.0 * 230.0 * 2700.0).abs() < 1e-3, "{volume}");
    }

    #[test]
    fn a_hollow_rectangle_leaves_its_hole_out_of_the_volume() {
        // Outer 2000 by 230, a wall of 30 all round: the hole is 1940 by 170.
        let text = FILE.replace(
            "#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);",
            "#4=IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,$,2000.,230.,30.,$,$,$);",
        );
        let file = read(&text).expect("a file");
        let found = products(&file).expect("products");
        let prism = &found.imported[0].prisms[0];
        assert_eq!(prism.holes.len(), 1);
        let expected = (2000.0 * 230.0 - 1940.0 * 170.0) * 2700.0;
        assert!(
            (prism.volume() - expected).abs() < 1e-3,
            "{}",
            prism.volume()
        );
    }

    #[test]
    fn a_beam_with_rounded_corners_is_drawn_square_and_the_report_counts_it() {
        let text = FILE.replace(
            "#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);",
            "#4=IFCISHAPEPROFILEDEF(.AREA.,$,$,200.,300.,10.,15.,12.);",
        );
        let file = read(&text).expect("a file");
        let found = products(&file).expect("products");
        let prism = &found.imported[0].prisms[0];
        assert_eq!(
            prism.simplified.as_deref(),
            Some("rounded corners drawn square")
        );
        assert!(
            (prism.volume() - 8700.0 * 2700.0).abs() < 1e-3,
            "{}",
            prism.volume()
        );
        assert_eq!(
            found.simplified.get(&(
                "IFCWALL".to_owned(),
                "rounded corners drawn square".to_owned()
            )),
            Some(&1)
        );
    }

    #[test]
    fn a_mapped_item_is_placed_by_its_target_transform() {
        // A column whose body is the wall's rectangle, shared through a map and moved 5000 along x.
        let text = FILE.replace(
            "ENDSEC;\nEND-ISO-10303-21;\n",
            "#21=IFCCARTESIANPOINT((0.,0.,0.));\n\
#22=IFCAXIS2PLACEMENT3D(#21,$,$);\n\
#23=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#6));\n\
#24=IFCREPRESENTATIONMAP(#22,#23);\n\
#25=IFCCARTESIANPOINT((5000.,0.,0.));\n\
#26=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#25,$,$);\n\
#27=IFCMAPPEDITEM(#24,#26);\n\
#28=IFCSHAPEREPRESENTATION($,'Body','Body',(#27));\n\
#29=IFCPRODUCTDEFINITIONSHAPE($,$,(#28));\n\
#30=IFCCOLUMN('mc',$,$,$,$,#9,#29,$);\n\
ENDSEC;\nEND-ISO-10303-21;\n",
        );
        let file = read(&text).expect("a file");
        let found = products(&file).expect("products");
        let column = found
            .imported
            .iter()
            .find(|i| i.class == "IFCCOLUMN")
            .expect("a column");
        assert_eq!(column.prisms.len(), 1);
        let Outline::Polygon(outline) = &column.prisms[0].outer else {
            panic!("a polygon outline");
        };
        assert_eq!(outline[0], [4000.0, -115.0, 0.0]);
    }

    /// The file with `extra` entities added, read and imported.
    fn read_with(extra: &str) -> Products {
        let text = FILE.replace(
            "ENDSEC;\nEND-ISO-10303-21;\n",
            &format!("{extra}ENDSEC;\nEND-ISO-10303-21;\n"),
        );
        products(&read(&text).expect("a file")).expect("products")
    }

    /// The area of a planar loop, by its Newell normal.
    fn loop_area(points: &[Point]) -> f64 {
        let n = points.len();
        let mut s = [0.0; 3];
        for i in 0..n {
            let c = cross(points[i], points[(i + 1) % n]);
            s = [s[0] + c[0], s[1] + c[1], s[2] + c[2]];
        }
        0.5 * (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt()
    }

    /// The total area of an imported product's faces, holes taken out, in square millimetres.
    fn faces_area(found: &Imported) -> f64 {
        found
            .faces
            .iter()
            .map(|f| loop_area(&f.outer) - f.holes.iter().map(|h| loop_area(h)).sum::<f64>())
            .sum()
    }

    /// A 1000 mm cube's six faces as entities, with its closed shell at #90.
    fn cube_entities() -> String {
        let corners = [
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [0.0, 1000.0, 0.0],
            [0.0, 0.0, 1000.0],
            [1000.0, 0.0, 1000.0],
            [1000.0, 1000.0, 1000.0],
            [0.0, 1000.0, 1000.0],
        ];
        let faces = [
            [0, 3, 2, 1],
            [4, 5, 6, 7],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [3, 0, 4, 7],
            [1, 2, 6, 5],
        ];
        let mut extra = String::new();
        for (i, c) in corners.iter().enumerate() {
            extra += &format!(
                "#{}=IFCCARTESIANPOINT(({:.1},{:.1},{:.1}));\n",
                50 + i,
                c[0],
                c[1],
                c[2]
            );
        }
        for (f, face) in faces.iter().enumerate() {
            let refs: Vec<String> = face.iter().map(|k| format!("#{}", 50 + k)).collect();
            extra += &format!("#{}=IFCPOLYLOOP(({}));\n", 60 + f, refs.join(","));
            extra += &format!("#{}=IFCFACEBOUND(#{},.T.);\n", 70 + f, 60 + f);
            extra += &format!("#{}=IFCFACE((#{}));\n", 80 + f, 70 + f);
        }
        let shells: Vec<String> = (0..6).map(|f| format!("#{}", 80 + f)).collect();
        extra += &format!("#90=IFCCLOSEDSHELL(({}));\n", shells.join(","));
        extra
    }

    #[test]
    fn a_polygonal_face_set_is_read_as_its_faces() {
        let extra = "#50=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1000.,0.,0.),(1000.,1000.,0.),(0.,1000.,0.)));\n\
#51=IFCINDEXEDPOLYGONALFACE((1,2,3,4));\n\
#52=IFCPOLYGONALFACESET(.F.,#50,(#51),$);\n\
#53=IFCSHAPEREPRESENTATION($,'Body','Body',(#52));\n\
#54=IFCPRODUCTDEFINITIONSHAPE($,$,(#53));\n\
#55=IFCCOLUMN('pf',$,$,$,$,#9,#54,$);\n";
        let found = read_with(extra);
        let column = found
            .imported
            .iter()
            .find(|i| i.global_id == "pf")
            .expect("a column");
        assert_eq!(column.faces.len(), 1);
        assert!(
            (faces_area(column) - 1.0e6).abs() < 1.0,
            "{}",
            faces_area(column)
        );
    }

    #[test]
    fn a_faceted_brep_is_read_as_its_six_faces() {
        let extra = format!(
            "{}#91=IFCFACETEDBREP(#90);\n#92=IFCSHAPEREPRESENTATION($,'Body','Body',(#91));\n\
#93=IFCPRODUCTDEFINITIONSHAPE($,$,(#92));\n#94=IFCCOLUMN('bx',$,$,$,$,#9,#93,$);\n",
            cube_entities()
        );
        let found = read_with(&extra);
        let column = found
            .imported
            .iter()
            .find(|i| i.global_id == "bx")
            .expect("a column");
        assert_eq!(column.faces.len(), 6);
        assert!(
            (faces_area(column) - 6.0e6).abs() < 1.0,
            "{}",
            faces_area(column)
        );
    }

    #[test]
    fn a_surface_model_is_read_from_its_shell() {
        let extra = format!(
            "{}#91=IFCSHELLBASEDSURFACEMODEL((#90));\n#92=IFCSHAPEREPRESENTATION($,'Body','Body',(#91));\n\
#93=IFCPRODUCTDEFINITIONSHAPE($,$,(#92));\n#94=IFCCOLUMN('sm',$,$,$,$,#9,#93,$);\n",
            cube_entities()
        );
        let found = read_with(&extra);
        let column = found
            .imported
            .iter()
            .find(|i| i.global_id == "sm")
            .expect("a column");
        assert!(
            (faces_area(column) - 6.0e6).abs() < 1.0,
            "{}",
            faces_area(column)
        );
    }

    #[test]
    #[test]
    fn a_concave_face_and_a_face_with_a_hole_are_read_whole() {
        // An L-shaped face (3 000 000 mm²) and a 2000 by 4000 face with a 1000 by 1000 hole (3 000 000 mm²).
        let extra = "#50=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(2000.,0.,0.),(2000.,1000.,0.),(1000.,1000.,0.),(1000.,2000.,0.),(0.,2000.,0.),(3000.,0.,0.),(5000.,0.,0.),(5000.,2000.,0.),(3000.,2000.,0.),(3500.,500.,0.),(4500.,500.,0.),(4500.,1500.,0.),(3500.,1500.,0.)));\n\
#51=IFCINDEXEDPOLYGONALFACE((1,2,3,4,5,6));\n\
#56=IFCINDEXEDPOLYGONALFACEWITHVOIDS((7,8,9,10),((11,12,13,14)));\n\
#52=IFCPOLYGONALFACESET(.F.,#50,(#51,#56),$);\n\
#53=IFCSHAPEREPRESENTATION($,'Body','Body',(#52));\n\
#54=IFCPRODUCTDEFINITIONSHAPE($,$,(#53));\n\
#55=IFCCOLUMN('lf',$,$,$,$,#9,#54,$);\n";
        let found = read_with(extra);
        let column = found
            .imported
            .iter()
            .find(|i| i.global_id == "lf")
            .expect("a column");
        assert_eq!(column.faces.len(), 2);
        assert_eq!(column.faces[1].holes.len(), 1);
        assert!(
            (faces_area(column) - 6.0e6).abs() < 1.0,
            "{}",
            faces_area(column)
        );
    }

    /// The clip of a wall cut by a plane at z = 1350 with the given operator and agreement flag.
    fn wall_clipped_by(operator: &str, agreement: &str) -> Clip {
        let extra = format!(
            "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n#65=IFCPLANE(#64);\n\
#66=IFCHALFSPACESOLID(#65,{agreement});\n#67=IFCBOOLEANCLIPPINGRESULT({operator},#6,#66);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#67));\n#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n"
        );
        let found = read_with(&extra);
        let wall = found
            .imported
            .iter()
            .find(|i| i.global_id == "cw")
            .expect("a wall");
        assert_eq!(wall.prisms.len(), 1);
        wall.prisms[0].clips[0].clone()
    }

    #[test]
    fn the_four_clip_combinations_give_the_right_side_and_operator() {
        // Agreement TRUE: the material is on the side the normal points away from, so the half-space
        // (the region clipped) is the side the normal points away from. FALSE is the side it points into.
        let cases = [
            (".DIFFERENCE.", ".T.", -1.0, true),
            (".DIFFERENCE.", ".F.", 1.0, true),
            (".INTERSECTION.", ".T.", -1.0, false),
            (".INTERSECTION.", ".F.", 1.0, false),
        ];
        for (operator, agreement, z, remove) in cases {
            let clip = wall_clipped_by(operator, agreement);
            assert!(
                (clip.normal[2] - z).abs() < 1e-9,
                "{operator} {agreement}: {:?}",
                clip.normal
            );
            assert!((clip.origin[2] - 1350.0).abs() < 1e-6, "{:?}", clip.origin);
            assert_eq!(clip.remove, remove, "{operator} {agreement}");
            assert!(clip.boundary.is_none());
        }
    }

    #[test]
    fn two_clips_on_one_wall_chain_into_one_solid() {
        // A gable-style wall: cut at z = 1350, then again at x = 500 (agreement FALSE, difference).
        let extra = "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n#65=IFCPLANE(#64);\n\
#66=IFCHALFSPACESOLID(#65,.F.);\n#67=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#66);\n\
#72=IFCCARTESIANPOINT((500.,0.,0.));\n#74=IFCDIRECTION((1.,0.,0.));\n\
#75=IFCAXIS2PLACEMENT3D(#72,#74,#62);\n#76=IFCPLANE(#75);\n#77=IFCHALFSPACESOLID(#76,.F.);\n\
#78=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#67,#77);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#78));\n#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n";
        let found = read_with(extra);
        let wall = found
            .imported
            .iter()
            .find(|i| i.global_id == "cw")
            .expect("a wall");
        assert_eq!(wall.prisms.len(), 1);
        assert_eq!(wall.prisms[0].clips.len(), 2);
        assert!((wall.prisms[0].clips[1].origin[0] - 500.0).abs() < 1e-6);
    }

    #[test]
    fn a_bounded_half_space_carries_its_boundary_in_millimetres() {
        let extra = "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n#65=IFCPLANE(#64);\n\
#80=IFCCARTESIANPOINT((-1000.,-1000.));\n#81=IFCCARTESIANPOINT((1000.,-1000.));\n\
#82=IFCCARTESIANPOINT((1000.,1000.));\n#83=IFCCARTESIANPOINT((-1000.,1000.));\n\
#84=IFCPOLYLINE((#80,#81,#82,#83,#80));\n\
#85=IFCPOLYGONALBOUNDEDHALFSPACE(#65,.F.,#64,#84);\n\
#67=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#85);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#67));\n#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n";
        let found = read_with(extra);
        let wall = found
            .imported
            .iter()
            .find(|i| i.global_id == "cw")
            .expect("a wall");
        let clip = &wall.prisms[0].clips[0];
        let boundary = clip.boundary.as_ref().expect("a boundary");
        assert_eq!(boundary.len(), 5);
        assert!((boundary[1][0] - 1000.0).abs() < 1e-6, "{:?}", boundary[1]);
        assert!((clip.normal[2] - 1.0).abs() < 1e-9, "{:?}", clip.normal);
    }

    #[test]
    fn a_wall_cut_by_a_half_space_carries_the_clip_in_millimetres() {
        // The wall's extrusion (#6) minus the half-space above z = 1350 on the plane's normal.
        let extra = "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n\
#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n\
#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n\
#65=IFCPLANE(#64);\n\
#66=IFCHALFSPACESOLID(#65,.T.);\n\
#67=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#66);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#67));\n\
#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n";
        let found = read_with(extra);
        let wall = found
            .imported
            .iter()
            .find(|i| i.global_id == "cw")
            .expect("a wall");
        assert_eq!(wall.prisms.len(), 1);
        let clip = &wall.prisms[0].clips;
        assert_eq!(clip.len(), 1);
        assert!(
            (clip[0].origin[2] - 1350.0).abs() < 1e-6,
            "{:?}",
            clip[0].origin
        );
        assert!(
            (clip[0].normal[2] - 1.0).abs() < 1e-9,
            "{:?}",
            clip[0].normal
        );
        assert!(clip[0].remove);
    }

    #[test]
    fn a_file_without_a_length_unit_is_refused() {
        let text = FILE.replace("#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);", "");
        let file = read(&text).expect("a file");
        assert!(products(&file).is_err());
    }
}
