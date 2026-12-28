//! Tests of the IFC format: reading walls, openings and units, and writing and reading back.

use super::*;
use crate::doors::DOOR_TYPE;
use crate::walls::WALL_TYPE;
use curva_document::Unit;
use curva_document::opo::{Host, OpoObject, PATH};
use ifc_lite_core::EntityScanner;
use std::time::{Duration, UNIX_EPOCH};

#[test]
fn a_wall_cut_above_its_middle_keeps_the_lower_half_of_its_volume() {
    let corners = [
        [-1000.0, -115.0],
        [1000.0, -115.0],
        [1000.0, 115.0],
        [-1000.0, 115.0],
    ];
    let prism = curva_ifc::import::Prism {
        outer: curva_ifc::import::Outline::Polygon(
            corners.iter().map(|p| [p[0], p[1], 0.0]).collect(),
        ),
        holes: Vec::new(),
        direction: [0.0, 0.0, 1.0],
        depth: 2700.0,
        simplified: None,
        cuts: Vec::new(),
        clips: vec![curva_ifc::import::Clip {
            origin: [0.0, 0.0, 1350.0],
            normal: [0.0, 0.0, 1.0],
            remove: true,
            boundary: None,
        }],
    };
    let volume = prism_body(&prism).unwrap().0.volume().unwrap();
    let expected = 2000.0 * 230.0 * 1350.0;
    assert!((volume - expected).abs() < 1e-6 * expected, "{volume}");
}

#[test]
fn a_bounded_clip_over_a_larger_bound_cuts_the_same_as_a_plane() {
    let corners = [
        [-1000.0, -115.0],
        [1000.0, -115.0],
        [1000.0, 115.0],
        [-1000.0, 115.0],
    ];
    let bound = vec![
        [-3000.0, -3000.0, 1350.0],
        [3000.0, -3000.0, 1350.0],
        [3000.0, 3000.0, 1350.0],
        [-3000.0, 3000.0, 1350.0],
    ];
    let prism = curva_ifc::import::Prism {
        outer: curva_ifc::import::Outline::Polygon(
            corners.iter().map(|p| [p[0], p[1], 0.0]).collect(),
        ),
        holes: Vec::new(),
        direction: [0.0, 0.0, 1.0],
        depth: 2700.0,
        simplified: None,
        cuts: Vec::new(),
        clips: vec![curva_ifc::import::Clip {
            origin: [0.0, 0.0, 1350.0],
            normal: [0.0, 0.0, 1.0],
            remove: true,
            boundary: Some(bound),
        }],
    };
    let volume = prism_body(&prism).unwrap().0.volume().unwrap();
    let expected = 2000.0 * 230.0 * 1350.0;
    assert!(volume > 0.0);
    assert!((volume - expected).abs() < 1e-6 * expected, "{volume}");
}

#[test]
fn the_time_stamp_is_iso_8601_in_utc() {
    assert_eq!(iso_utc(UNIX_EPOCH), "1970-01-01T00:00:00");
    let leap_day = UNIX_EPOCH + Duration::from_secs(951_782_400);
    assert_eq!(iso_utc(leap_day), "2000-02-29T00:00:00");
    let later = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(iso_utc(later), "2023-11-14T22:13:20");
}

#[test]
fn the_summary_names_the_first_five_things_left_out() {
    assert_eq!(
        summary(&[]),
        "walls, slabs, doors, windows and solids written, nothing left out"
    );
    let few = vec!["a".to_owned(), "b".to_owned()];
    assert_eq!(
        summary(&few),
        "walls, slabs, doors, windows and solids written; left out 2: a; b"
    );
    let many: Vec<String> = (1..=7).map(|i| format!("thing {i}")).collect();
    assert_eq!(
        summary(&many),
        "walls, slabs, doors, windows and solids written; left out 7: thing 1; thing 2; thing 3; thing 4; \
         thing 5; and 2 more"
    );
}

#[test]
fn a_wall_and_its_door_export_and_read_back() {
    let mut doc = Document::default();
    let wall = doc.add_opo(
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    );
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
    let path = std::env::temp_dir().join(format!("curva-ifc-{}.ifc", std::process::id()));
    let done = export(&doc, None, &path, "house.ifc").expect("exports");
    assert_eq!(done.key, "done.export_ifc");
    assert_eq!(done.args[0], "house.ifc");
    let text = std::fs::read_to_string(&path).expect("the file was written");
    let _ = std::fs::remove_file(&path);
    // IFClite reads the file back: each entity's type, as its scanner finds it.
    let mut kinds = Vec::new();
    let mut scanner = EntityScanner::new(&text);
    while let Some((_, kind, _, _)) = scanner.next_entity() {
        kinds.push(kind);
    }
    for kind in ["IFCWALL", "IFCOPENINGELEMENT", "IFCDOOR"] {
        assert_eq!(
            kinds.iter().filter(|k| **k == kind).count(),
            1,
            "{kind} in {kinds:?}"
        );
    }
}

#[test]
fn a_model_in_metres_exports_its_walls_at_their_real_size() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Metres, false);
    let wall = doc.add_opo(
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5.0, 0.0, 0.0]]),
    );
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1.0)));
    let exported = ifc::export(&doc, "2026-12-14T00:00:00").expect("exports");
    assert!(exported.left_out.is_empty(), "{:?}", exported.left_out);
    let text = String::from_utf8(exported.bytes).expect("text");
    assert!(text.contains("IFCWALL("), "the wall is there");
    assert!(text.contains("5000."), "5 m is written as 5000 mm: {text}");
    assert!(text.contains("IFCDOOR("), "the door is there");
}

#[test]
fn selecting_objects_is_refused_and_writes_nothing() {
    let doc = Document::default();
    let path = std::env::temp_dir().join(format!("curva-ifc-sel-{}.ifc", std::process::id()));
    assert!(export(&doc, Some(&[1_u64][..]), &path, "house.ifc").is_err());
    assert!(!path.exists());
}

/// A house Curva exports comes back with the same walls, doors and windows, each a closed body
/// with its outside facing out (a positive volume), in the place and size it was drawn.
#[test]
fn a_house_exported_by_curva_reads_back_with_its_walls_doors_and_windows() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(crate::builder::rebuild));
    let wall = doc.add_opo(
        OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
    );
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 1000.0)));
    doc.add_opo(OpoObject::new(crate::windows::WINDOW_TYPE).hosted(Host::new(wall, 3000.0)));
    doc.refresh_history();
    let exported = ifc::export(&doc, "2026-12-27T00:00:00").expect("exports");
    let path = std::env::temp_dir().join(format!("curva-ifc-house-{}.ifc", std::process::id()));
    std::fs::write(&path, &exported.bytes).expect("written");
    let mut back = Document::default();
    back.set_unit(Unit::Millimetres, false);
    let done = import(&mut back, &path, "house.ifc");
    let _ = std::fs::remove_file(&path);
    assert!(done.is_ok(), "{done:?}");
    let mut count = std::collections::BTreeMap::<String, usize>::new();
    for object in &back.state().objects {
        let class = object
            .user_text
            .get("IFC class")
            .cloned()
            .unwrap_or_default();
        *count.entry(class.clone()).or_default() += 1;
        let volume = match &object.shape {
            Shape::Mesh(mesh) => mesh.volume(),
            Shape::Body(body) => body.volume().ok(),
            _ => None,
        };
        if let Some(volume) = volume {
            assert!(volume > 0.0, "{class}: its faces point out ({volume})");
            if class == "IFCWALL" {
                // The box less the door (900 x 230 x 2100) and the window (1200 x 230 x 1350),
                // which the import cuts out of it.
                let cut = 900.0 * 230.0 * 2100.0 + 1200.0 * 230.0 * 1350.0;
                assert!(
                    (volume - (5000.0 * 230.0 * 3000.0 - cut)).abs() < 1.0,
                    "{volume}"
                );
            }
        }
    }
    for class in ["IFCWALL", "IFCDOOR", "IFCWINDOW"] {
        assert_eq!(count.get(class), Some(&1), "{class} in {count:?}");
    }
    // The wall is a Curva wall and its door and window are hosted in it, at the distances drawn.
    let hosted: Vec<(String, f64)> = back
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(o) => o.host.as_ref().map(|h| (o.opo_type.clone(), h.distance)),
            _ => None,
        })
        .collect();
    for (kind, expected) in [(DOOR_TYPE, 1000.0), (crate::windows::WINDOW_TYPE, 3000.0)] {
        let at: Vec<f64> = hosted
            .iter()
            .filter(|(t, _)| t.as_str() == kind)
            .map(|(_, d)| *d)
            .collect();
        assert_eq!(at.len(), 1, "{kind} hosted in {hosted:?}");
        assert!((at[0] - expected).abs() < 1.0, "{kind} at {}", at[0]);
    }
}

/// Four separate walls, each with its door or window, come back as four Curva walls with each
/// opening hosted in one, and no wall as a solid. The walls do not touch, so each is a plain box.
#[test]
fn four_walls_with_their_doors_and_windows_come_back_as_curva_walls() {
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    doc.set_opo_builder(Some(crate::builder::rebuild));
    let walls: Vec<u64> = (0..4)
        .map(|i| {
            let y = 3000.0 * i as f64;
            doc.add_opo(
                OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, y, 0.0], [5000.0, y, 0.0]]),
            )
        })
        .collect();
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(walls[0], 1000.0)));
    doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(walls[1], 1000.0)));
    doc.add_opo(OpoObject::new(crate::windows::WINDOW_TYPE).hosted(Host::new(walls[2], 3000.0)));
    doc.add_opo(OpoObject::new(crate::windows::WINDOW_TYPE).hosted(Host::new(walls[3], 3000.0)));
    doc.refresh_history();
    let exported = ifc::export(&doc, "2026-12-27T00:00:00").expect("exports");
    let path = std::env::temp_dir().join(format!("curva-ifc-four-{}.ifc", std::process::id()));
    std::fs::write(&path, &exported.bytes).expect("written");
    let mut back = Document::default();
    back.set_unit(Unit::Millimetres, false);
    let done = import(&mut back, &path, "four.ifc");
    let _ = std::fs::remove_file(&path);
    assert!(done.is_ok(), "{done:?}");
    let objects = &back.state().objects;
    let walls_in: Vec<_> = objects
        .iter()
        .filter(|o| o.user_text.get("IFC class").map(String::as_str) == Some("IFCWALL"))
        .collect();
    assert_eq!(walls_in.len(), 4, "{walls_in:?}");
    assert!(
        walls_in
            .iter()
            .all(|o| matches!(&o.shape, Shape::Opo(w) if w.opo_type == WALL_TYPE)),
        "every wall is a Curva wall, none a solid"
    );
    let hosted = objects
        .iter()
        .filter(|o| matches!(&o.shape, Shape::Opo(h) if h.host.is_some()))
        .count();
    assert_eq!(hosted, 4, "two doors and two windows, each hosted");
}

/// A file that is not UTF-8 (here an e with acute as Latin-1, byte 0xE9) still comes in, with
/// its text read as Latin-1 rather than failing.
#[test]
fn a_file_that_is_not_utf8_is_read_as_latin_1() {
    let text = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition'),'2;1');\nFILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n#1=IFCPROJECT('g',$,'Caf\u{e9}',$,$,$,$,$,$);\nENDSEC;\nEND-ISO-10303-21;\n";
    let mut bytes = text.as_bytes().to_vec();
    let at = bytes
        .iter()
        .position(|&b| b == 0xC3)
        .expect("the e with acute in UTF-8");
    bytes.splice(at..at + 2, [0xE9]);
    assert!(
        std::str::from_utf8(&bytes).is_err(),
        "the test file is not UTF-8"
    );
    assert_eq!(decode(bytes), text);
}

/// A 2000 by 230 wall of height 2700, centred on the origin (so its ends are at x = ±1000), as
/// the file gives it, with `body` as the items of its body representation and `extra` entities
/// appended to the data section.
fn wall_file(body: &str, extra: &str) -> String {
    format!(
        "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n\
#2=IFCCARTESIANPOINT((0.,0.,0.));\n\
#3=IFCAXIS2PLACEMENT3D(#2,$,$);\n\
#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);\n\
#5=IFCDIRECTION((0.,0.,1.));\n\
#6=IFCEXTRUDEDAREASOLID(#4,#3,#5,2700.);\n\
#7=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',({body}));\n\
#8=IFCPRODUCTDEFINITIONSHAPE($,$,(#7));\n\
#9=IFCLOCALPLACEMENT($,#3);\n\
#10=IFCWALL('2wall',$,'Wall A',$,$,#9,#8,$);\n\
#11=IFCBUILDINGSTOREY('s',$,'Level 1',$,$,$,$,$,.ELEMENT.,0.);\n\
#12=IFCRELCONTAINEDINSPATIALSTRUCTURE('r',$,$,$,#11,(#10));\n\
{extra}ENDSEC;\nEND-ISO-10303-21;\n"
    )
}

/// An opening `w` wide and `h` high from `x0` and `z0`, through the whole thickness of the wall:
/// its own placement runs along the wall's y, and its rectangle is drawn from its corner. Its
/// entities start at `n`, and it is void of wall #10.
fn opening_entities(n: u32, x0: f64, z0: f64, w: f64, h: f64) -> String {
    format!(
        "#{a}=IFCCARTESIANPOINT(({x0}.,200.,{z0}.));\n\
#{b}=IFCAXIS2PLACEMENT3D(#{a},#{d},#{e});\n\
#{d}=IFCDIRECTION((0.,-1.,0.));\n\
#{e}=IFCDIRECTION((1.,0.,0.));\n\
#{c}=IFCLOCALPLACEMENT(#9,#{b});\n\
#{f}=IFCCARTESIANPOINT(({hw}.,{hh}.));\n\
#{g}=IFCAXIS2PLACEMENT2D(#{f},$);\n\
#{p}=IFCRECTANGLEPROFILEDEF(.AREA.,$,#{g},{w}.,{h}.);\n\
#{x}=IFCEXTRUDEDAREASOLID(#{p},#3,#5,400.);\n\
#{r}=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#{x}));\n\
#{s}=IFCPRODUCTDEFINITIONSHAPE($,$,(#{r}));\n\
#{o}=IFCOPENINGELEMENT('o{n}',$,'Opening',$,$,#{c},#{s},$);\n\
#{v}=IFCRELVOIDSELEMENT('v{n}',$,$,$,#10,#{o});\n",
        a = n,
        b = n + 1,
        d = n + 2,
        e = n + 3,
        c = n + 4,
        f = n + 5,
        g = n + 6,
        p = n + 7,
        x = n + 8,
        r = n + 9,
        s = n + 10,
        o = n + 11,
        v = n + 12,
        hw = w / 2.0,
        hh = h / 2.0,
    )
}

/// Reads a file with its wall, and returns each wall body's volume, whether it closes in a
/// solid, and its face, edge and corner counts.
fn walls_read(name: &str, text: &str) -> Vec<(f64, bool, [usize; 3])> {
    let path = std::env::temp_dir().join(format!("curva-ifc-{name}-{}.ifc", std::process::id()));
    std::fs::write(&path, text).expect("written");
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    let done = import(&mut doc, &path, "wall.ifc");
    let _ = std::fs::remove_file(&path);
    assert!(done.is_ok(), "{done:?}");
    doc.state()
        .objects
        .iter()
        .filter(|o| o.user_text.get("IFC class").map(String::as_str) == Some("IFCWALL"))
        .filter_map(|o| match &o.shape {
            Shape::Body(b) => Some((
                b.volume().expect("a volume"),
                b.is_solid(),
                b.counts().expect("counts"),
            )),
            _ => None,
        })
        .collect()
}

/// The volumes, in cubic model units, of the walls read from `text` into a model in `unit`.
fn wall_volumes_in(name: &str, unit: Unit, text: &str) -> Vec<f64> {
    let path =
        std::env::temp_dir().join(format!("curva-ifc-unit-{name}-{}.ifc", std::process::id()));
    std::fs::write(&path, text).expect("written");
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    doc.set_opo_builder(Some(crate::builder::rebuild));
    let done = import(&mut doc, &path, "wall.ifc");
    let _ = std::fs::remove_file(&path);
    assert!(done.is_ok(), "{done:?}");
    // A plain wall becomes an OPO wall, built at the next refresh into its block's parts.
    doc.refresh_history();
    // Walls kept as solids are bodies in the model; plain walls are built into their blocks.
    let solids = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.user_text.get("IFC class").map(String::as_str) == Some("IFCWALL"))
        .map(|o| &o.shape);
    let built = doc
        .state()
        .blocks
        .iter()
        .flat_map(|d| d.objects.iter())
        .map(|o| &o.shape);
    solids
        .chain(built)
        .filter_map(|shape| match shape {
            Shape::Body(b) => Some(b.volume().expect("a volume")),
            _ => None,
        })
        .collect()
}

#[test]
fn a_wall_with_a_hole_through_it_comes_in_at_its_size_in_metres() {
    // A solid with a cut (not a Curva wall) is the other path: its body is scaled to the model.
    let extra = opening_entities(30, -200.0, -100.0, 400.0, 2900.0);
    let text = wall_file("#6", &extra);
    let mm = wall_volumes_in("hole_mm", Unit::Millimetres, &text);
    let m = wall_volumes_in("hole_m", Unit::Metres, &text);
    // The two pieces are one body in the model: a 0.4 m hole in a 2 m wall, so 0.9936 m3.
    assert_eq!(mm.len(), 1, "{mm:?}");
    assert_eq!(m.len(), 1, "{m:?}");
    let expected = (WALL_VOLUME - 400.0 * 230.0 * 2700.0) / 1.0e9;
    assert!(
        (m[0] - expected).abs() / expected < 1e-9,
        "{m:?} vs {expected}"
    );
}

#[test]
fn a_wall_of_known_size_comes_in_at_that_size_in_mm_metres_and_feet() {
    // The file declares millimetres: the wall is 2000 x 230 x 2700 mm.
    let text = wall_file("#6", "");
    let mm = wall_volumes_in("mm", Unit::Millimetres, &text);
    assert_eq!(mm.len(), 1);
    assert!(
        (mm[0] - WALL_VOLUME).abs() / WALL_VOLUME < 1e-9,
        "mm: {mm:?}"
    );
    let m = wall_volumes_in("m", Unit::Metres, &text);
    let expected = 2.0 * 0.23 * 2.7;
    assert!((m[0] - expected).abs() / expected < 1e-9, "m: {m:?}");
    let ft = wall_volumes_in("ft", Unit::Feet, &text);
    let expected = (2000.0 / 304.8) * (230.0 / 304.8) * (2700.0 / 304.8);
    assert!((ft[0] - expected).abs() / expected < 1e-9, "ft: {ft:?}");
}

const WALL_VOLUME: f64 = 2000.0 * 230.0 * 2700.0;

#[test]
fn a_door_lined_up_with_the_wall_end_is_cut_cleanly_out_of_its_full_volume() {
    // A 900 by 2100 opening from the wall's end (x = -1000) through its thickness.
    let extra = opening_entities(30, -1000.0, 0.0, 900.0, 2100.0);
    let bodies = walls_read("door-end", &wall_file("#6", &extra));
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    let (volume, solid, _) = bodies[0];
    assert!(solid, "the wall closes in a solid");
    assert!(
        (volume - (WALL_VOLUME - 900.0 * 230.0 * 2100.0)).abs() < 1.0,
        "{volume}"
    );
}

#[test]
fn a_hole_not_touching_the_wall_leaves_it_whole() {
    // An opening from x = 1500 to 2400, beyond the wall's end at x = 1000.
    let extra = opening_entities(30, 1500.0, 0.0, 900.0, 2100.0);
    let bodies = walls_read("hole-away", &wall_file("#6", &extra));
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    let (volume, solid, counts) = bodies[0];
    assert!(solid);
    assert!((volume - WALL_VOLUME).abs() < 1.0, "{volume}");
    assert_eq!(counts[0], 6, "a box still has six faces: {counts:?}");
}

#[test]
fn a_hole_all_the_way_through_leaves_two_pieces_with_the_rest_of_the_volume() {
    // A 400 wide opening from the floor to above the top, through the whole thickness: the wall
    // falls into two pieces, each a closed solid of 12 faces in all.
    let extra = opening_entities(30, -200.0, -100.0, 400.0, 2900.0);
    let bodies = walls_read("through", &wall_file("#6", &extra));
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    let (volume, solid, counts) = bodies[0];
    assert!(solid, "the pieces close in solids");
    assert!(
        (volume - (WALL_VOLUME - 400.0 * 230.0 * 2700.0)).abs() < 1.0,
        "{volume}"
    );
    assert_eq!(counts[0], 12, "two boxes of six faces: {counts:?}");
}

#[test]
fn a_half_space_at_2000_keeps_the_side_its_normal_points_to_when_agreement_is_true() {
    // The plane at z = 2000 with normal +z: agreement TRUE keeps the side the normal points to,
    // so the wall above 2000 remains (2000 x 230 x 700).
    let extra = "#60=IFCCARTESIANPOINT((0.,0.,2000.));\n\
#61=IFCAXIS2PLACEMENT3D(#60,#5,$);\n\
#62=IFCPLANE(#61);\n\
#63=IFCHALFSPACESOLID(#62,.T.);\n\
#64=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#63);\n";
    let bodies = walls_read("half-true", &wall_file("#64", extra));
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    let (volume, solid, _) = bodies[0];
    assert!(solid);
    assert!((volume - 2000.0 * 230.0 * 700.0).abs() < 1.0, "{volume}");
}

#[test]
fn a_half_space_at_2000_keeps_the_side_its_normal_points_away_from_when_agreement_is_false() {
    // The same plane with agreement FALSE: the wall below 2000 remains (2000 x 230 x 2000).
    let extra = "#60=IFCCARTESIANPOINT((0.,0.,2000.));\n\
#61=IFCAXIS2PLACEMENT3D(#60,#5,$);\n\
#62=IFCPLANE(#61);\n\
#63=IFCHALFSPACESOLID(#62,.F.);\n\
#64=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#63);\n";
    let bodies = walls_read("half-false", &wall_file("#64", extra));
    assert_eq!(bodies.len(), 1, "{bodies:?}");
    let (volume, solid, _) = bodies[0];
    assert!(solid);
    assert!((volume - 2000.0 * 230.0 * 2000.0).abs() < 1.0, "{volume}");
}

#[test]
fn a_sloped_half_space_cuts_a_gable_end_by_its_own_volume_both_ways() {
    // The plane z = 1000 + 0.5 x (normal -0.5, 0, 1) through the 2000 long wall, so the cross
    // section (x and z) above it is 3 400 000 mm² and below it 2 000 000 mm²; times the 230
    // thickness that is 782 000 000 above and 460 000 000 below, which add to the box.
    let plane = "#60=IFCCARTESIANPOINT((0.,0.,1000.));\n\
#61=IFCDIRECTION((-1.,0.,2.));\n\
#62=IFCAXIS2PLACEMENT3D(#60,#61,$);\n\
#63=IFCPLANE(#62);\n";
    for (agreement, expected) in [(".T.", 782_000_000.0), (".F.", 460_000_000.0)] {
        let extra = format!(
            "{plane}#64=IFCHALFSPACESOLID(#63,{agreement});\n\
#65=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#64);\n"
        );
        let bodies = walls_read("gable", &wall_file("#65", &extra));
        assert_eq!(bodies.len(), 1, "{agreement}: {bodies:?}");
        let (volume, solid, _) = bodies[0];
        assert!(solid, "{agreement}: the piece closes in a solid");
        assert!(
            (volume - expected).abs() < 1.0,
            "{agreement}: {volume} is not {expected}"
        );
    }
}

#[test]
fn a_slab_keeps_its_predefined_type_from_the_file() {
    let text = wall_file("#6", "").replace(
        "IFCWALL('2wall',$,'Wall A',$,$,#9,#8,$)",
        "IFCSLAB('2slab',$,'Roof A',$,$,#9,#8,$,.ROOF.)",
    );
    let path = std::env::temp_dir().join(format!("curva-ifc-slab-{}.ifc", std::process::id()));
    std::fs::write(&path, &text).expect("written");
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    let done = import(&mut doc, &path, "roof.ifc");
    let _ = std::fs::remove_file(&path);
    assert!(done.is_ok(), "{done:?}");
    let kinds: Vec<String> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if x.opo_type == crate::slabs::SLAB_TYPE => x
                .values
                .get("predefined_type")
                .and_then(|v| v.as_str())
                .map(str::to_owned),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, vec!["ROOF".to_owned()], "{kinds:?}");
}

#[test]
fn a_sloped_base_extruded_straight_up_keeps_its_slope() {
    use curva_ifc::import::{Outline, Prism};
    // A base rising from z 0 at y 0 to z 500 at y 1000, extruded 200 straight up: its top is at
    // 700 at the high edge, and its volume is the plan area times the depth.
    let prism = Prism {
        outer: Outline::Polygon(vec![
            [0.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [4000.0, 1000.0, 500.0],
            [0.0, 1000.0, 500.0],
        ]),
        holes: Vec::new(),
        direction: [0.0, 0.0, 1.0],
        depth: 200.0,
        simplified: None,
        clips: Vec::new(),
        cuts: Vec::new(),
    };
    let (body, cut_short) = prism_body(&prism).expect("the solid");
    assert!(!cut_short);
    let (lo, hi) = body.bounds().expect("bounds");
    assert!(lo[2].abs() < 1e-6, "bottom {lo:?}");
    assert!(
        (hi[2] - 700.0).abs() < 1e-6,
        "the top must follow the slope: {hi:?}"
    );
    let volume = body.volume().expect("volume");
    let expected = 4000.0 * 1000.0 * 200.0;
    assert!((volume - expected).abs() / expected < 1e-9, "{volume}");
}

#[test]
fn a_sloped_slab_that_came_in_as_a_slab_goes_out_as_a_slab() {
    // A slab whose placement is tilted, so it is a solid and not a flat slab: it must go out as an
    // IfcSlab with its shape, not as a building element proxy.
    let text = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n\
#2=IFCCARTESIANPOINT((0.,0.,0.));\n\
#21=IFCDIRECTION((0.,0.6,0.8));\n\
#22=IFCDIRECTION((1.,0.,0.));\n\
#3=IFCAXIS2PLACEMENT3D(#2,#21,#22);\n\
#23=IFCAXIS2PLACEMENT3D(#2,$,$);\n\
#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);\n\
#5=IFCDIRECTION((0.,0.,1.));\n\
#6=IFCEXTRUDEDAREASOLID(#4,#3,#5,200.);\n\
#7=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#6));\n\
#8=IFCPRODUCTDEFINITIONSHAPE($,$,(#7));\n\
#9=IFCLOCALPLACEMENT($,#23);\n\
#10=IFCSLAB('2slab',$,'Ramp',$,$,#9,#8,$,.FLOOR.);\n\
#11=IFCBUILDINGSTOREY('s',$,'Level 1',$,$,$,$,$,.ELEMENT.,0.);\n\
#12=IFCRELCONTAINEDINSPATIALSTRUCTURE('r',$,$,$,#11,(#10));\n\
ENDSEC;\nEND-ISO-10303-21;\n";
    let path = std::env::temp_dir().join(format!("curva-ifc-ramp-{}.ifc", std::process::id()));
    std::fs::write(&path, text).expect("written");
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    let done = import(&mut doc, &path, "ramp.ifc");
    let _ = std::fs::remove_file(&path);
    assert!(done.is_ok(), "{done:?}");
    let out = std::env::temp_dir().join(format!("curva-ifc-ramp-out-{}.ifc", std::process::id()));
    export(&doc, None, &out, "ramp-out.ifc").expect("exports");
    let written = std::fs::read_to_string(&out).expect("the file was written");
    let _ = std::fs::remove_file(&out);
    assert!(written.contains("=IFCSLAB("), "{written}");
    assert!(!written.contains("=IFCBUILDINGELEMENTPROXY("), "{written}");
}

#[test]
fn an_unreadable_product_is_left_out_and_named_and_the_rest_of_the_file_comes_in() {
    // A good column first, then a column whose profile has no width: the second cannot be read.
    let extra = "#20=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,400.,400.);\n\
#21=IFCEXTRUDEDAREASOLID(#20,#3,#5,2700.);\n\
#22=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#21));\n\
#23=IFCPRODUCTDEFINITIONSHAPE($,$,(#22));\n\
#24=IFCCOLUMN('good',$,'Good column',$,$,#9,#23,$);\n\
#25=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,0.,400.);\n\
#26=IFCEXTRUDEDAREASOLID(#25,#3,#5,2700.);\n\
#27=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#26));\n\
#28=IFCPRODUCTDEFINITIONSHAPE($,$,(#27));\n\
#29=IFCCOLUMN('bad',$,'Broken column',$,$,#9,#28,$);\n\
#30=IFCRELCONTAINEDINSPATIALSTRUCTURE('r2',$,$,$,#11,(#24,#29));\n";
    let text = wall_file("#6", extra);
    let path = std::env::temp_dir().join(format!("curva-ifc-unread-{}.ifc", std::process::id()));
    std::fs::write(&path, &text).expect("written");
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    let done = import(&mut doc, &path, "unread.ifc");
    let _ = std::fs::remove_file(&path);
    let done = done.expect("the import completes");
    assert!(
        done.args[1].contains("could not be read"),
        "{}",
        done.args[1]
    );
    assert!(done.args[1].contains("IFCCOLUMN #29"), "{}", done.args[1]);
    let columns = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.user_text.get("IFC class").map(String::as_str) == Some("IFCCOLUMN"))
        .count();
    assert_eq!(
        columns, 1,
        "the good column comes in, the broken one does not"
    );
    let walls = doc.state().objects.len() + doc.state().blocks.len();
    assert!(walls >= 1, "the wall still comes in");
}

#[test]
fn a_round_slab_and_a_slab_with_a_round_hole_come_back_with_their_areas() {
    use crate::slabs::{BOUNDARY, SLAB_TYPE, hole};
    use curva_document::levels::OnLevel;
    use curva_document::loops::{StoredEdge, loop_points};
    use curva_document::opo::OpoObject;

    let circle = |cx: f64, cy: f64, r: f64| {
        vec![StoredEdge::Circle {
            centre: [cx, cy, 0.0],
            radius: r,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        }]
    };
    let square = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 6000.0], [0.0, 6000.0]]
        .map(|[x, y]| [x, y, 0.0])
        .to_vec();
    let mut doc = Document::default();
    doc.set_unit(Unit::Millimetres, false);
    let ground = doc.add_level("Ground floor", 0.0).expect("a level");
    let round = circle(0.0, 0.0, 1000.0);
    let mut round_slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, loop_points(&round));
    round_slab.curves.insert(BOUNDARY.to_owned(), round);
    round_slab.level = Some(OnLevel {
        id: ground,
        reaches_above: false,
    });
    doc.add_opo(round_slab);
    let hole_edges = circle(3000.0, 3000.0, 1000.0);
    let mut holed = OpoObject::new(SLAB_TYPE)
        .with_input(BOUNDARY, square)
        .with_input(&hole(0), loop_points(&hole_edges));
    holed.curves.insert(hole(0), hole_edges);
    holed.level = Some(OnLevel {
        id: ground,
        reaches_above: false,
    });
    doc.add_opo(holed);

    let out = std::env::temp_dir().join(format!("curva-ifc-round-{}.ifc", std::process::id()));
    export(&doc, None, &out, "round.ifc").expect("exports");
    let written = std::fs::read_to_string(&out).expect("written");
    assert_eq!(written.matches("=IFCSLAB(").count(), 2, "{written}");

    let mut back = Document::default();
    back.set_unit(Unit::Millimetres, false);
    let done = import(&mut back, &out, "round.ifc");
    let _ = std::fs::remove_file(&out);
    assert!(done.is_ok(), "{done:?}");

    let shoelace = |pts: &[[f64; 2]]| {
        let n = pts.len();
        (0..n)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    let planar = |edges: &[StoredEdge]| -> Vec<[f64; 2]> {
        loop_points(edges).iter().map(|p| [p[0], p[1]]).collect()
    };
    let mut areas: Vec<(f64, usize)> = back
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Opo(x) if x.opo_type == SLAB_TYPE => {
                let outline = x.curves.get(BOUNDARY)?;
                let mut net = shoelace(&planar(outline));
                let mut curved = outline.len();
                for n in 0.. {
                    let Some(edges) = x.curves.get(&hole(n)) else {
                        break;
                    };
                    net -= shoelace(&planar(edges));
                    curved += edges.len();
                }
                Some((net, curved))
            }
            _ => None,
        })
        .collect();
    areas.sort_by(|a, b| a.0.total_cmp(&b.0));
    let disc = std::f64::consts::PI * 1000.0 * 1000.0;
    assert_eq!(areas.len(), 2, "{areas:?}");
    let (round_area, round_curves) = areas[0];
    let (holed_area, holed_curves) = areas[1];
    assert!(
        (round_area - disc).abs() / disc < 1e-4,
        "round {round_area} against {disc}"
    );
    let holed_exact = 36.0e6 - disc;
    assert!(
        (holed_area - holed_exact).abs() / holed_exact < 1e-4,
        "holed {holed_area} against {holed_exact}"
    );
    assert!(
        round_curves >= 1 && holed_curves >= 2,
        "the arcs come back: {round_curves} and {holed_curves}"
    );
}
