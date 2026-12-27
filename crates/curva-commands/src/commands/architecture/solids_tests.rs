//! Tests for AddSolids, SubtractSolids and ExtractSolids on walls. Volumes are worked by hand and
//! checked in millimetres and in metres (spec `docs/specs/architecture-solids.md`).
//!
//! The wall is 4000 mm long, 300 mm thick (one layer of concrete block, centred on its line) and
//! 3000 mm high, so its volume is 3.60 m³ (3 600 000 000 mm³).
//! - A box cut from the middle, 1000 by 300 by 1000 mm, takes 0.30 m³: 3.30 m³ is left.
//! - A box added across the top, 500 by 300 by 500 mm, from z 2800 to 3300 mm, sticks out of the
//!   top for 300 mm: 500 × 300 × 300 mm = 0.045 m³ is added: 3.645 m³.

use crate::Processor;
use crate::commands::run;
use curva_architecture::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::Shape;
use curva_document::opo::OpoObject;
use curva_kernel::{Body, Similarity};

/// Sets a wall's layers: one concrete block layer, 300 mm thick, as the properties panel does.
fn one_layer_of_300(doc: &mut Document, wall: u64) {
    let mut layers = curva_architecture::settings::parameters(WALL_TYPE)
        .into_iter()
        .find(|p| p.name == "layers")
        .expect("the wall type has layers")
        .default;
    let template = layers[0].clone();
    let list = layers.as_array_mut().expect("a list of layers");
    list.clear();
    let mut layer = template;
    layer["material"] = "concrete_block".into();
    layer["thickness"] = 0.3.into();
    layer["function"] = "structure".into();
    layer["core"] = true.into();
    list.push(layer);
    doc.edit_opo(wall, |o: &mut OpoObject| {
        o.values.insert("layers".into(), layers.clone());
    });
}

/// Makes a 4000 mm wall from (0, y) to (4000, y), 3000 mm high, 300 mm thick on its line.
fn wall_at(doc: &mut Document, y: &str) -> u64 {
    let before: Vec<u64> = walls_of(doc);
    let (from, to) = (format!("0,{y}"), format!("4000,{y}"));
    run(
        doc,
        &["wall", "height", "3000", from.as_str(), to.as_str(), ""],
    );
    let wall = *walls_of(doc)
        .iter()
        .find(|id| !before.contains(id))
        .expect("a wall was made");
    doc.edit_opo(wall, |o: &mut OpoObject| {
        o.values
            .insert("location_line".into(), "wall_centre".into());
    });
    one_layer_of_300(doc, wall);
    wall
}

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

/// A wall's built volume in mm³: the sum of its solids.
fn volume(doc: &Document, wall: u64) -> f64 {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == wall)
        .and_then(|o| o.shape.as_instance())
        .map(|i| {
            doc.instance_shapes(&i)
                .iter()
                .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
                .sum()
        })
        .unwrap_or(0.0)
}

/// A solid box, lowest corner and size in mm, as a document object.
fn box_at(doc: &mut Document, lo: [f64; 3], size: [f64; 3]) -> u64 {
    doc.add_body(Body::cuboid(lo, size).unwrap())
}

fn cut_box(doc: &mut Document) -> u64 {
    box_at(doc, [500.0, -150.0, 1000.0], [1000.0, 300.0, 1000.0])
}

fn add_box(doc: &mut Document) -> u64 {
    box_at(doc, [1000.0, -150.0, 2800.0], [500.0, 300.0, 500.0])
}

/// Picks `wall`, then `solids`, with `command` running: the way a person runs it.
fn pick_and_run(doc: &mut Document, command: &str, wall: u64, solids: &[u64]) -> Processor {
    let mut processor = Processor::default();
    doc.select(&[wall]);
    processor.submit(doc, command);
    doc.select(solids);
    processor.submit(doc, "");
    processor
}

const WALL_MM3: f64 = 3.6e9;
const TOLERANCE: f64 = 1.0;

#[test]
fn a_cut_box_takes_0_30_cubic_metres_from_the_wall() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    assert!(
        (volume(&doc, wall) - WALL_MM3).abs() < TOLERANCE,
        "{}",
        volume(&doc, wall)
    );
    let cut = cut_box(&mut doc);
    let processor = pick_and_run(&mut doc, "subtractsolids", wall, &[cut]);
    assert!(!processor.is_running());
    // 3 600 000 000 − 300 000 000 = 3 300 000 000 mm³, which is 3.30 m³.
    assert!(
        (volume(&doc, wall) - 3.3e9).abs() < TOLERANCE,
        "{}",
        volume(&doc, wall)
    );
    assert!(
        !doc.state().objects.iter().any(|o| o.id == cut),
        "the cutter leaves the model"
    );
}

#[test]
fn an_added_box_adds_0_045_cubic_metres_to_the_wall() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let added = add_box(&mut doc);
    let processor = pick_and_run(&mut doc, "addsolids", wall, &[added]);
    assert!(!processor.is_running());
    // 3 600 000 000 + 45 000 000 mm³ (500 × 300 × 300 above the wall) = 3.645 m³.
    assert!(
        (volume(&doc, wall) - 3.645e9).abs() < TOLERANCE,
        "{}",
        volume(&doc, wall)
    );
}

#[test]
fn undo_returns_the_cut_and_the_cutter() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let cut = cut_box(&mut doc);
    pick_and_run(&mut doc, "subtractsolids", wall, &[cut]);
    assert!((volume(&doc, wall) - 3.3e9).abs() < TOLERANCE);
    assert!(doc.undo());
    assert!(
        (volume(&doc, wall) - WALL_MM3).abs() < TOLERANCE,
        "{}",
        volume(&doc, wall)
    );
    assert!(
        doc.state().objects.iter().any(|o| o.id == cut),
        "the cutter is back"
    );
}

#[test]
fn undo_returns_the_added_box_and_takes_it_back_from_the_wall() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let added = add_box(&mut doc);
    pick_and_run(&mut doc, "addsolids", wall, &[added]);
    assert!(doc.undo());
    assert!(
        (volume(&doc, wall) - WALL_MM3).abs() < TOLERANCE,
        "{}",
        volume(&doc, wall)
    );
    assert!(
        doc.state().objects.iter().any(|o| o.id == added),
        "the solid is back"
    );
}

#[test]
fn extract_gives_the_cut_box_back_where_it_was_after_the_wall_moves_and_mirrors() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let cut = cut_box(&mut doc);
    pick_and_run(&mut doc, "subtractsolids", wall, &[cut]);
    // The wall moves 500 mm along x, then mirrors across the plane x = 0. The cut box, which was
    // from x 500 to 1500, is then from x −2000 to −1000 mm, and its height and width are unchanged.
    doc.translate(&[wall], [500.0, 0.0, 0.0]);
    doc.transform(&[wall], &Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
    let mut processor = Processor::default();
    doc.select(&[wall]);
    processor.submit(&mut doc, "extractsolids");
    assert!(!processor.is_running());
    assert!(
        (volume(&doc, wall) - WALL_MM3).abs() < TOLERANCE,
        "the wall is whole again"
    );
    let extracted: Vec<&Body> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| o.shape.body())
        .filter(|b| {
            let (lo, hi) = b.bounds().unwrap();
            (b.volume().unwrap() - 3.0e8).abs() < TOLERANCE
                && (lo[0] + 2000.0).abs() < 1e-6
                && (hi[0] + 1000.0).abs() < 1e-6
        })
        .collect();
    assert_eq!(
        extracted.len(),
        1,
        "one extracted box of 0.30 m³ at x −2000 to −1000 mm"
    );
    let (lo, hi) = extracted[0].bounds().unwrap();
    assert!(
        (lo[2] - 1000.0).abs() < 1e-6 && (hi[2] - 2000.0).abs() < 1e-6,
        "{lo:?} {hi:?}"
    );
}

#[test]
fn a_solid_that_touches_no_picked_wall_refuses_the_pick_and_is_not_taken() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let far = box_at(&mut doc, [10_000.0, 0.0, 0.0], [1000.0, 300.0, 1000.0]);
    let objects_before = doc.state().objects.len();
    let processor = pick_and_run(&mut doc, "subtractsolids", wall, &[far]);
    assert!(
        (volume(&doc, wall) - WALL_MM3).abs() < TOLERANCE,
        "the wall is unchanged"
    );
    assert_eq!(
        doc.state().objects.len(),
        objects_before,
        "the solid stays in the model"
    );
    assert!(
        processor.log().iter().any(|line| line.contains("touch")),
        "the refusal gives a reason: {:?}",
        processor.log()
    );
}

#[test]
fn two_walls_and_one_solid_cut_only_the_wall_the_solid_touches() {
    let mut doc = Document::default();
    let near = wall_at(&mut doc, "0");
    let far = wall_at(&mut doc, "10000");
    let cut = cut_box(&mut doc);
    // Both walls are picked; the solid touches only the near one, so only that wall is cut.
    let mut processor = Processor::default();
    doc.select(&[near, far]);
    processor.submit(&mut doc, "subtractsolids");
    doc.select(&[cut]);
    processor.submit(&mut doc, "");
    assert!(!processor.is_running());
    assert!(
        (volume(&doc, near) - 3.3e9).abs() < TOLERANCE,
        "{}",
        volume(&doc, near)
    );
    assert!(
        (volume(&doc, far) - WALL_MM3).abs() < TOLERANCE,
        "{}",
        volume(&doc, far)
    );
}

#[test]
fn a_copy_of_a_wall_keeps_its_cut() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let cut = cut_box(&mut doc);
    pick_and_run(&mut doc, "subtractsolids", wall, &[cut]);
    let copy = doc.copy(&[wall], [10_000.0, 0.0, 0.0])[0];
    assert!(
        (volume(&doc, copy) - 3.3e9).abs() < TOLERANCE,
        "{}",
        volume(&doc, copy)
    );
    assert!(
        (volume(&doc, wall) - 3.3e9).abs() < TOLERANCE,
        "the original keeps its cut"
    );
}

#[test]
fn a_wall_with_solids_is_a_wall_of_the_same_type() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let cut = cut_box(&mut doc);
    pick_and_run(&mut doc, "subtractsolids", wall, &[cut]);
    let values = doc.opo_object(wall).expect("still an OPO wall");
    assert_eq!(values.opo_type, WALL_TYPE);
    assert_eq!(
        values.values.get("solids").and_then(|v| v.as_u64()),
        Some(1),
        "the solid count is kept as a value"
    );
    assert!(matches!(
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == wall)
            .map(|o| &o.shape),
        Some(Shape::Opo(_))
    ));
}

/// The layer an object is on.
fn layer_of(doc: &Document, id: u64) -> u64 {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .expect("the object is in the model")
        .layer
}

#[test]
fn a_locked_wall_refuses_an_add_and_is_named() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let added = add_box(&mut doc);
    doc.set_layer_locked(layer_of(&doc, wall), true);
    let processor = pick_and_run(&mut doc, "addsolids", wall, &[added]);
    assert!(
        (volume(&doc, wall) - WALL_MM3).abs() < TOLERANCE,
        "the locked wall is unchanged"
    );
    assert!(
        doc.state().objects.iter().any(|o| o.id == added),
        "the solid stays in the model"
    );
    assert!(
        processor
            .log()
            .iter()
            .any(|line| line.contains("locked") && line.contains(&wall.to_string())),
        "the refusal names the wall: {:?}",
        processor.log()
    );
}

#[test]
fn a_locked_solid_refuses_a_cut_and_is_named() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let cut = cut_box(&mut doc);
    let cutters = doc.add_layer("cutters".to_owned());
    doc.move_to_layer(&[cut], cutters);
    doc.set_layer_locked(cutters, true);
    let processor = pick_and_run(&mut doc, "subtractsolids", wall, &[cut]);
    assert!(
        (volume(&doc, wall) - WALL_MM3).abs() < TOLERANCE,
        "the wall is not cut"
    );
    assert!(
        doc.state().objects.iter().any(|o| o.id == cut),
        "the locked solid stays"
    );
    assert!(
        processor
            .log()
            .iter()
            .any(|line| line.contains("locked") && line.contains(&cut.to_string())),
        "the refusal names the solid: {:?}",
        processor.log()
    );
}

#[test]
fn a_locked_wall_refuses_extract_and_keeps_its_cut() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let cut = cut_box(&mut doc);
    pick_and_run(&mut doc, "subtractsolids", wall, &[cut]);
    let objects_before = doc.state().objects.len();
    doc.set_layer_locked(layer_of(&doc, wall), true);
    let mut processor = Processor::default();
    doc.select(&[wall]);
    processor.submit(&mut doc, "extractsolids");
    assert_eq!(
        doc.state().objects.len(),
        objects_before,
        "nothing is extracted"
    );
    assert!(
        (volume(&doc, wall) - 3.3e9).abs() < TOLERANCE,
        "the cut stays in the wall"
    );
}

#[test]
fn extract_takes_out_cuts_and_added_solids_but_leaves_interference_cuts_in_the_wall() {
    let mut doc = Document::default();
    let wall = wall_at(&mut doc, "0");
    let cut = Body::cuboid([500.0, -150.0, 1000.0], [1000.0, 300.0, 1000.0]).unwrap();
    let interference = Body::cuboid([2500.0, -150.0, 0.0], [500.0, 300.0, 500.0]).unwrap();
    doc.set_solids(
        wall,
        curva_document::Recipe::solids(vec![
            curva_document::LoftInput::Solid {
                role: curva_document::SolidRole::Cut,
                body: cut,
            },
            curva_document::LoftInput::Solid {
                role: curva_document::SolidRole::Interference,
                body: interference,
            },
        ]),
    );
    let objects_before = doc.state().objects.len();
    let mut processor = Processor::default();
    doc.select(&[wall]);
    processor.submit(&mut doc, "extractsolids");
    assert!(!processor.is_running());
    assert_eq!(
        doc.state().objects.len(),
        objects_before + 1,
        "only the cut comes out as a solid; the interference cut stays in the wall"
    );
    let kept: Vec<curva_document::SolidRole> = doc
        .recipe_of(wall)
        .expect("the wall keeps its solids record")
        .inputs()
        .iter()
        .filter_map(|input| match input {
            curva_document::LoftInput::Solid { role, .. } => Some(*role),
            _ => None,
        })
        .collect();
    assert_eq!(kept, vec![curva_document::SolidRole::Interference]);
}
