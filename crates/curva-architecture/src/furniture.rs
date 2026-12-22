//! Furniture from OPO's library (spec `docs/commands/visualarq-tests/behaviour/21-furniture-and-elements.md`):
//! the seven furniture objects built into Curva, each evaluated with its own default values and
//! turned into solids in the model's unit, at its own origin.
//!
//! The library's sizes are illustrative and not yet checked, so these are its defaults as they
//! are; a style's sizes come later.

use crate::convert::{self, Report};
use crate::walls::{Detail, WallError, built_in, failed};
use curva_kernel::Body;
use serde_json::Map;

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

/// The solids of the library object `word` (a short name, any case), in the model's unit, at its
/// own origin. `unit` is the model's unit in millimetres. `None` when no library object has that
/// name.
///
/// # Errors
///
/// When the object cannot be loaded, evaluated or turned into solids.
pub fn solids(word: &str, unit: f64) -> Result<Option<Vec<Body>>, WallError> {
    let word = word.trim().to_ascii_lowercase();
    let Some((id, bytes)) = OBJECTS.iter().find(|(id, _)| short(id) == short(&word)) else {
        return Ok(None);
    };
    let (library, object) = built_in(id, bytes)?;
    let evaluated = object
        .evaluate(&library, &Map::new(), &Map::new(), None)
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
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seven library objects are there under their short names.
    #[test]
    fn the_seven_library_objects_have_their_names() {
        assert_eq!(
            names(),
            [
                "bed", "chair", "desk", "shelving", "sofa", "storage", "table"
            ]
        );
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
}
