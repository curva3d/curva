//! Tests of the IFC writers (moved from `lib.rs`, unchanged).

use super::*;

/// A 5 m wall with a 900 by 2100 door in it, as in the head-to-head test (decision 0031).
fn sample() -> Building {
    Building {
        name: "Test building".into(),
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

/// Every `#n` that appears in an entity's arguments is the number of an entity in the file.
fn references_resolve(text: &str) -> bool {
    let numbers = |s: &str| -> Vec<String> {
        s.split('#')
            .skip(1)
            .map(|rest| rest.chars().take_while(char::is_ascii_digit).collect())
            .collect()
    };
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with('#')).collect();
    let defined: Vec<String> = lines
        .iter()
        .map(|l| l[1..l.find('=').unwrap_or(1)].to_owned())
        .collect();
    lines.iter().all(|l| {
        let body = &l[l.find('=').unwrap_or(0)..];
        numbers(body).iter().all(|n| defined.contains(n))
    })
}

#[test]
fn a_wall_with_a_door_writes_every_entity_it_needs() {
    let text = reference_view(&sample());
    for entity in [
        "IFCPROJECT",
        "IFCSITE",
        "IFCBUILDING(",
        "IFCBUILDINGSTOREY",
        "IFCWALL(",
        "IFCOPENINGELEMENT",
        "IFCDOOR",
        "IFCRELVOIDSELEMENT",
        "IFCRELFILLSELEMENT",
        "IFCRELCONTAINEDINSPATIALSTRUCTURE",
        "IFCEXTRUDEDAREASOLID",
    ] {
        assert!(text.contains(entity), "missing {entity}");
    }
    assert!(text.contains("FILE_SCHEMA(('IFC4X3_ADD2'));"));
    assert!(text.contains("=IFCGEOMETRICREPRESENTATIONCONTEXT("));
}

#[test]
fn every_wall_and_door_has_its_type_and_a_relation_to_it() {
    let text = reference_view(&sample());
    assert_eq!(text.matches("=IFCWALLTYPE(").count(), 1);
    assert_eq!(text.matches("=IFCDOORTYPE(").count(), 1);
    // One relation for the wall, one for the door.
    assert_eq!(text.matches("=IFCRELDEFINESBYTYPE(").count(), 2);
    assert!(text.contains(",$,$,$,(#"), "a relation lists its objects");
    // The door type carries the door's operation.
    let door_type = text
        .lines()
        .find(|l| l.contains("=IFCDOORTYPE("))
        .expect("a door type");
    assert!(door_type.contains(".SINGLE_SWING_LEFT."), "{door_type}");
}

#[test]
fn every_reference_points_at_an_entity_in_the_file() {
    assert!(references_resolve(&reference_view(&sample())));
}

#[test]
fn a_wall_has_its_axis_line_and_its_body_in_their_own_contexts() {
    let text = reference_view(&sample());
    let line = |start: &str| {
        text.lines()
            .find(|l| l.contains(start))
            .unwrap_or_else(|| panic!("no {start}"))
    };
    let number = |l: &str| l[..l.find('=').expect("numbered")].to_owned();
    let axis_context = number(line("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis'"));
    let axis = line("'Axis','Curve2D'");
    assert!(axis.contains(&format!("({axis_context},")), "{axis}");
    // The line runs the wall's 5 m along its own x.
    let item = axis.rsplit_once("(#").expect("an item").1;
    let item = item.trim_end_matches("));");
    assert!(text.contains(&format!("#{item}=IFCPOLYLINE(")), "{axis}");
    assert!(text.contains("IFCCARTESIANPOINT((5000.,0.))"));
    let body_context = number(line("IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Body'"));
    for shape in text.lines().filter(|l| l.contains("'Body','SweptSolid'")) {
        assert!(shape.contains(&format!("({body_context},")), "{shape}");
    }
}

#[test]
fn the_door_is_as_wide_and_high_as_its_opening() {
    let text = reference_view(&sample());
    let door = text
        .lines()
        .find(|l| l.contains("=IFCDOOR("))
        .unwrap_or_default();
    assert!(door.contains(",2100.,900.,.DOOR.,"), "{door}");
}

#[test]
fn the_hinge_side_sets_the_door_operation_type() {
    let mut building = sample();
    building.walls[0].openings[0].hinge_left = false;
    let text = reference_view(&building);
    assert!(text.contains(".DOOR.,.SINGLE_SWING_RIGHT.,$"));
    assert!(!text.contains("SINGLE_SWING_LEFT"));
}

#[test]
fn the_storey_takes_its_own_name() {
    let mut building = sample();
    building.storey = "Level 1".into();
    let text = reference_view(&building);
    let storey = text
        .lines()
        .find(|l| l.contains("=IFCBUILDINGSTOREY("))
        .unwrap_or_default();
    assert!(storey.contains("'Level 1'"), "{storey}");
}

#[test]
fn global_ids_are_22_characters_and_start_low() {
    for n in 0..500 {
        let id = guid(n);
        assert_eq!(id.len(), 22);
        assert!(id.chars().next().is_some_and(|c| c <= '3'));
    }
    assert_ne!(guid(1), guid(2));
}

#[test]
fn a_zero_length_wall_still_writes() {
    let mut building = sample();
    building.walls[0].end = building.walls[0].start;
    let text = reference_view(&building);
    assert!(text.contains("=IFCWALL("));
}

/// The placement argument (the sixth) of the entity on the first line that starts with `kind`.
fn placement_of(text: &str, kind: &str) -> String {
    let line = text.lines().find(|l| l.contains(kind)).unwrap_or_default();
    line.split(',').nth(5).unwrap_or_default().to_owned()
}

#[test]
fn an_opening_is_placed_in_its_wall() {
    let text = reference_view(&sample());
    let wall_placement = placement_of(&text, "=IFCWALL(");
    let opening_placement = placement_of(&text, "=IFCOPENINGELEMENT(");
    let definition = |id: &str| {
        text.lines()
            .find(|l| l.starts_with(&format!("{id}=")))
            .unwrap_or_default()
    };
    assert!(
        definition(&wall_placement).contains("=IFCLOCALPLACEMENT($,")
            || definition(&wall_placement).contains("=IFCLOCALPLACEMENT(#")
    );
    assert!(
        definition(&opening_placement).contains(&format!("=IFCLOCALPLACEMENT({wall_placement},"))
    );
}

#[test]
fn a_footprint_wall_is_written_as_exact_curves_and_an_arc_as_rational() {
    // A straight edge, then a quarter-circle arc of radius 100 (rational, weights 1, √2/2, 1).
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let line = Nurbs {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 1.0],
        points: vec![[0.0, 0.0], [1000.0, 0.0]],
        weights: vec![1.0, 1.0],
    };
    let arc = Nurbs {
        degree: 2,
        knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        points: vec![[1000.0, 0.0], [1100.0, 100.0], [1000.0, 200.0]],
        weights: vec![1.0, s, 1.0],
    };
    let mut building = sample();
    building.walls[0].footprint = Some(Footprint {
        curves: vec![line, arc],
    });
    let text = reference_view(&building);
    assert!(text.contains("=IFCCOMPOSITECURVE("), "{text}");
    // The straight edge is a plain polyline; only the arc is a (rational) B-spline.
    assert!(text.contains("=IFCPOLYLINE("), "{text}");
    assert!(!text.contains("=IFCBSPLINECURVEWITHKNOTS("), "{text}");
    assert!(
        text.contains("=IFCRATIONALBSPLINECURVEWITHKNOTS("),
        "{text}"
    );
    assert!(text.contains("=IFCARBITRARYCLOSEDPROFILEDEF("), "{text}");
    assert!(references_resolve(&text), "a reference points nowhere");
}

#[test]
fn walls_of_one_type_share_one_wall_type_named_after_it() {
    let mut building = sample();
    let mut second = building.walls[0].clone();
    second.name = "Wall 2".into();
    second.start = [5000.0, 0.0];
    second.end = [5000.0, 3000.0];
    second.openings.clear();
    building.walls.push(second);
    let text = reference_view(&building);
    assert_eq!(text.matches("=IFCWALLTYPE(").count(), 1, "{text}");
    assert!(
        text.contains("=IFCWALLTYPE('") && text.contains(",'Wall',"),
        "{text}"
    );
    assert_eq!(text.matches("=IFCWALL(").count(), 2);
    // Each wall and the door is related to its type: two walls and one door.
    assert_eq!(text.matches("=IFCRELDEFINESBYTYPE(").count(), 3, "{text}");
}

#[test]
fn the_units_cover_length_area_volume_and_plane_angle() {
    let text = reference_view(&sample());
    assert_eq!(text.matches("=IFCSIUNIT(").count(), 4, "{text}");
    for unit in ["LENGTHUNIT", "AREAUNIT", "VOLUMEUNIT", "PLANEANGLEUNIT"] {
        assert!(text.contains(&format!(".{unit}.")), "{unit} missing");
    }
}

#[test]
fn the_header_takes_the_callers_time_and_claims_no_view() {
    let text = reference_view(&sample());
    assert!(
        text.contains("FILE_NAME('curva.ifc','2026-12-13T00:00:00'"),
        "{text}"
    );
    assert!(!text.contains("ReferenceView"), "{text}");
    let mut later = sample();
    later.time_stamp = "2027-01-01T00:00:00".into();
    assert!(reference_view(&later).contains("'2027-01-01T00:00:00'"));
}

#[test]
fn walls_and_doors_carry_is_external() {
    let text = reference_view(&sample());
    assert_eq!(text.matches("=IFCPROPERTYSET(").count(), 2);
    assert!(text.contains("'Pset_WallCommon'"));
    assert!(text.contains("'Pset_DoorCommon'"));
    assert!(text.contains("'IsExternal',$,IFCBOOLEAN(.T.),$"));
    assert_eq!(text.matches("=IFCRELDEFINESBYPROPERTIES(").count(), 2);
}

#[test]
fn an_unknown_external_flag_writes_no_property_set() {
    let mut building = sample();
    building.walls[0].is_external = None;
    let text = reference_view(&building);
    assert!(!text.contains("'IsExternal'"), "{text}");
    assert!(!text.contains("'Pset_WallCommon'"), "{text}");
    assert!(!text.contains("'Pset_DoorCommon'"), "{text}");
}

/// A wall whose body is faces (a mitred corner, say) is written as an IfcWall with a triangulated
/// face set for its body, and the file reads back with that body's volume: a box 2000 long, 230
/// thick and 2700 high, to the mm³.
#[test]
fn a_wall_with_faces_is_written_as_its_faces_and_reads_back_to_its_volume() {
    let points = vec![
        [0.0, -115.0, 0.0],
        [2000.0, -115.0, 0.0],
        [2000.0, 115.0, 0.0],
        [0.0, 115.0, 0.0],
        [0.0, -115.0, 2700.0],
        [2000.0, -115.0, 2700.0],
        [2000.0, 115.0, 2700.0],
        [0.0, 115.0, 2700.0],
    ];
    // Twelve triangles, each seen from outside as counter-clockwise.
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    let wall = Wall {
        name: "Wall 1".into(),
        type_name: "Wall".into(),
        start: [0.0, 0.0],
        end: [2000.0, 0.0],
        base: 0.0,
        height: 2700.0,
        thickness: 230.0,
        openings: Vec::new(),
        is_external: None,
        footprint: None,
        faces: Some(Faces { points, triangles }),
        layers: Vec::new(),
        load_bearing: None,
        layer_offset: None,
    };
    let building = Building {
        name: "House".into(),
        storey: "Ground floor".into(),
        walls: vec![wall],
        time_stamp: "2026-12-27T00:00:00".into(),
    };
    let text = reference_view(&building);
    let file = crate::read::read(&text).expect("reads back");
    assert_eq!(
        file.entities.iter().filter(|e| e.kind == "IFCWALL").count(),
        1
    );
    let face_set = file
        .entities
        .iter()
        .find(|e| e.kind == "IFCTRIANGULATEDFACESET")
        .expect("a face set");
    let by_id: std::collections::HashMap<u32, &crate::read::Entity> =
        file.entities.iter().map(|e| (e.id, e)).collect();
    let corners = by_id[&reference(&face_set.args[0])];
    let coords: Vec<[f64; 3]> = items(&corners.args[0])
        .iter()
        .map(|p| {
            let v: Vec<f64> = items(p).iter().map(number).collect();
            [v[0], v[1], v[2]]
        })
        .collect();
    let mut volume = 0.0;
    for tri in items(&face_set.args[3]) {
        let idx: Vec<usize> = items(tri).iter().map(|i| number(i) as usize - 1).collect();
        let (a, b, c) = (coords[idx[0]], coords[idx[1]], coords[idx[2]]);
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
            + a[2] * (b[0] * c[1] - b[1] * c[0]))
            / 6.0;
    }
    assert!((volume - 2000.0 * 230.0 * 2700.0).abs() < 1.0, "{volume}");
}

fn reference(v: &crate::read::Value) -> u32 {
    match v {
        crate::read::Value::Ref(id) => *id,
        other => panic!("not a reference: {other:?}"),
    }
}

fn items(v: &crate::read::Value) -> &[crate::read::Value] {
    match v {
        crate::read::Value::List(items) => items,
        other => panic!("not a list: {other:?}"),
    }
}

fn number(v: &crate::read::Value) -> f64 {
    match v {
        crate::read::Value::Real(x) => *x,
        crate::read::Value::Int(x) => *x as f64,
        other => panic!("not a number: {other:?}"),
    }
}
