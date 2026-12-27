//! Furniture from OPO's library (spec `docs/commands/visualarq-tests/behaviour/21-furniture-and-elements.md`):
//! the seven furniture objects built into Curva. A piece is an OPO object of its library type,
//! with its base point and the point it turns to as inputs, so it keeps its kind and its values,
//! shows them in Properties, and is built again when they change. Its solids are built at the
//! library's default sizes, which are illustrative and not yet checked.

use crate::convert::{self, Report};
use crate::walls::{Detail, WallError, built_in, failed};
use curva_document::Document;
use curva_document::Shape;
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, Rebuilt};
use curva_document::plan::{Level, PlanCurve, PlanData, PlanRole};
use curva_kernel::{Body, Point};
use opo_engine::Parameter;
use serde_json::{Map, Value};

/// The input that holds where a piece stands: its base point, in the model's unit.
pub const BASE_POINT: &str = "base";
/// The input that holds the point a piece turns to, in the model's unit.
pub const TURN_POINT: &str = "turn";
/// The setting that a piece is mirrored about its own middle, across its width. A flip toggles it.
pub const MIRRORED: &str = "mirrored";
/// Mirrors a piece built at the origin across the plane through its middle (x = 0), before it turns.
const MIRROR_X: [[f64; 4]; 4] = [
    [-1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The piece mirrored about its own middle, in place: its base and turn points stay, so its insertion
/// centre stays. Flipping twice gives back the same piece.
#[must_use]
pub fn flipped(object: &OpoObject) -> OpoObject {
    let mut turned = object.clone();
    let now = turned
        .values
        .get(MIRRORED)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    turned.values.insert(MIRRORED.to_owned(), Value::Bool(!now));
    turned
}

/// The library objects built into Curva, by their OPO ids, with their files (`assets/README.md`).
/// From `opo-format/library` at 4e640e6, CC0-1.0.
const OBJECTS: &[(&str, &[u8])] = &[
    (
        "furniture-bed",
        include_bytes!("../assets/furniture/furniture-bed/object.ifcx"),
    ),
    (
        "furniture-chair",
        include_bytes!("../assets/furniture/furniture-chair/object.ifcx"),
    ),
    (
        "furniture-desk",
        include_bytes!("../assets/furniture/furniture-desk/object.ifcx"),
    ),
    (
        "furniture-shelving",
        include_bytes!("../assets/furniture/furniture-shelving/object.ifcx"),
    ),
    (
        "furniture-sofa",
        include_bytes!("../assets/furniture/furniture-sofa/object.ifcx"),
    ),
    (
        "furniture-storage",
        include_bytes!("../assets/furniture/furniture-storage/object.ifcx"),
    ),
    (
        "furniture-table",
        include_bytes!("../assets/furniture/furniture-table/object.ifcx"),
    ),
];

/// The short name of an object id: `furniture-chair` is `chair`.
fn short(id: &str) -> &str {
    id.strip_prefix("furniture-").unwrap_or(id)
}

/// The short names of the library objects, in order: `bed`, `chair`, `desk`, `shelving`, `sofa`,
/// `storage`, `table`.
#[must_use]
pub fn names() -> Vec<&'static str> {
    OBJECTS.iter().map(|&(id, _)| short(id)).collect()
}

/// The OPO type key of the library object a short name (any case) stands for, such as
/// `furniture-chair` for `chair`. `None` when no library object has that name.
#[must_use]
pub fn key_named(word: &str) -> Option<&'static str> {
    let word = word.trim().to_ascii_lowercase();
    OBJECTS
        .iter()
        .find(|(id, _)| short(id) == short(&word))
        .map(|&(id, _)| id)
}

/// Whether `key` is one of the library's furniture types.
#[must_use]
pub fn is_furniture(key: &str) -> bool {
    OBJECTS.iter().any(|&(id, _)| id == key)
}

/// The file of a library type, as a document keeps it.
#[must_use]
pub fn type_file(key: &str) -> Option<&'static [u8]> {
    OBJECTS
        .iter()
        .find(|&&(id, _)| id == key)
        .map(|&(_, bytes)| bytes)
}

/// The type loaded from its file.
fn object(key: &str) -> Result<(opo_engine::Library, opo_engine::Object), WallError> {
    let bytes =
        type_file(key).ok_or_else(|| WallError(format!("{key} is not a furniture type")))?;
    built_in(key, bytes)
}

/// The settings of a library type, for Properties.
#[must_use]
pub fn parameters_of(key: &str) -> Vec<Parameter> {
    object(key).map_or_else(|_| Vec::new(), |(_, o)| o.parameters())
}

/// The solids of a library type with `values` (its own, or none for its defaults), in the model's
/// unit, at its origin. `unit` is the model's unit in millimetres.
///
/// # Errors
///
/// When the type cannot be loaded, evaluated or turned into solids.
pub fn solids_of(
    key: &str,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let (library, object) = object(key)?;
    let evaluated = object
        .evaluate(&library, values, &Map::new(), None)
        .map_err(failed)?;
    // OPO's solids come in millimetres; the model's unit is `unit` millimetres.
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3][3] = 1.0;
    let mut report = Report::default();
    let mut out = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            out.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(out)
}

/// The solids of the library object `word` at its default sizes, in the model's unit, at its own
/// origin. `None` when no library object has that name.
///
/// # Errors
///
/// As [`solids_of`].
pub fn solids(word: &str, unit: f64) -> Result<Option<Vec<Body>>, WallError> {
    match key_named(word) {
        Some(key) => solids_of(key, &Map::new(), unit).map(Some),
        None => Ok(None),
    }
}

/// Rebuilds each furniture object of `ids`, adding its copy to `out`, or its id and the reason to
/// `failed`. A piece is built at the origin and then turned about the vertical axis by the angle
/// from its base point to its turn point, and stands at its base point.
pub(crate) fn rebuild_each(
    doc: &Document,
    ids: &[u64],
    unit: f64,
    out: &mut Vec<Rebuilt>,
    failed: &mut Vec<(Vec<u64>, String)>,
) {
    for &id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        match rebuild(id, object, unit) {
            Ok(made) => out.push(made),
            Err(error) => failed.push((vec![id], error.to_string())),
        }
    }
}

/// A furniture object's copy, as the document keeps it.
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let base: Point = object
        .inputs
        .get(BASE_POINT)
        .and_then(|points| points.first().copied())
        .ok_or_else(|| WallError(format!("furniture {id} has no base point")))?;
    let turn = object
        .inputs
        .get(TURN_POINT)
        .and_then(|points| points.first().copied())
        .unwrap_or(base);
    let angle = (turn[1] - base[1]).atan2(turn[0] - base[0]);
    let (c, s) = (angle.cos(), angle.sin());
    // Row vectors, the translation in the last row: turn about z, then stand at the base point.
    let place = [
        [c, s, 0.0, 0.0],
        [-s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [base[0], base[1], base[2], 1.0],
    ];
    let mirror = object
        .values
        .get(MIRRORED)
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let bodies = solids_of(&object.opo_type, &object.values, unit)?
        .into_iter()
        .map(|body| {
            if mirror {
                body.transformed(MIRROR_X)
            } else {
                Ok(body)
            }
        })
        .map(|body| body.map_err(failed)?.transformed(place).map_err(failed))
        .collect::<Result<Vec<_>, _>>()?;
    let plan = plan_of(&bodies, base[2], unit);
    let shapes = bodies.into_iter().map(Shape::Body).collect();
    Ok(Rebuilt {
        object: id,
        key: format!("furniture {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: Some(plan),
    })
}

/// The plan's cut height above a piece's base, in millimetres.
const PLAN_CUT_MM: f64 = 1200.0;

/// A piece's plan lines, in the model: where a solid is cut by the plan's cut height, its cut
/// (`Cut`) at that height; where it lies wholly below, its outline seen from above (`Below`),
/// drawn in full; a solid wholly above is not drawn. `base_z` is the piece's base height and
/// `unit` the model's unit in millimetres.
fn plan_of(bodies: &[Body], base_z: f64, unit: f64) -> PlanData {
    let cut = base_z + PLAN_CUT_MM / unit;
    let mut curves = Vec::new();
    for body in bodies {
        let Ok((lo, hi)) = body.bounds() else {
            continue;
        };
        if lo[2] >= cut {
            continue;
        }
        let made = if hi[2] > cut {
            body.section([0.0, 0.0, cut], [0.0, 0.0, 1.0])
                .map(|lines| (lines, PlanRole::Cut))
        } else {
            body.silhouette([0.0, 0.0, 1.0])
                .map(|lines| (lines, PlanRole::Below))
        };
        if let Ok((lines, role)) = made {
            curves.extend(lines.into_iter().map(|curve| PlanCurve {
                curve,
                role,
                category: "furniture".to_owned(),
                level: Level::Medium,
                hatch: None,
            }));
        }
    }
    PlanData {
        curves,
        ..PlanData::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoType;
    use std::sync::Arc;

    /// The seven library objects are there under their short names.
    #[test]
    fn the_seven_library_objects_have_their_names() {
        assert_eq!(
            names(),
            [
                "bed", "chair", "desk", "shelving", "sofa", "storage", "table"
            ]
        );
        assert_eq!(key_named("Chair"), Some("furniture-chair"));
        assert_eq!(key_named("tree"), None);
    }

    /// Each library object makes solids at its default values, and an unknown name makes none.
    #[test]
    fn each_library_object_makes_solids() {
        for name in names() {
            let made = solids(name, 1.0)
                .unwrap_or_else(|e| panic!("{name} failed: {e:?}"))
                .unwrap_or_else(|| panic!("{name} is not a library object"));
            assert!(!made.is_empty(), "{name} made no solids");
        }
        assert!(solids("tree", 1.0).unwrap().is_none());
    }

    /// A chair in plan has lines: a chair lower than the cut height is drawn in full, as its
    /// outline seen from above.
    #[test]
    fn a_chair_has_plan_lines() {
        let bodies = solids_of("furniture-chair", &Map::new(), 1.0).unwrap();
        let plan = plan_of(&bodies, 0.0, 1.0);
        assert!(!plan.curves.is_empty());
        assert!(
            plan.curves
                .iter()
                .all(|c| c.role == PlanRole::Below || c.role == PlanRole::Cut)
        );
    }

    /// A chair placed in a document is an OPO object of its type, built where it was placed.
    #[test]
    fn a_chair_in_a_document_is_built_where_it_stands() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let key = "furniture-chair";
        doc.add_opo_type(OpoType {
            key: key.to_owned(),
            bytes: Arc::from(type_file(key).unwrap()),
        });
        let id = doc.add_opo(
            OpoObject::new(key)
                .with_input(BASE_POINT, vec![[1000.0, 2000.0, 0.0]])
                .with_input(TURN_POINT, vec![[1000.0, 3000.0, 0.0]]),
        );
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }
}

#[cfg(test)]
mod flip_tests {
    use super::*;

    fn piece(base: Point, turn: Point) -> OpoObject {
        OpoObject::new("furniture-chair")
            .with_input(BASE_POINT, vec![base])
            .with_input(TURN_POINT, vec![turn])
    }

    /// A piece mirrors in place: its base and turn stay, so its insertion centre stays; the mirror
    /// is a stored setting. Flipping again gives back the same piece.
    #[test]
    fn a_piece_mirrors_in_place_and_twice_gives_back_the_same_piece() {
        let metres = piece([2.0, 3.0, 0.0], [3.0, 3.0, 0.0]);
        let once = flipped(&metres);
        assert_eq!(once.inputs.get(BASE_POINT), metres.inputs.get(BASE_POINT));
        assert_eq!(once.inputs.get(TURN_POINT), metres.inputs.get(TURN_POINT));
        assert_eq!(once.values.get(MIRRORED), Some(&Value::Bool(true)));
        let twice = flipped(&once);
        assert_eq!(twice.values, metres.values);
    }

    /// The same flip in a millimetre model: the base and turn are in millimetres and stay put.
    #[test]
    fn a_piece_mirrors_the_same_in_a_millimetre_model() {
        let mm = piece([2000.0, 3000.0, 0.0], [3000.0, 3000.0, 0.0]);
        let once = flipped(&mm);
        assert_eq!(
            once.inputs.get(BASE_POINT),
            Some(&vec![[2000.0, 3000.0, 0.0]])
        );
        assert_eq!(flipped(&once).values, mm.values);
    }
}
