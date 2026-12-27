//! Tests of the slab commands.

use crate::commands::run;
use curva_document::Document;
use curva_document::Unit;
use curva_document::opo::{BOUNDARY, OpoObject};

fn slabs(doc: &Document) -> Vec<OpoObject> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .cloned()
        .collect()
}

#[test]
fn corners_and_enter_make_a_slab() {
    let mut doc = Document::default();
    // The first Enter closes the outline; the command then waits for the next, until Enter.
    let processor = run(
        &mut doc,
        &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
    );
    assert!(processor.is_running());
    let processor = run(
        &mut doc,
        &["slab", "0,0", "6000,0", "6000,4000", "0,4000", "", ""],
    );
    assert!(!processor.is_running());
    let slabs = slabs(&doc);
    assert_eq!(slabs.len(), 1);
    assert_eq!(slabs[0].opo_type, "IfcSlab");
    assert_eq!(slabs[0].inputs["boundary"].len(), 4);
    assert!(slabs[0].values.is_empty(), "the type's own");
    assert!(slabs[0].built.is_some());
}

#[test]
fn the_reference_and_offset_are_kept_with_the_slab() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "slab",
            "reference",
            "bottom",
            "offset",
            "-200",
            "0,0",
            "6000,0",
            "6000,4000",
            "",
            "",
        ],
    );
    let slabs = slabs(&doc);
    assert_eq!(slabs[0].values["reference"], "bottom");
    assert_eq!(slabs[0].values["elevation_offset"], -0.2);
}

#[test]
fn each_enter_asks_for_the_next_slab_until_an_enter_with_no_corners_ends_it() {
    let mut doc = Document::default();
    let processor = run(
        &mut doc,
        &[
            "slab",
            "0,0",
            "6000,0",
            "6000,4000",
            "0,4000",
            "",
            "10000,0",
            "12000,0",
            "12000,2000",
            "10000,2000",
            "",
            "",
        ],
    );
    assert!(!processor.is_running());
    assert_eq!(slabs(&doc).len(), 2, "one slab for each outline");
}

#[test]
fn a_slab_keeps_the_offset_it_was_drawn_with_when_a_later_offset_is_typed() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "slab",
            "0,0",
            "6000,0",
            "6000,4000",
            "0,4000",
            "",
            "Offset",
            "300",
            "10000,0",
            "12000,0",
            "12000,2000",
            "10000,2000",
            "",
        ],
    );
    let made = slabs(&doc);
    assert_eq!(made.len(), 2);
    assert_ne!(made[0].values, made[1].values, "each keeps its own offset");
}

#[test]
fn two_curves_side_by_side_inside_one_are_both_its_holes() {
    let mut doc = Document::default();
    run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
    run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
    run(&mut doc, &["rectangle", "3000,1000", "4000,2000"]);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    let slabs = slabs(&doc);
    assert_eq!(slabs.len(), 1, "one slab with two holes");
    assert_eq!(slabs[0].inputs["hole 0"].len(), 4);
    assert_eq!(slabs[0].inputs["hole 1"].len(), 4);
}

#[test]
fn an_island_inside_a_hole_is_a_slab_of_its_own() {
    let mut doc = Document::default();
    run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
    run(&mut doc, &["rectangle", "1000,1000", "5000,3000"]);
    run(&mut doc, &["rectangle", "2000,2000", "3000,2500"]);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    let slabs = slabs(&doc);
    assert_eq!(
        slabs.len(),
        2,
        "the outer slab with its hole, and the island"
    );
    assert_eq!(
        slabs
            .iter()
            .filter(|s| s.inputs.contains_key("hole 0"))
            .count(),
        1
    );
}

#[test]
fn an_outline_that_crosses_itself_makes_no_slab_and_says_why() {
    let mut doc = Document::default();
    let processor = run(
        &mut doc,
        &["slab", "0,0", "6000,4000", "6000,0", "0,4000", ""],
    );
    assert!(slabs(&doc).is_empty());
    assert!(
        processor.log().iter().any(|l| l.contains("crosses itself")),
        "{:?}",
        processor.log()
    );
}

#[test]
fn overlapping_curves_make_no_slab_and_say_why() {
    let mut doc = Document::default();
    run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
    run(&mut doc, &["rectangle", "3000,1000", "9000,5000"]);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    assert!(slabs(&doc).is_empty());
    assert!(
        processor.log().iter().any(|l| l.contains("touch or cross")),
        "{:?}",
        processor.log()
    );
}

/// The area of a ring in plan, by the shoelace formula.
fn ring_area(ring: &[[f64; 3]]) -> f64 {
    let n = ring.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

/// The area of the slab drawn from an outline with one hole: the outline's area less the hole's.
fn outline_less_hole(unit: Unit, outer: [&str; 2], inner: [&str; 2]) -> f64 {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    run(&mut doc, &["rectangle", outer[0], outer[1]]);
    run(&mut doc, &["rectangle", inner[0], inner[1]]);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    let slabs = slabs(&doc);
    assert_eq!(slabs.len(), 1, "one slab with a hole");
    ring_area(&slabs[0].inputs[BOUNDARY]) - ring_area(&slabs[0].inputs["hole 0"])
}

#[test]
fn the_area_of_an_outline_less_its_hole_is_worked_out_by_hand_in_millimetres() {
    // 6000 x 4000 less 1000 x 1000 is 23 000 000 mm2.
    let area = outline_less_hole(
        Unit::Millimetres,
        ["0,0", "6000,4000"],
        ["1000,1000", "2000,2000"],
    );
    assert!((area - 23_000_000.0).abs() < 1e-3 * 23_000_000.0, "{area}");
}

#[test]
fn the_area_of_an_outline_less_its_hole_is_worked_out_by_hand_in_metres() {
    // 6 x 4 less 1 x 1 is 23 m2.
    let area = outline_less_hole(Unit::Metres, ["0,0", "6,4"], ["1,1", "2,2"]);
    assert!((area - 23.0).abs() < 1e-6 * 23.0, "{area}");
}

#[test]
fn a_hole_deleted_before_the_slab_is_drawn_leaves_a_slab_with_no_hole() {
    let mut doc = Document::default();
    run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
    run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
    let hole = doc.state().objects.last().unwrap().id;
    doc.remove(&[hole]);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    let slabs = slabs(&doc);
    assert_eq!(slabs.len(), 1);
    assert!(!slabs[0].inputs.contains_key("hole 0"));
}

#[test]
fn a_hole_deleted_after_the_slab_is_drawn_stays_in_the_slab() {
    let mut doc = Document::default();
    run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
    run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
    let hole = doc.state().objects.last().unwrap().id;
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    doc.remove(&[hole]);
    let slabs = slabs(&doc);
    assert_eq!(slabs.len(), 1);
    assert_eq!(slabs[0].inputs["hole 0"].len(), 4);
}

#[test]
fn a_slab_with_a_hole_moves_its_hole_with_its_level() {
    let mut doc = Document::default();
    let first = doc.add_level("First floor", 0.0).unwrap();
    let outline = vec![
        [0.0, 0.0, 0.0],
        [6000.0, 0.0, 0.0],
        [6000.0, 4000.0, 0.0],
        [0.0, 4000.0, 0.0],
    ];
    let hole = vec![
        [1000.0, 1000.0, 0.0],
        [2000.0, 1000.0, 0.0],
        [2000.0, 2000.0, 0.0],
        [1000.0, 2000.0, 0.0],
    ];
    let id = doc.add_opo(
        OpoObject::new(curva_architecture::slabs::SLAB_TYPE)
            .with_input(BOUNDARY, outline)
            .with_input("hole 0", hole),
    );
    assert!(doc.put_on_level(id, Some(first)));
    assert!(doc.set_level_elevation(first, 1000.0));
    let slab = doc.opo_object(id).unwrap();
    assert_eq!(slab.inputs[BOUNDARY][0][2], 1000.0);
    assert_eq!(slab.inputs["hole 0"][0][2], 1000.0);
}

#[test]
fn undo_takes_back_a_slab() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
    );
    assert_eq!(slabs(&doc).len(), 1);
    assert!(doc.undo());
    assert!(slabs(&doc).is_empty());
}

#[test]
fn ten_disjoint_outlines_make_ten_slabs_at_once() {
    let mut doc = Document::default();
    for i in 0..10 {
        let x = f64::from(i) * 10000.0;
        run(
            &mut doc,
            &[
                "rectangle",
                &format!("{x},0"),
                &format!("{},4000", x + 6000.0),
            ],
        );
    }
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    assert_eq!(slabs(&doc).len(), 10);
}

#[test]
fn a_copied_slab_takes_its_hole_with_it() {
    let mut doc = Document::default();
    let outline = vec![
        [0.0, 0.0, 0.0],
        [6000.0, 0.0, 0.0],
        [6000.0, 4000.0, 0.0],
        [0.0, 4000.0, 0.0],
    ];
    let hole = vec![
        [1000.0, 1000.0, 0.0],
        [2000.0, 1000.0, 0.0],
        [2000.0, 2000.0, 0.0],
        [1000.0, 2000.0, 0.0],
    ];
    let id = doc.add_opo(
        OpoObject::new(curva_architecture::slabs::SLAB_TYPE)
            .with_input(BOUNDARY, outline)
            .with_input("hole 0", hole),
    );
    let copies = doc.copy(&[id], [5000.0, 0.0, 0.0]);
    assert_eq!(copies.len(), 1);
    let copy = doc.opo_object(copies[0]).unwrap();
    assert_eq!(copy.inputs[BOUNDARY][0][0], 5000.0);
    assert_eq!(copy.inputs["hole 0"][0][0], 6000.0);
}

#[test]
fn a_curve_inside_another_is_its_hole() {
    let mut doc = Document::default();
    run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
    run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "slab");
    processor.submit(&mut doc, "curves");
    doc.select(&ids);
    processor.submit(&mut doc, "");
    let slabs = slabs(&doc);
    assert_eq!(slabs.len(), 1, "one slab with a hole");
    assert_eq!(slabs[0].inputs["hole 0"].len(), 4);
    assert!(slabs[0].built.is_some());
}

#[test]
fn a_slab_is_drawn_on_the_current_level_and_moves_with_it() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground floor", 0.0).expect("a level");
    let first = doc.add_level("First floor", 3000.0).expect("a level");
    doc.set_current_level(first);
    run(&mut doc, &["slab", "0,0", "6000,0", "6000,4000", "", ""]);
    let slab = slabs(&doc).remove(0);
    assert_eq!(slab.level.map(|l| l.id), Some(first));
    assert_eq!(slab.inputs["boundary"][0][2], 3000.0);
    doc.set_level_elevation(first, 3500.0);
    assert_eq!(slabs(&doc)[0].inputs["boundary"][2][2], 3500.0);
    let id = doc.state().objects.last().expect("the slab").id;
    assert!(doc.put_on_level(id, Some(ground)));
    assert_eq!(slabs(&doc)[0].inputs["boundary"][1][2], 0.0);
    assert!(!slabs(&doc)[0].values.contains_key("elevation_offset"));
}

#[test]
fn the_preview_shows_the_slab_before_it_is_made() {
    let mut doc = Document::default();
    let mut processor = crate::Processor::default();
    for typed in ["slab", "0,0", "6000,0"] {
        processor.submit(&mut doc, typed);
    }
    let shown = processor.preview(&doc, Some([6000.0, 4000.0, 0.0]), "");
    assert!(!shown.is_empty());
    assert!(
        doc.state().objects.is_empty(),
        "the preview changed the model"
    );
}
