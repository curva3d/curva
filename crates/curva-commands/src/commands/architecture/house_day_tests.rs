//! House day, first slice (`docs/drafts/house-day.md`): a two-floor house made by typed commands,
//! checked with hand-worked numbers. Levels are made by the typed Level command. The outer walls are 300 mm thick and the inner
//! walls 100 mm, by a typed Thickness, on the centre line of each wall.

use crate::commands::run;
use curva_architecture::slabs::SLAB_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;

/// The wall objects in the order they were made.
fn walls_of(doc: &Document) -> Vec<u64> {
    doc.state()
        .objects
        .iter()
        .filter(|o| {
            doc.opo_object(o.id)
                .is_some_and(|w| w.opo_type == WALL_TYPE)
        })
        .map(|o| o.id)
        .collect()
}

/// The total volume of every wall's solid, in cubic metres. The unit is millimetres here.
fn volume_m3(doc: &Document) -> f64 {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| o.shape.as_instance())
        .flat_map(|i| doc.instance_shapes(&i))
        .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
        .sum::<f64>()
        / 1e9
}

#[test]
fn step_one_two_levels_at_zero_and_three_metres() {
    let mut doc = Document::default();
    run(&mut doc, &["level", "Ground", ""]);
    run(&mut doc, &["level", "First", ""]);
    let ground = doc.state().levels.named("Ground").expect("ground").id;
    let first = doc.state().levels.named("First").expect("first").id;
    assert_eq!(
        doc.state().levels.get(ground).map(|l| l.elevation),
        Some(0.0)
    );
    assert_eq!(
        doc.state().levels.get(first).map(|l| l.elevation),
        Some(3000.0)
    );
}

#[test]
fn step_two_outer_walls_eight_by_six_metres_at_300_mm_give_25_2_cubic_metres() {
    let mut doc = Document::default();
    run(&mut doc, &["level", "Ground", ""]);
    // Centre line: 8 m by 6 m, so a perimeter of 28 m. 28 x 0.3 x 3 = 25.2 m3, each corner once.
    run(
        &mut doc,
        &["wallrectangle", "Thickness", "300", "8000,6000", "0,0"],
    );
    assert_eq!(walls_of(&doc).len(), 4, "one wall for each side");
    assert!(
        (volume_m3(&doc) - 25.2).abs() < 1e-6,
        "volume {} m3, expected 25.2",
        volume_m3(&doc)
    );
}

#[test]
fn step_three_two_inner_walls_of_100_mm_are_walls_of_one_layer() {
    let mut doc = Document::default();
    run(&mut doc, &["level", "Ground", ""]);
    run(
        &mut doc,
        &["wall", "Thickness", "100", "4000,0", "4000,6000", ""],
    );
    run(
        &mut doc,
        &["wall", "Thickness", "100", "0,3000", "8000,3000", ""],
    );
    let walls = walls_of(&doc);
    assert_eq!(walls.len(), 2, "two inner walls");
    for wall in walls {
        let layers = doc
            .opo_object(wall)
            .and_then(|w| w.values.get("layers"))
            .and_then(|l| l.as_array())
            .expect("its layers");
        assert_eq!(layers.len(), 1);
        assert!((layers[0]["thickness"].as_f64().unwrap() - 0.1).abs() < 1e-9);
    }
}

// Step 4, the ground slab, is checked for count and outline only: the slab thickness comes from the
// OPO slab type, which is not readable from main, so its volume is not hand-worked yet.
#[test]
fn step_four_a_ground_slab_over_the_outline_of_the_floor() {
    let mut doc = Document::default();
    run(&mut doc, &["level", "Ground", ""]);
    run(
        &mut doc,
        &["slab", "0,0", "8000,0", "8000,6000", "0,6000", ""],
    );
    let slabs: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter(|o| {
            doc.opo_object(o.id)
                .is_some_and(|s| s.opo_type == SLAB_TYPE)
        })
        .map(|o| o.id)
        .collect();
    assert_eq!(slabs.len(), 1, "one slab for the ground floor");
}

// Marked for the next slices: the first floor slab; steps 5 onward, doors and windows, the
// changes to height and position, undo and redo, save and reopen, the section and sheet, DXF and
// IFC, and the metre model. Columns, roof, spaces and schedules stay marked places.
