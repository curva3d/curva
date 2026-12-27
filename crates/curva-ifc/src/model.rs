//! The geometry layer of an IFC import: the length unit, the placements of products (nested, read to
//! the root of the file) and a survey of the products by class. Bodies are read in a later step, so a
//! product whose placement resolves is counted as kept with no body yet, and the survey says so
//! rather than counting it as complete.

use crate::read::{Entity, File, Value};
use crate::{body, levels, place};
use std::collections::{BTreeMap, HashMap};

/// How deep placements may nest before they are taken for a loop.
const MAX_NESTING: u32 = 64;

/// IFC product kinds the survey counts. An object of another kind is not a product here.
pub(crate) const PRODUCTS: &[&str] = &[
    "IFCWALL",
    "IFCWALLSTANDARDCASE",
    "IFCSLAB",
    "IFCDOOR",
    "IFCWINDOW",
    "IFCCOLUMN",
    "IFCBEAM",
    "IFCMEMBER",
    "IFCPLATE",
    "IFCROOF",
    "IFCSTAIR",
    "IFCSTAIRFLIGHT",
    "IFCRAILING",
    "IFCCURTAINWALL",
    "IFCFURNITURE",
    "IFCSPACE",
    "IFCCOVERING",
    "IFCFOOTING",
    "IFCBUILDINGELEMENTPROXY",
    "IFCOPENINGELEMENT",
];

/// Where a placed object sits: its origin and its axes, in the file's length unit, in the frame of
/// the file's root.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The origin of the frame.
    pub origin: [f64; 3],
    /// The unit vector of its x axis.
    pub x: [f64; 3],
    /// The unit vector of its y axis.
    pub y: [f64; 3],
    /// The unit vector of its z axis.
    pub z: [f64; 3],
}

impl Frame {
    /// The frame of the root itself: no move, no turn.
    pub const ROOT: Frame = Frame {
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        z: [0.0, 0.0, 1.0],
    };

    /// The point `p`, given in this frame, in the frame this one sits in.
    #[must_use]
    pub fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        add(self.origin, in_parent(self, p))
    }

    /// This frame, given in the frame `parent` (its origin and axes are in `parent`'s terms).
    #[must_use]
    pub fn within(&self, parent: &Frame) -> Frame {
        let origin = add(parent.origin, in_parent(parent, self.origin));
        Frame {
            origin,
            x: in_parent(parent, self.x),
            y: in_parent(parent, self.y),
            z: in_parent(parent, self.z),
        }
    }
}

/// The entities of a file by their number.
pub struct Lookup<'a> {
    by_id: HashMap<u32, &'a Entity>,
}

impl<'a> Lookup<'a> {
    /// Indexes the entities of `file`.
    #[must_use]
    pub fn new(file: &'a File) -> Self {
        Self {
            by_id: file.entities.iter().map(|e| (e.id, e)).collect(),
        }
    }

    pub(crate) fn get(&self, id: u32) -> Result<&'a Entity, String> {
        self.by_id
            .get(&id)
            .copied()
            .ok_or_else(|| format!("#{id} is not in the file"))
    }
}

/// The length of one model unit in metres, from the file's `IFCSIUNIT(..., .LENGTHUNIT., prefix,
/// .METRE.)`; `None` when the file declares no length unit or one this reader does not know.
#[must_use]
pub fn length_unit_metres(file: &File) -> Option<f64> {
    let unit = file.entities.iter().find(|e| {
        e.kind == "IFCSIUNIT"
            && matches!(e.args.get(1), Some(Value::Enum(name)) if name == "LENGTHUNIT")
    })?;
    match unit.args.get(2)? {
        Value::Nil => Some(1.0),
        Value::Enum(prefix) => match prefix.as_str() {
            "EXA" => Some(1e18),
            "PETA" => Some(1e15),
            "TERA" => Some(1e12),
            "GIGA" => Some(1e9),
            "MEGA" => Some(1e6),
            "KILO" => Some(1e3),
            "HECTO" => Some(1e2),
            "DECA" => Some(1e1),
            "DECI" => Some(1e-1),
            "CENTI" => Some(1e-2),
            "MILLI" => Some(1e-3),
            "MICRO" => Some(1e-6),
            "NANO" => Some(1e-9),
            _ => None,
        },
        _ => None,
    }
}

/// The frame of an `IFCLOCALPLACEMENT`, its chain of placements read down to the root of the file.
///
/// # Errors
///
/// When a placement or a point is missing or not of the kind expected, or the placements loop.
pub fn placement(lookup: &Lookup, id: u32, depth: u32) -> Result<Frame, String> {
    if depth > MAX_NESTING {
        return Err("its placements nest too deep, or loop".to_owned());
    }
    let entity = lookup.get(id)?;
    if entity.kind != "IFCLOCALPLACEMENT" {
        return Err(format!("#{id} is {}, not a placement", entity.kind));
    }
    let local = match entity.args.get(1) {
        Some(Value::Ref(axes)) => axis2(lookup, *axes)?,
        _ => return Err(format!("#{id} has no axes")),
    };
    match entity.args.first() {
        Some(Value::Ref(parent)) => Ok(local.within(&placement(lookup, *parent, depth + 1)?)),
        _ => Ok(local),
    }
}

/// The frame of an `IFCAXIS2PLACEMENT3D`: origin, the axis (z) and the reference direction (x).
pub(crate) fn axis2(lookup: &Lookup, id: u32) -> Result<Frame, String> {
    let entity = lookup.get(id)?;
    if entity.kind != "IFCAXIS2PLACEMENT3D" {
        return Err(format!("#{id} is {}, not a 3D axis placement", entity.kind));
    }
    let origin = match entity.args.first() {
        Some(Value::Ref(p)) => point(lookup, *p)?,
        _ => [0.0; 3],
    };
    let axis = match entity.args.get(1) {
        Some(Value::Ref(d)) => direction(lookup, *d)?,
        _ => [0.0, 0.0, 1.0],
    };
    let reference = match entity.args.get(2) {
        Some(Value::Ref(d)) => direction(lookup, *d)?,
        _ => [1.0, 0.0, 0.0],
    };
    let z = unit(axis).ok_or_else(|| format!("#{id} has a zero axis"))?;
    let x = unit(sub(reference, scale(z, dot(reference, z))))
        .ok_or_else(|| format!("#{id} has a reference along its axis"))?;
    Ok(Frame {
        origin,
        x,
        y: cross(z, x),
        z,
    })
}

pub(crate) fn point(lookup: &Lookup, id: u32) -> Result<[f64; 3], String> {
    let entity = lookup.get(id)?;
    if entity.kind != "IFCCARTESIANPOINT" {
        return Err(format!("#{id} is {}, not a point", entity.kind));
    }
    coordinates(entity.args.first(), id)
}

pub(crate) fn direction(lookup: &Lookup, id: u32) -> Result<[f64; 3], String> {
    let entity = lookup.get(id)?;
    if entity.kind != "IFCDIRECTION" {
        return Err(format!("#{id} is {}, not a direction", entity.kind));
    }
    coordinates(entity.args.first(), id)
}

/// Two or three numbers; a two-number point is taken as lying in the plane (z = 0).
fn coordinates(value: Option<&Value>, id: u32) -> Result<[f64; 3], String> {
    let Some(Value::List(items)) = value else {
        return Err(format!("#{id} has no coordinates"));
    };
    let numbers: Option<Vec<f64>> = items.iter().map(number).collect();
    match numbers.as_deref() {
        Some([x, y]) => Ok([*x, *y, 0.0]),
        Some([x, y, z]) => Ok([*x, *y, *z]),
        _ => Err(format!("#{id} does not have two or three numbers")),
    }
}

pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Real(r) => Some(*r),
        // Integers are small in a file's coordinates, so the conversion is exact in practice.
        #[allow(clippy::cast_precision_loss)]
        Value::Int(i) => Some(*i as f64),
        _ => None,
    }
}

/// What the survey found in a file: its unit, the products it keeps and those it leaves out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Survey {
    /// The metres in one model unit, if the file declares a length unit this reader knows.
    pub length_metres: Option<f64>,
    /// Products by class whose placement resolves. Their bodies are not read yet.
    pub kept: BTreeMap<String, u32>,
    /// Products left out, by class and the reason.
    pub left_out: BTreeMap<(String, String), u32>,
    /// Representation items read, by their type name (such as `IFCEXTRUDEDAREASOLID`).
    pub items: BTreeMap<String, u32>,
    /// Representation items not read, by their type name and the reason.
    pub items_left_out: BTreeMap<(String, String), u32>,
    /// Kept products that lie in no storey.
    pub without_storey: u32,
    /// The move that puts a far-off model near the origin, in model units; `None` when it is near.
    pub shift: Option<[f64; 3]>,
}

/// Surveys the products of a file: each product of a counted class is kept when its placement
/// resolves, and left out with its reason when not. It also counts the kept products that lie in no
/// storey, and the move that would put a far-off model near the origin.
#[must_use]
pub fn survey(file: &File) -> Survey {
    let lookup = Lookup::new(file);
    let length = length_unit_metres(file);
    let storey = levels::storey_of_products(file);
    let mut out = Survey {
        length_metres: length,
        ..Survey::default()
    };
    let mut origins = Vec::new();
    for entity in &file.entities {
        if !PRODUCTS.contains(&entity.kind.as_str()) {
            continue;
        }
        match product_frame(&lookup, entity) {
            Ok(frame) => {
                *out.kept.entry(entity.kind.clone()).or_insert(0) += 1;
                origins.push(frame.origin);
                if !storey.contains_key(&entity.id) {
                    out.without_storey += 1;
                }
            }
            Err(reason) => {
                *out.left_out
                    .entry((entity.kind.clone(), reason))
                    .or_insert(0) += 1;
            }
        }
        for (item_kind, read) in body::items_of(&lookup, entity) {
            match read {
                Ok(_) => *out.items.entry(item_kind).or_insert(0) += 1,
                Err(reason) => {
                    *out.items_left_out.entry((item_kind, reason)).or_insert(0) += 1;
                }
            }
        }
    }
    if let Some(unit) = length {
        out.shift = place::shift_for(&origins, place::FAR_METRES / unit);
    }
    out
}

/// The frame of a product's placement, or the reason it is left out.
pub(crate) fn product_frame(lookup: &Lookup, entity: &Entity) -> Result<Frame, String> {
    if entity.kind == "IFCOPENINGELEMENT" {
        return Err("an opening, cut into its host".to_owned());
    }
    match entity.args.get(5) {
        Some(Value::Ref(p)) => placement(lookup, *p, 0).map_err(|e| format!("placement: {e}")),
        _ => Err("no placement".to_owned()),
    }
}

fn in_parent(parent: &Frame, v: [f64; 3]) -> [f64; 3] {
    let mut out = [0.0; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = parent.x[i] * v[0] + parent.y[i] * v[1] + parent.z[i] * v[2];
    }
    out
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The unit vector along `a`; `None` when `a` has no length.
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(a, a).sqrt();
    (length > 1e-12).then(|| scale(a, 1.0 / length))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::read;

    /// A storey at z 3000, a wall 1000 along it nested in that storey, and a door with no placement.
    const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n\
#2=IFCCARTESIANPOINT((0.,0.,3000.));\n\
#3=IFCAXIS2PLACEMENT3D(#2,$,$);\n\
#4=IFCLOCALPLACEMENT($,#3);\n\
#5=IFCCARTESIANPOINT((1000.,0.,0.));\n\
#6=IFCAXIS2PLACEMENT3D(#5,$,$);\n\
#7=IFCLOCALPLACEMENT(#4,#6);\n\
#8=IFCWALL('g',$,$,$,$,#7,$,$);\n\
#9=IFCDOOR('d',$,$,$,$,$,$,$);\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn the_length_unit_is_read_with_its_prefix() {
        let file = read(FILE).expect("a file");
        assert_eq!(length_unit_metres(&file), Some(0.001));
    }

    #[test]
    fn a_nested_placement_is_read_down_to_the_root() {
        let file = read(FILE).expect("a file");
        let lookup = Lookup::new(&file);
        let frame = placement(&lookup, 7, 0).expect("a placement");
        assert_eq!(frame.origin, [1000.0, 0.0, 3000.0]);
        assert_eq!(frame.z, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_placement_that_loops_is_reported_not_followed_forever() {
        let text = FILE.replace(
            "#7=IFCLOCALPLACEMENT(#4,#6);",
            "#7=IFCLOCALPLACEMENT(#7,#6);",
        );
        let file = read(&text).expect("a file");
        let lookup = Lookup::new(&file);
        let error = placement(&lookup, 7, 0).expect_err("a loop");
        assert!(error.contains("too deep"), "{error}");
    }

    #[test]
    fn the_survey_keeps_a_placed_product_and_says_why_it_leaves_out_one_without_a_placement() {
        let file = read(FILE).expect("a file");
        let report = survey(&file);
        assert_eq!(report.length_metres, Some(0.001));
        assert_eq!(report.kept.get("IFCWALL"), Some(&1));
        assert_eq!(
            report
                .left_out
                .get(&("IFCDOOR".to_owned(), "no placement".to_owned())),
            Some(&1)
        );
    }

    #[test]
    fn a_file_without_a_length_unit_says_so() {
        let text = FILE.replace("#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);", "");
        let file = read(&text).expect("a file");
        assert_eq!(length_unit_metres(&file), None);
    }
}
