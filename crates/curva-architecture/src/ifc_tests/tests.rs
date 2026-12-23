use super::*;
use crate::doors::DOOR_TYPE;
use crate::walls::WallSettings;
use geo::{Area, BooleanOps, Coord, LineString, Polygon};

/// Each wall names its library type when it has that type's layers, the default wall type
/// when it has no layers, and its own type when its layers were changed by hand. The file
/// carries those names.
#[test]
fn each_wall_names_its_library_type_or_its_own() {
    let concrete = crate::wall_types::wall_type_values("Concrete 200").expect("a type");
    let mut changed = concrete.clone();
    let mut layers = changed["layers"].as_array().expect("layers").clone();
    layers[0]["thickness"] = serde_json::json!(0.4);
    changed.insert("layers".into(), Value::Array(layers));
    let runs = [
        (
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
            settings(),
            concrete,
        ),
        (
            vec![[0.0, 3000.0, 0.0], [5000.0, 3000.0, 0.0]],
            settings(),
            Map::new(),
        ),
        (
            vec![[0.0, 6000.0, 0.0], [5000.0, 6000.0, 0.0]],
            settings(),
            changed,
        ),
    ];
    let built = building(
        "House",
        "Ground floor",
        "2026-12-14T00:00:00",
        &runs,
        &[],
        Detail::default(),
    )
    .expect("the walls build");
    let names: Vec<&str> = built.walls.iter().map(|w| w.type_name.as_str()).collect();
    assert_eq!(names, ["Concrete 200", "Wall", "Wall (custom 1)"]);
    let text = curva_ifc::reference_view(&built);
    assert_eq!(text.matches("=IFCWALLTYPE(").count(), 3, "{text}");
    for name in ["'Concrete 200'", "'Wall'", "'Wall (custom 1)'"] {
        assert!(text.contains(name), "{name} missing:\n{text}");
    }
}

fn settings() -> WallSettings {
    WallSettings {
        height: 2700.0,
        ..WallSettings::default()
    }
}

/// A wall with a door, lifted by `base_offset` (metres), exported as a building.
fn lifted_building(lift: Option<f64>) -> Building {
    let mut values = Map::new();
    if let Some(lift) = lift {
        values.insert("base_offset".into(), serde_json::json!(lift));
    }
    let runs = [(
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        settings(),
        values,
    )];
    let doors = [DoorPlacement {
        wall: 0,
        at: 2000.0,
        hinge_flipped: false,
        swing_flipped: false,
        size: DoorSize::default(),
    }];
    building(
        "House",
        "Ground floor",
        "2026-12-14T00:00:00",
        &runs,
        &doors,
        Detail::default(),
    )
    .expect("the wall builds")
}

#[test]
fn a_base_offset_places_the_ifc_wall_and_its_opening_with_it() {
    let flat = lifted_building(None);
    let raised = lifted_building(Some(0.5));
    let (f, r) = (&flat.walls[0], &raised.walls[0]);
    let (fo, ro) = (&f.openings[0], &r.openings[0]);
    // The wall stands 500 mm higher, its height is the same, and the opening stays at the same
    // sill above it: the door moves with the wall.
    assert!(
        (r.base - f.base - 500.0).abs() < 1e-6,
        "base {} vs {}",
        r.base,
        f.base
    );
    assert!((r.height - f.height).abs() < 1e-6);
    assert!(
        (ro.sill - fo.sill).abs() < 1e-6,
        "sill {} vs {}",
        ro.sill,
        fo.sill
    );
}

/// The house: an L corner, a wall meeting the first at a T, and one door in the first wall, at
/// A wall whose own stored layers are thicker than its settings give is written as the
/// builder builds it on screen: the layers win, as in the builder.
#[test]
fn a_wall_with_its_own_layers_is_exported_as_it_is_built() {
    let mut values = Map::new();
    values.insert(
        "layers".into(),
        serde_json::json!([
            {"material": "concrete_block", "thickness": 0.3, "function": "structure", "core": true}
        ]),
    );
    let run = walls::run_of(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], &values);
    let runs = std::slice::from_ref(&run);
    let on_screen = walls::build_runs(runs, &[], Detail::default()).expect("built");
    let (lo, hi) = on_screen.solids[0].bounds().expect("bounds");
    let exported = building(
        "Curva model",
        "Ground floor",
        "t",
        runs,
        &[],
        Detail::default(),
    )
    .expect("building");
    let wall = &exported.walls[0];
    assert!(
        (wall.thickness - (hi[1] - lo[1])).abs() < 1e-6,
        "exported {} mm, on screen {} mm",
        wall.thickness,
        hi[1] - lo[1]
    );
    assert!(
        ((hi[0] - lo[0]) - (wall.end[0] - wall.start[0]).abs()).abs() < 1.0,
        "exported length differs from the wall on screen"
    );
}

/// 1 m from its start.
fn house() -> Building {
    let runs = vec![
        (
            vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]],
            settings(),
            Map::new(),
        ),
        (
            vec![[2500.0, 0.0, 0.0], [2500.0, 3000.0, 0.0]],
            settings(),
            Map::new(),
        ),
    ];
    let doors = [DoorPlacement {
        wall: 0,
        at: 1000.0,
        hinge_flipped: false,
        swing_flipped: false,
        size: DoorSize::default(),
    }];
    building(
        "House",
        "Ground floor",
        "2026-12-13T00:00:00",
        &runs,
        &doors,
        Detail::default(),
    )
    .expect("the house builds")
}

/// A wall's plan outline in millimetres, from its footprint's control points (exact for the
/// straight walls of this house).
fn plan(wall: &Wall) -> Polygon<f64> {
    let footprint = wall.footprint.as_ref().expect("a footprint");
    let (dx, dy) = (wall.end[0] - wall.start[0], wall.end[1] - wall.start[1]);
    let len = dx.hypot(dy);
    let (u, v) = ([dx / len, dy / len], [-dy / len, dx / len]);
    let points: Vec<Coord<f64>> = footprint
        .curves
        .iter()
        .flat_map(|c| c.points.iter())
        .map(|p| Coord {
            x: wall.start[0] + p[0] * u[0] + p[1] * v[0],
            y: wall.start[1] + p[0] * u[1] + p[1] * v[1],
        })
        .collect();
    Polygon::new(LineString::from(points), vec![])
}

#[test]
fn walls_meet_at_the_corner_and_the_t_without_overlapping() {
    let plans: Vec<Polygon<f64>> = house().walls.iter().map(plan).collect();
    assert_eq!(plans.len(), 3);
    for i in 0..plans.len() {
        for j in i + 1..plans.len() {
            let overlap = plans[i].intersection(&plans[j]).unsigned_area();
            assert!(overlap < 1.0, "walls {i} and {j} overlap by {overlap} mm²");
        }
    }
}

#[test]
fn the_house_writes_three_walls_and_one_door_in_one_opening() {
    let text = curva_ifc::reference_view(&house());
    assert_eq!(text.matches("=IFCWALL(").count(), 3);
    assert_eq!(text.matches("=IFCDOOR(").count(), 1);
    assert_eq!(text.matches("=IFCOPENINGELEMENT(").count(), 1);
    assert_eq!(text.matches("=IFCRELVOIDSELEMENT(").count(), 1);
    assert_eq!(text.matches("=IFCRELFILLSELEMENT(").count(), 1);
    // The house's outlines are straight: each wall's outline is one closed polyline of its
    // corners with the first repeated, and no composite curve is written for it.
    assert!(!text.contains("=IFCCOMPOSITECURVE("), "{text}");
    let loops = closed_polylines(&text);
    assert_eq!(loops.len(), 3, "{loops:?}");
    for points in &loops {
        assert!(points.len() >= 5, "{points:?}");
        assert_eq!(points.first(), points.last(), "{points:?}");
    }
}

/// The closed polylines in a file (each with at least five points, its first repeated last):
/// the points they list, as coordinates.
fn closed_polylines(text: &str) -> Vec<Vec<[f64; 2]>> {
    let mut points = std::collections::HashMap::new();
    for line in text.lines() {
        let Some((id, rest)) = line.split_once("=IFCCARTESIANPOINT((") else {
            continue;
        };
        let (Ok(id), Some(body)) = (
            id.trim_start_matches('#').parse::<u32>(),
            rest.split("))").next(),
        ) else {
            continue;
        };
        let mut parts = body.split(',').map(|v| v.trim().parse::<f64>());
        if let (Some(Ok(x)), Some(Ok(y))) = (parts.next(), parts.next()) {
            points.insert(id, [x, y]);
        }
    }
    let mut loops = Vec::new();
    for line in text.lines() {
        let Some((_, rest)) = line.split_once("=IFCPOLYLINE((") else {
            continue;
        };
        let body = rest.split("))").next().unwrap_or_default();
        let mut loop_points = Vec::new();
        for reference in body.split(',') {
            let id = reference.trim().trim_start_matches('#').parse::<u32>().ok();
            if let Some(point) = id.and_then(|id| points.get(&id)) {
                loop_points.push(*point);
            }
        }
        if loop_points.len() >= 5 && loop_points.first() == loop_points.last() {
            loops.push(loop_points);
        }
    }
    loops
}

/// Truth table for the hinge (checked against OPO's door fixtures and doors.rs). The swing flag
/// does not change the IFC operation: `SINGLE_SWING_LEFT`/`RIGHT` give the hinge side only, and
/// the swing side is in the door's geometry.
#[test]
fn the_hinge_side_table_matches_the_door_object() {
    // (hinge_flipped, swing_flipped) -> hinge_left
    let table = [
        (false, false, true),
        (false, true, true),
        (true, false, false),
        (true, true, false),
    ];
    for (hinge, swing, expected) in table {
        let _ = swing; // the swing does not reach the operation
        assert_eq!(hinge_left(hinge), expected, "hinge {hinge}, swing {swing}");
    }
}

#[test]
fn a_flipped_hinge_is_written_as_a_right_hand_swing() {
    let runs = vec![(
        vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]],
        settings(),
        Map::new(),
    )];
    let doors = [DoorPlacement {
        wall: 0,
        at: 2500.0,
        hinge_flipped: true,
        swing_flipped: false,
        size: DoorSize::default(),
    }];
    let b = building(
        "Hinge",
        "Ground floor",
        "2026-12-13T00:00:00",
        &runs,
        &doors,
        Detail::default(),
    )
    .expect("the wall builds");
    let text = curva_ifc::reference_view(&b);
    assert!(text.contains("SINGLE_SWING_RIGHT"), "{text}");
}

#[test]
fn export_writes_the_wall_and_its_door_and_lists_what_it_leaves_out() {
    use curva_document::opo::{Host, OpoObject};
    let mut doc = Document::default();
    let wall = doc.add_opo(
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    );
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
    doc.add_opo(OpoObject::new("stair-flight"));
    let export = export(&doc, "2026-12-13T00:00:00").expect("exports");
    let text = String::from_utf8(export.bytes).expect("UTF-8 text");
    assert_eq!(text.matches("=IFCWALL(").count(), 1);
    assert_eq!(text.matches("=IFCDOOR(").count(), 1);
    assert_eq!(text.matches("=IFCOPENINGELEMENT(").count(), 1);
    assert!(text.contains("FILE_NAME('curva.ifc','2026-12-13T00:00:00'"));
    assert_eq!(export.left_out.len(), 1, "{:?}", export.left_out);
    assert!(
        export.left_out[0].contains("stair-flight"),
        "{:?}",
        export.left_out
    );
}

#[test]
fn a_window_is_written_as_a_window_in_its_opening() {
    use curva_document::opo::{Host, OpoObject};
    let mut doc = Document::default();
    let wall = doc.add_opo(
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    );
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
    doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(wall, 3500.0)));
    let export = export(&doc, "2026-12-15T00:00:00").expect("exports");
    let text = String::from_utf8(export.bytes).expect("UTF-8 text");
    assert_eq!(text.matches("=IFCDOOR(").count(), 1);
    assert_eq!(text.matches("=IFCWINDOW(").count(), 1);
    assert_eq!(text.matches("=IFCWINDOWTYPE(").count(), 1);
    assert_eq!(text.matches("=IFCOPENINGELEMENT(").count(), 2);
    assert!(text.contains("DOUBLE_PANEL_VERTICAL"));
    assert!(
        text.contains("'Window 1'") && text.contains("'Door 1'"),
        "{text}"
    );
    assert!(export.left_out.is_empty(), "{:?}", export.left_out);
}

#[test]
fn the_door_sits_where_it_was_drawn() {
    let b = house();
    let opening = &b.walls[0].openings[0];
    assert!(opening.width > 0.0, "a door has a width");
    // The opening's middle is the door's `at`, measured from the wall's start.
    assert!(
        (opening.along + opening.width / 2.0 - 1000.0).abs() < 1e-6,
        "{opening:?}"
    );
    assert!(b.walls[1].openings.is_empty());
}
