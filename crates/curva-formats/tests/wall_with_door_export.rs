//! A wall with a door, exported to a mesh file and read back: the opening is cut and every
//! solid sits where the model has it, in the model's unit (mm).

use curva_architecture::builder::rebuild;
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::walls::{WALL_TYPE, WallSettings};
use curva_document::opo::{Host, OpoObject, PATH};
use curva_document::{Document, Shape, Unit};
use curva_meshfiles::format::{MeshFormat, export_mesh_file, import_mesh_file};

#[test]
fn a_wall_with_a_door_exports_with_its_opening_in_place() {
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

    let dir = std::env::temp_dir().join(format!("curva-wall-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wall.stl");
    let summary = export_mesh_file(&doc, None, &path, MeshFormat::Stl).unwrap();
    assert!(!summary.contains("left out"), "{summary}");

    let mut back = Document::default();
    import_mesh_file(&mut back, &path, MeshFormat::Stl).unwrap();
    let meshes: Vec<_> = back
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Mesh(m) => Some(m),
            _ => None,
        })
        .collect();
    assert!(!meshes.is_empty());
    let volume: f64 = meshes.iter().filter_map(|m| m.volume()).sum();
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for m in &meshes {
        for v in m.vertices() {
            for k in 0..3 {
                lo[k] = lo[k].min(v[k]);
                hi[k] = hi[k].max(v[k]);
            }
        }
    }
    // The frame and leaf of the door add a little over the plain wall-less-opening volume.
    // A 5 m wall, 230 mm thick, 3000 high, less a 900 x 2100 door opening through it.
    let expected = 5000.0 * 230.0 * 3000.0 - 900.0 * 2100.0 * 230.0;
    assert!(
        (volume - expected).abs() < 0.05 * expected,
        "{volume} vs {expected}"
    );
    assert!(lo[0] < 1.0 && hi[0] > 4999.0, "{lo:?} {hi:?}");
    assert!(lo[1] < -114.0 && hi[1] > 114.0, "{lo:?} {hi:?}");
    assert!(lo[2] > -2.0 && hi[2] < 3001.0, "{lo:?} {hi:?}");
    std::fs::remove_dir_all(&dir).ok();
}
