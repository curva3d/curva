//! Curtain walls: OPO's stick curtain wall, built in (spec `docs/specs/curtain-walls.md`, step 1).
//!
//! The stick curtain wall refers to its mullion and panel objects by id, so the three objects are
//! written together under one cache folder, in the layout the references resolve in
//! (`library/objects/<name>/object.ifcx`), and the stick is loaded from there.

use crate::convert::MM;
use crate::walls::{WallError, cached, failed, fingerprint};
use curva_kernel::Point;
use opo_engine::{Evaluated, Library, Object};
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// The stick curtain wall's object id, as its folder is named.
pub const STICK: &str = "curtain-wall-stick";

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
