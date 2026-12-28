//! Files saved by 0.2.0 and by 0.2.1 open in today's build, with the same layouts and details: the
//! same scale and camera for each. The numbers are those written beside each file
//! (`tests/fixtures/*-layouts.details.txt`), made by saving the same model at each version.

use curva_architecture::builder::rebuild;
use curva_document::Document;
use curva_document::layouts::Layout;

const FILES: [&[u8]; 2] = [
    include_bytes!("fixtures/v0.2.0-layouts.curva"),
    include_bytes!("fixtures/v0.2.1-layouts.curva"),
];

fn open(bytes: &[u8], name: &str) -> Document {
    let path =
        std::env::temp_dir().join(format!("curva-old-layouts-{}-{name}", std::process::id()));
    std::fs::write(&path, bytes).expect("written");
    let mut doc = Document::open(&path).expect("opens");
    let _ = std::fs::remove_file(&path);
    doc.set_opo_builder(Some(rebuild));
    doc.refresh_history();
    doc
}

fn layout<'a>(doc: &'a Document, name: &str) -> &'a Layout {
    doc.state()
        .layouts
        .iter()
        .find(|l| l.name == name)
        .expect("layout")
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn close3(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| close(a[i], b[i]))
}

#[test]
fn both_old_files_open_with_the_same_layouts_and_details() {
    for (i, bytes) in FILES.iter().enumerate() {
        let doc = open(bytes, &format!("{i}"));
        let plan = layout(&doc, "Plan");
        assert_eq!(plan.details.len(), 1, "file {i}: plan details");
        let d = &plan.details[0];
        assert_eq!(d.projection, "Top");
        assert_eq!(d.scale, Some(0.02), "file {i}: 1:50");
        assert!(
            close3(d.target, [2500.0, 2000.0, 0.0]),
            "file {i}: plan target {:?}",
            d.target
        );
        assert!(close(d.distance, 12000.0));
        assert!(d.locked, "file {i}: plan is locked");

        let sheet = layout(&doc, "Elevation");
        assert_eq!(sheet.details.len(), 2, "file {i}: elevation details");
        let front = &sheet.details[0];
        assert_eq!(front.projection, "Front");
        assert_eq!(front.scale, Some(0.01), "file {i}: 1:100");
        assert!(close3(front.target, [2500.0, 0.0, 1500.0]));
        assert!(!front.locked);

        let persp = &sheet.details[1];
        assert_eq!(persp.projection, "Perspective");
        assert_eq!(persp.scale, None, "file {i}: perspective has no scale");
        assert!(close3(persp.target, [2500.0, 2000.0, 1000.0]));
        let look = persp
            .look
            .unwrap_or_else(|| panic!("file {i}: camera kept"));
        assert!(
            close3(look.direction, [-2.0 / 3.0, 2.0 / 3.0, -1.0 / 3.0]),
            "file {i}: direction {:?}",
            look.direction
        );
        assert_eq!(look.lens, Some(50.0));
    }
}
