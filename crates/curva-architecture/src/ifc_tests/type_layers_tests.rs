use super::*;
use crate::wall_types::wall_type_values;
use crate::walls::WallSettings;

fn one_wall(name: &str) -> Wall {
    let values = wall_type_values(name).expect("a type");
    let runs = [(
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        WallSettings::default(),
        values,
    )];
    building(
        "House",
        "Ground floor",
        "2026-12-14T00:00:00",
        &runs,
        &[],
        Detail::default(),
    )
    .expect("the wall builds")
    .walls
    .remove(0)
}

#[test]
fn a_concrete_wall_is_load_bearing_with_its_layer_centred_on_the_line() {
    let wall = one_wall("Concrete 200");
    assert_eq!(wall.load_bearing, Some(true));
    assert_eq!(
        wall.is_external, None,
        "the type does not say, so nothing is written"
    );
    assert_eq!(
        wall.layers,
        [Layer {
            material: "reinforced_concrete".into(),
            thickness: 200.0
        }]
    );
    assert_eq!(wall.layer_offset, Some(100.0));
}

#[test]
fn an_external_wall_gives_its_flags_and_its_layers_in_the_types_order() {
    let wall = one_wall("External cavity wall, brick / insulation / block");
    assert_eq!(wall.is_external, Some(true));
    assert_eq!(wall.load_bearing, Some(true));
    let materials: Vec<&str> = wall.layers.iter().map(|l| l.material.as_str()).collect();
    assert_eq!(
        materials,
        ["brick_masonry", "mineral_wool", "concrete_block", "plaster"],
        "the type's order: front to back, as OPO keeps it"
    );
    assert!((wall.layers[0].thickness - 102.5).abs() < 1e-6);
}

/// The distance from the path to the front face: the path's place in the layers, by its
/// location line. The external type's core is its concrete (after 130 mm of finish and
/// insulation, 200 mm thick).
#[test]
fn the_layers_are_placed_by_the_location_line() {
    let offset = |line: &str| {
        let mut values =
            wall_type_values("External, concrete 200 + 120 insulation and render").expect("a type");
        values.insert("location_line".into(), serde_json::json!(line));
        let runs = [(
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            WallSettings::default(),
            values,
        )];
        building(
            "House",
            "Ground floor",
            "2026-12-14T00:00:00",
            &runs,
            &[],
            Detail::default(),
        )
        .expect("the wall builds")
        .walls[0]
            .layer_offset
    };
    let total = 345.0;
    assert!((offset("wall_centre").expect("an offset") - total / 2.0).abs() < 1e-6);
    assert!((offset("finish_left").expect("an offset") - 0.0).abs() < 1e-6);
    assert!((offset("finish_right").expect("an offset") - total).abs() < 1e-6);
    assert!((offset("core_left").expect("an offset") - 130.0).abs() < 1e-6);
    assert!((offset("core_centre").expect("an offset") - 230.0).abs() < 1e-6);
    assert!((offset("core_right").expect("an offset") - 330.0).abs() < 1e-6);
    // An unknown location line is refused, not read as no offset.
    let mut values =
        wall_type_values("External, concrete 200 + 120 insulation and render").expect("a type");
    values.insert("location_line".into(), serde_json::json!("some_other_line"));
    let runs = [(
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        WallSettings::default(),
        values,
    )];
    assert!(
        building(
            "House",
            "Ground floor",
            "2026-12-14T00:00:00",
            &runs,
            &[],
            Detail::default(),
        )
        .is_err()
    );
}
