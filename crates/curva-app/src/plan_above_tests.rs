//! Tests of what a plan shows above its cut, made through the document as the commands make it.

use curva_document::Document;
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::Point;

/// A 6 m by 4 m outline at `z`, in millimetres.
fn outline(z: f64) -> Vec<Point> {
    vec![
        [0.0, 0.0, z],
        [6000.0, 0.0, z],
        [6000.0, 4000.0, z],
        [0.0, 4000.0, z],
    ]
}

/// A document with a ground floor and a level 3 m up, the upper one current.
fn two_storeys() -> (Document, u64) {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(curva_architecture::builder::rebuild));
    doc.add_level("Ground floor", 0.0);
    let upper = doc.add_level("Level 2", 3000.0).unwrap_or_default();
    doc.set_current_level(upper);
    (doc, upper)
}

/// A slab on the level above the cut shows its outline, lifted to that level.
#[test]
fn a_slab_on_the_level_above_the_cut_shows_its_outline() {
    let (mut doc, upper) = two_storeys();
    // Made on its level, as the slab command makes one: the outline is at the level's elevation.
    let slab = doc.add_opo(OpoObject::new("IfcSlab").with_input(BOUNDARY, outline(3000.0)));
    doc.put_on_level(slab, Some(upper));
    doc.refresh_history();
    assert!(
        doc.opo_object(slab).and_then(|o| o.built).is_some(),
        "the slab builds"
    );
    let lines = curva_viewport::print::overhead_polylines(doc.state(), &[], 1200.0);
    assert!(lines.len() >= 4, "its four edges show: {lines:?}");
    assert!(
        lines
            .iter()
            .flatten()
            .all(|p| (2710.0 - 1e-6..=3000.0 + 1e-6).contains(&p[2])),
        "the slab's layers sit under level 2's top, 290 mm down: {lines:?}"
    );
}

/// A slab on the ground floor is below the cut, so nothing shows for it.
#[test]
fn a_slab_on_the_ground_floor_shows_nothing_above_the_cut() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(curva_architecture::builder::rebuild));
    doc.add_level("Ground floor", 0.0);
    let _ = doc.add_opo(OpoObject::new("IfcSlab").with_input(BOUNDARY, outline(0.0)));
    doc.refresh_history();
    assert!(curva_viewport::print::overhead_polylines(doc.state(), &[], 1200.0).is_empty());
}

/// On one plan, the slab above the cut is left to the plan's own dashed lines, and the floor slab
/// of the level below stays drawn as it is.
#[test]
fn a_floor_slab_stays_drawn_and_a_slab_above_the_cut_is_left_to_the_overhead_lines() {
    let (mut doc, upper) = two_storeys();
    let floor = doc.add_opo(OpoObject::new("IfcSlab").with_input(BOUNDARY, outline(0.0)));
    let above = doc.add_opo(OpoObject::new("IfcSlab").with_input(BOUNDARY, outline(3000.0)));
    doc.put_on_level(above, Some(upper));
    doc.refresh_history();
    let left = curva_viewport::print::above_cut_objects(doc.state(), 1200.0);
    assert!(left.contains(&above), "the slab above the cut is left out of the solid edges");
    assert!(!left.contains(&floor), "the floor slab stays drawn");
}
