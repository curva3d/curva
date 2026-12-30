//! A wall with a door, written to STEP: the wall and the door are both written, with no
//! "left out" note, and each is a solid in the file.

use curva_architecture::builder::rebuild;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::walls::{WALL_TYPE, WallSettings};
use curva_document::opo::{Host, OpoObject, PATH};
use curva_document::{Document, Unit};

#[test]
fn a_wall_with_a_door_is_written_to_step_with_both_solids() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(rebuild));
    let mut wall =
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
    wall.values = WallSettings::default().values();
    let wall = doc.add_opo(wall);
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host {
        wall,
        ..Host::new(0, 2500.0)
    }));
    doc.refresh_history();

    let dir = std::env::temp_dir().join(format!("curva-wall-step-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wall.stp");
    let export = curva_step::format().export.expect("STEP exports");
    let done = export(&doc, None, &path, "wall.stp").unwrap();
    let summary = done.args.last().cloned().unwrap_or_default();
    assert!(!summary.contains("left out"), "{summary}");
    let text = std::fs::read_to_string(&path).unwrap();
    // The wall, and the door's frame and leaf, each a solid of their own.
    assert!(
        text.matches("MANIFOLD_SOLID_BREP(").count() >= 2,
        "{summary}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
