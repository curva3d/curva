//! A `.3dm` save that cannot finish leaves no half-written copy beside the model.

use curva_document::{Document, Shape};
use curva_kernel::Body;

#[test]
fn a_failed_3dm_save_leaves_no_partial_copy_beside_the_model() {
    let folder = std::env::temp_dir().join(format!("curva-partial-{}", std::process::id()));
    let path = folder.join("model.3dm");
    // A folder where the file should be: the copy cannot replace it.
    std::fs::create_dir_all(&path).unwrap();
    let mut doc = Document::default();
    doc.add_shape(Shape::Body(
        Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap(),
    ));
    let failed = curva_3dm::format::write_file(&doc, None, &path).is_err();
    let left = folder.join("model.3dm.partial").exists();
    std::fs::remove_dir_all(&folder).ok();
    assert!(failed, "the save to a folder fails");
    assert!(!left, "the half-written copy was left behind");
}
