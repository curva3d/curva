//! IFClite reads Curva's IFC file back and measures it (decision 0031; the owner's decision of 7
//! December 2026: IFClite as a test-only cross-check). The wall with its opening and the door must
//! come out at the volumes they were written with. IFClite is not shipped.

use curva_ifc::{Building, Opening, Wall, reference_view};
use ifc_lite_core::{EntityDecoder, EntityScanner, build_entity_index};
use ifc_lite_geometry::{GeometryRouter, Mesh, propagate_voids_to_parts};
use rustc_hash::FxHashMap;

/// A 5 m wall, 230 thick and 2.7 m high, with a 900 by 2100 door opening and its door.
fn building() -> Building {
    Building {
        name: "Read-back".into(),
        storey: "Ground floor".into(),
        time_stamp: "2026-12-13T00:00:00".into(),
        walls: vec![Wall {
            name: "Wall".into(),
            type_name: "Wall".into(),
            start: [0.0, 0.0],
            end: [5000.0, 0.0],
            base: 0.0,
            height: 2700.0,
            thickness: 230.0,
            is_external: Some(true),
            footprint: None,
            faces: None,
            layers: Vec::new(),
            load_bearing: None,
            layer_offset: None,
            openings: vec![Opening {
                along: 2050.0,
                width: 900.0,
                sill: 0.0,
                height: 2100.0,
                door: Some("Door".into()),
                hinge_left: true,
                operation: None,
                window: None,
            }],
        }],
    }
}

/// The enclosed volume of a triangle mesh, in cubic metres (IFClite meshes in metres).
fn volume_m3(mesh: &Mesh) -> f64 {
    let point = |i: u32| {
        let b = i as usize * 3;
        [
            f64::from(mesh.positions[b]),
            f64::from(mesh.positions[b + 1]),
            f64::from(mesh.positions[b + 2]),
        ]
    };
    let six_volumes: f64 = mesh
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let (a, b, c) = (point(t[0]), point(t[1]), point(t[2]));
            a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum();
    (six_volumes / 6.0).abs()
}

#[test]
fn ifclite_measures_the_wall_with_its_opening_and_the_door() {
    let text = reference_view(&building());
    let index = build_entity_index(&text);
    let mut decoder = EntityDecoder::with_index(&text, index);
    let router = GeometryRouter::with_units(&text, &mut decoder);

    // The voids: each wall's openings, found by their IFCRELVOIDSELEMENT.
    let mut voids: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
    let (mut wall, mut door) = (None, None);
    let mut scanner = EntityScanner::new(&text);
    while let Some((id, kind, start, end)) = scanner.next_entity() {
        match kind {
            "IFCRELVOIDSELEMENT" => {
                let entity = decoder
                    .decode_at_with_id(id, start, end)
                    .expect("a void relation");
                if let (Some(host), Some(opening)) = (entity.get_ref(4), entity.get_ref(5)) {
                    voids.entry(host).or_default().push(opening);
                }
            }
            "IFCWALL" => wall = Some(id),
            "IFCDOOR" => door = Some(id),
            _ => {}
        }
    }
    let _ = propagate_voids_to_parts(&mut voids, &text, &mut decoder);

    let wall = decoder
        .decode_by_id(wall.expect("a wall"))
        .expect("the wall decodes");
    let wall_mesh = router
        .process_element_with_voids(&wall, &mut decoder, &voids)
        .expect("the wall meshes");
    let door = decoder
        .decode_by_id(door.expect("a door"))
        .expect("the door decodes");
    let door_mesh = router
        .process_element(&door, &mut decoder)
        .expect("the door meshes");

    // 5000 x 230 x 2700 less the cut 900 x 230 x 2100 (the opening is 250 thick, cut to the wall's 230).
    let wall_volume = volume_m3(&wall_mesh);
    let door_volume = volume_m3(&door_mesh);
    assert!((wall_volume - 2.6703).abs() < 1e-4, "wall {wall_volume} m3");
    assert!((door_volume - 0.0756).abs() < 1e-4, "door {door_volume} m3");
}

#[test]
fn ifclite_reads_the_storey_name_and_the_door_swing_as_written() {
    // IfcBuildingStorey: Name is attribute 2. IfcDoor: OperationType is attribute 11.
    for hinge_left in [true, false] {
        let mut building = building();
        building.storey = "Level 1".into();
        building.walls[0].openings[0].hinge_left = hinge_left;
        let text = reference_view(&building);
        let index = build_entity_index(&text);
        let mut decoder = EntityDecoder::with_index(&text, index);
        let (mut storey, mut swing) = (None, None);
        let mut scanner = EntityScanner::new(&text);
        while let Some((id, kind, start, end)) = scanner.next_entity() {
            match kind {
                "IFCBUILDINGSTOREY" => {
                    let entity = decoder.decode_at_with_id(id, start, end).expect("a storey");
                    storey = entity.get_string(2).map(str::to_owned);
                }
                "IFCDOOR" => {
                    let entity = decoder.decode_at_with_id(id, start, end).expect("a door");
                    swing = entity.get_enum(11).map(str::to_owned);
                }
                _ => {}
            }
        }
        assert_eq!(storey.as_deref(), Some("Level 1"));
        let want = if hinge_left {
            "SINGLE_SWING_LEFT"
        } else {
            "SINGLE_SWING_RIGHT"
        };
        assert_eq!(swing.as_deref(), Some(want), "hinge_left {hinge_left}");
    }
}
