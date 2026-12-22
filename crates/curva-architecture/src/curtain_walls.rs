//! Curtain walls: OPO's stick curtain wall, built in (spec `docs/specs/curtain-walls.md`, step 1).
//!
//! The stick curtain wall refers to its mullion and panel objects by id, so the three objects are
//! written together under one cache folder, in the layout the references resolve in
//! (`library/objects/<name>/object.ifcx`), and the stick is loaded from there.

use crate::convert::{self, MM, Report};
use crate::walls::{Detail, WallError, cached, failed, fingerprint};
use curva_document::blocks::PLACED_AS_IS;
use curva_document::opo::{OpoObject, PATH, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Point};
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The stick curtain wall's object id, as its folder is named.
pub const STICK: &str = "curtain-wall-stick";

/// The type a curtain wall has in the document: the stick, built from its line and settings.
pub const CURTAIN_TYPE: &str = "IfcCurtainWall";

/// The setting that keeps the wall's height, in millimetres. OPO ignores it, as it ignores the
/// other keys Curva keeps with an object.
pub const HEIGHT: &str = "height";

/// The setting that keeps the wall's alignment on the drawn line: `Left`, `Centre` or `Right`.
pub const ALIGNMENT: &str = "alignment";

/// The height a new curtain wall gets, in millimetres: the library's storey default of 2700.
pub const DEFAULT_HEIGHT: f64 = 2700.0;

/// The three objects, by folder name, with their built bytes.
const OBJECTS: [(&str, &[u8]); 3] = [
    (
        "curtain-wall-stick",
        include_bytes!("../assets/curtain-wall/library/objects/curtain-wall-stick/object.ifcx"),
    ),
    (
        "curtain-wall-mullion",
        include_bytes!("../assets/curtain-wall/library/objects/curtain-wall-mullion/object.ifcx"),
    ),
    (
        "curtain-wall-panel",
        include_bytes!("../assets/curtain-wall/library/objects/curtain-wall-panel/object.ifcx"),
    ),
];

/// The built-in stick curtain wall, with the library it refers to, loaded once.
pub fn stick() -> Result<&'static (Library, Object), WallError> {
    static STICK_OBJECT: OnceLock<(Library, Object)> = OnceLock::new();
    cached(&STICK_OBJECT, || load(&std::env::temp_dir(), STICK))
}

/// Writes the three objects under `base` and loads `name` from them.
fn load(base: &Path, name: &str) -> Result<(Library, Object), WallError> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let bytes: Vec<u8> = OBJECTS
        .iter()
        .flat_map(|(_, b)| b.iter().copied())
        .collect();
    let root: PathBuf = base
        .join(format!("curva-opo-{}", env!("CARGO_PKG_VERSION")))
        .join(format!("{:016x}-curtain", fingerprint(&bytes)));
    for (object, data) in OBJECTS {
        let folder = root.join("library").join("objects").join(object);
        let file = folder.join("object.ifcx");
        if std::fs::read(&file).ok().as_deref() != Some(data) {
            std::fs::create_dir_all(&folder).map_err(failed)?;
            std::fs::write(&file, data).map_err(failed)?;
        }
    }
    let library = Library::new(&root);
    let object = library
        .load(&root.join("library").join("objects").join(name))
        .map_err(failed)?;
    Ok((library, object))
}

/// OPO's stick curtain wall on the straight line from `start` to `end`, `height` high from the
/// ground, with `values` as its own settings. Points and height are in the model's unit, and
/// `unit` is that unit in millimetres.
///
/// # Errors
///
/// When the built-in stick cannot be loaded, or OPO refuses the line (for example a run too short
/// for its end members).
pub fn line(
    start: Point,
    end: Point,
    height: f64,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Evaluated<'static>, WallError> {
    let (library, stick) = stick()?;
    let metres = |v: f64| v * unit / MM;
    let baseline = Value::Array(vec![
        json!([metres(start[0]), metres(start[1])]),
        json!([metres(end[0]), metres(end[1])]),
    ]);
    let mut inputs = Map::new();
    inputs.insert(
        "surface".to_owned(),
        json!({"baseline": baseline, "base": 0.0, "top": metres(height)}),
    );
    stick
        .evaluate(library, values, &inputs, None)
        .map_err(failed)
}

/// The settings of a curtain wall: the glass plane and its offset as OPO gives them, and the
/// height and alignment Curva keeps. The wall lies on the drawn line as `alignment` says: `Left`
/// puts the drawn line on the outer face, `Right` on the inner face, `Centre` in the middle.
/// `offset_mm` moves the glass from the drawn line.
pub fn settings(alignment: &str, offset_mm: f64, height_mm: f64) -> Map<String, Value> {
    let plane = match alignment {
        "Left" => "outer",
        "Right" => "inner",
        _ => "centre",
    };
    let mut values = Map::new();
    values.insert("glass_plane".to_owned(), json!(plane));
    values.insert("glass_plane_offset".to_owned(), json!(offset_mm / MM));
    values.insert(HEIGHT.to_owned(), json!(height_mm));
    values.insert(ALIGNMENT.to_owned(), json!(alignment));
    values
}

/// The solids of the curtain wall on the line from `start` to `end`, at `start`'s height, in the
/// model's frame. `unit` is the model's unit in millimetres, and the height comes from `values`.
///
/// # Errors
///
/// As [`line`], and when a solid cannot be made.
pub fn solids(
    start: Point,
    end: Point,
    values: &Map<String, Value>,
    unit: f64,
) -> Result<Vec<Body>, WallError> {
    let height_mm = values
        .get(HEIGHT)
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_HEIGHT);
    let evaluated = line(start, end, height_mm / unit, values, unit)?;
    let mut to_model = [[0.0; 4]; 4];
    for (i, row) in to_model.iter_mut().enumerate().take(3) {
        row[i] = 1.0 / unit;
    }
    to_model[3] = [0.0, 0.0, start[2], 1.0];
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).map_err(failed)? {
        if let Some(body) = convert::body(&part.body, &mut report).map_err(failed)? {
            solids.push(body.transformed(to_model).map_err(failed)?);
        }
    }
    Ok(solids)
}

/// Rebuilds each curtain wall of `ids`, adding its copy to `out`, or its id and the reason to
/// `failed`.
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

/// A curtain wall's copy, as the document keeps it, from its line and settings.
fn rebuild(id: u64, object: &OpoObject, unit: f64) -> Result<Rebuilt, WallError> {
    let line = object
        .inputs
        .get(PATH)
        .filter(|line| line.len() == 2)
        .ok_or_else(|| WallError(format!("curtain wall {id} has no line")))?;
    let shapes = solids(line[0], line[1], &object.values, unit)?
        .into_iter()
        .map(Shape::Body)
        .collect();
    Ok(Rebuilt {
        object: id,
        key: format!("curtain wall {id}"),
        shapes: Some(shapes),
        placement: Some(PLACED_AS_IS),
        opo_type: None,
        plan: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use opo_model::Lod;

    #[test]
    fn the_stick_curtain_wall_builds_at_its_defaults() {
        let (library, object) = stick().expect("the stick curtain wall loads");
        let evaluated = object
            .evaluate(library, &Map::new(), &Map::new(), None)
            .expect("the stick evaluates at its defaults");
        let parts = evaluated.model(Lod::Medium).expect("the medium model");
        assert!(!parts.is_empty(), "the defaults give geometry");
    }

    #[test]
    fn a_straight_line_gives_a_stick_curtain_wall_with_geometry() {
        let evaluated = line(
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            2700.0,
            &Map::new(),
            1.0,
        )
        .expect("a 6 m line builds");
        let parts = evaluated.model(Lod::Medium).expect("the medium model");
        assert!(!parts.is_empty(), "a 6 m wall gives geometry");
    }
}
