//! Writes the older-file fixture with the 0.2.0 save code: two sheets, three details.
//! Run once in the v0.2.0 tree; the .curva and its expected layouts are kept in the repo.

use curva_document::layouts::{Detail, DetailLook, paper_size};
use curva_document::{Document, Shape};
use curva_kernel::Curve;

fn frame_on(doc: &mut Document, sheet: u64, at: f64) -> u64 {
    doc.set_space(Some(sheet));
    let line = Curve::line([at, 0.0, 0.0], [at + 100.0, 0.0, 0.0]).unwrap();
    let id = doc.add_shape(Shape::Curve(line));
    doc.set_space(None);
    id
}

#[test]
fn write_sheets_fixture() {
    let mut doc = Document::default();
    let ground = doc.add_layout("Ground floor".to_owned(), paper_size("A3").unwrap(), true);
    let section = doc.add_layout("Section".to_owned(), paper_size("A2").unwrap(), false);
    let f1 = frame_on(&mut doc, ground, 0.0);
    let f2 = frame_on(&mut doc, ground, 200.0);
    let f3 = frame_on(&mut doc, section, 0.0);
    doc.add_detail(
        ground,
        Detail {
            frame: f1,
            projection: "Top".to_owned(),
            target: [1.0, 2.0, 0.0],
            distance: 10.0,
            scale: Some(0.02),
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    doc.add_detail(
        ground,
        Detail {
            frame: f2,
            projection: "Perspective".to_owned(),
            target: [5.0, 5.0, 5.0],
            distance: 30.0,
            scale: None,
            display: "Ghosted".to_owned(),
            locked: true,
            hidden_layers: vec![3],
            look: DetailLook::new([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], Some(35.0)),
        },
    );
    doc.add_detail(
        section,
        Detail {
            frame: f3,
            projection: "Front".to_owned(),
            target: [0.0, 0.0, 2.0],
            distance: 7.0,
            scale: Some(0.01),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::create_dir_all(&dir).unwrap();
    doc.save(&dir.join("sheets-0.2.0.curva")).unwrap();
    std::fs::write(
        dir.join("sheets-0.2.0.expected.json"),
        serde_json::to_string_pretty(doc.layouts()).unwrap(),
    )
    .unwrap();
}
