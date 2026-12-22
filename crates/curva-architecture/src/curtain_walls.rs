//! Curtain walls: OPO's stick curtain wall, built in (spec `docs/specs/curtain-walls.md`, step 1).
//!
//! The stick curtain wall refers to its mullion and panel objects by id, so the three objects are
//! written together under one cache folder, in the layout the references resolve in
//! (`library/objects/<name>/object.ifcx`), and the stick is loaded from there.

use crate::walls::{WallError, cached, failed, fingerprint};
use opo_engine::{Library, Object};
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

#[cfg(test)]
mod tests {
    use super::*;
    use opo_model::Lod;
    use serde_json::Map;

    #[test]
    fn the_stick_curtain_wall_builds_at_its_defaults() {
        let (library, object) = stick().expect("the stick curtain wall loads");
        let evaluated = object
            .evaluate(library, &Map::new(), &Map::new(), None)
            .expect("the stick evaluates at its defaults");
        let parts = evaluated.model(Lod::Medium).expect("the medium model");
        assert!(!parts.is_empty(), "the defaults give geometry");
    }
}
