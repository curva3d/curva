//! Reading drawings written by other programs (spec `drawing-output.md` §6).

use curva_document::Document;

/// A drawing in the test files, read into a new model.
fn open(name: &str) -> Document {
    let path = format!("{}/tests/files/{name}", env!("CARGO_MANIFEST_DIR"));
    let data = std::fs::read(path).unwrap();
    let cad = curva_dxf::read(&data, curva_dxf::Format::Dxf).unwrap();
    let mut doc = Document::default();
    curva_dxf::import(&cad, &mut doc);
    doc
}

#[test]
fn a_layout_rhino_wrote_comes_in_with_its_detail() {
    // Rhino 8's DXF of an A3 layout "Plan" with a 1:50 top detail from (20, 20) to (220, 170)
    // looking at (5000, 0), a rectangle on the sheet, and a 10 m line in the model.
    let doc = open("rhino8_layout.dxf");
    let layouts = doc.layouts();
    let plan = layouts
        .iter()
        .find(|l| l.name == "Plan")
        .expect("the layout");
    let detail = plan.details.first().expect("its detail");
    assert_eq!(detail.projection, "Top");
    // Its scale is left aside: Rhino writes the view height as the paper height divided by the
    // scale (3 for this 150 mm high 1:50 detail), where AutoCAD's DXF reference has the model
    // height it shows (7500), which is what Curva writes and reads.
    assert!(detail.scale.is_some());
    assert_eq!(plan.size, [420.0, 297.0], "turned by its plot rotation");
    assert!(
        (detail.target[0] - 5000.0).abs() < 1e-6,
        "{:?}",
        detail.target
    );
    let state = doc.state();
    let frame = state.objects.iter().find(|o| o.id == detail.frame).unwrap();
    let (low, high) = frame.shape.bounds().unwrap();
    assert!(
        (low[0] - 20.0).abs() < 1e-6 && (high[1] - 170.0).abs() < 1e-6,
        "{low:?} {high:?}"
    );
    assert!(
        state
            .objects
            .iter()
            .any(|o| o.space == Some(plan.id) && o.id != detail.frame),
        "the sheet's rectangle"
    );
    assert_eq!(
        state.objects.iter().filter(|o| o.space.is_none()).count(),
        1
    );
}

#[test]
fn rhinos_linetypes_come_in_on_layers_and_lines() {
    // Rhino 8's DXF, in metres: layer "Hidden lines" (Hidden) and "Axes" (Center); a line by
    // layer at y = 0, one with Border at y = 0.01, one with a custom "Wall dash" (8 on, 2 off,
    // 1 on, 2 off) at y = 30 and one with Dots at y = 40.
    use curva_document::Linetype;
    let path = format!(
        "{}/tests/files/rhino8_linetypes.dxf",
        env!("CARGO_MANIFEST_DIR")
    );
    let cad = curva_dxf::read(&std::fs::read(path).unwrap(), curva_dxf::Format::Dxf).unwrap();
    let mut doc = Document::default();
    let report = curva_dxf::import(&cad, &mut doc);
    let state = doc.state();
    let layer = |n: &str| state.layers.iter().find(|l| l.name == n).unwrap().linetype;
    assert_eq!(layer("Hidden lines"), Linetype::Hidden);
    assert_eq!(layer("Axes"), Linetype::Center);
    let at = |y: f64| {
        state
            .objects
            .iter()
            .find(|o| {
                o.curve()
                    .and_then(|c| c.sample().ok())
                    .is_some_and(|s| (s[0][1] - y).abs() < 1e-6)
            })
            .unwrap()
            .linetype
    };
    assert_eq!(at(0.0), Linetype::ByLayer);
    assert_eq!(at(0.01), Linetype::Border);
    let wall = state
        .linetype_named("Wall dash")
        .expect("the document's own");
    assert_eq!(at(30.0), wall);
    assert_eq!(state.linetype_pattern(wall), [8.0, 2.0, 1.0, 2.0]);
    assert_eq!(at(40.0), Linetype::Dotted);
    assert!(
        !report.skipped.iter().any(|(k, _)| k.contains("linetype")),
        "{:?}",
        report.skipped
    );
}

#[test]
fn ellipses_rhino_wrote_as_splines_stay_exact_ellipses() {
    // Rhino 8 writes its ellipses as rational splines: a whole one centred at (1, 2, 0) with radii
    // 6 along Y and 2, and part of one on the XZ plane with radii 4 and 1.5 from 0.7 to 2.7.
    let doc = open("rhino8_ellipses.dxf");
    let state = doc.state();
    let found: Vec<_> = state
        .objects
        .iter()
        .filter_map(|o| o.curve()?.as_ellipse())
        .collect();
    assert_eq!(found.len(), 2, "both read as ellipses");
    let length = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let whole = found.iter().find(|e| near(length(e.major), 6.0)).unwrap();
    assert!(near(length(whole.minor), 2.0) && near(whole.sweep, std::f64::consts::TAU));
    assert!(near(whole.centre[0], 1.0) && near(whole.centre[1], 2.0));
    let part = found.iter().find(|e| near(length(e.major), 4.0)).unwrap();
    assert!(near(length(part.minor), 1.5));
    assert!(near(part.sweep, 2.0), "{part:?}");
}

#[test]
fn a_layer_rhino_hid_in_a_detail_stays_hidden_there_only() {
    // Rhino 8's DXF of `v8_detail_layers.3dm`: a layout whose detail hides the Furniture layer,
    // which stays on everywhere else. Rhino writes it as the viewport's frozen layer.
    let doc = open("rhino8_detail_layers.dxf");
    let state = doc.state();
    let name = |id: &u64| state.layer(*id).map(|l| l.name.clone()).unwrap();
    let hidden: Vec<Vec<String>> = doc
        .layouts()
        .iter()
        .flat_map(|l| l.details.iter())
        .map(|d| d.hidden_layers.iter().map(name).collect())
        .filter(|names: &Vec<String>| !names.is_empty())
        .collect();
    assert_eq!(hidden, [["Furniture"]]);
    let furniture = state.layers.iter().find(|l| l.name == "Furniture").unwrap();
    assert!(furniture.visible, "on everywhere else");
}

#[test]
fn user_text_rhino_wrote_comes_in_on_its_object() {
    // Rhino 8's DXF of a block instance with the user text WIDTH = 900, which Rhino keeps as
    // XDATA under its own name.
    let doc = open("rhino8_block_user_text.dxf");
    let state = doc.state();
    let instance = state
        .objects
        .iter()
        .find(|o| matches!(o.shape, curva_document::Shape::Instance(_)))
        .expect("the instance");
    assert_eq!(
        instance.user_text.get("WIDTH").map(String::as_str),
        Some("900")
    );
}

#[test]
fn ordinate_dimensions_rhino_wrote_come_in_measuring_the_same() {
    use curva_document::annotation::{Annotation, OrdinateAxis};
    // Rhino 8's DXF of two ordinate dimensions from base (10, 10) of the point (40, 25): X with
    // its leader up to (45, 60), and Y with its leader left to (0, 20).
    let doc = open("rhino8_ordinate.dxf");
    let state = doc.state();
    let mut got: Vec<(OrdinateAxis, f64)> = state
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            curva_document::Shape::Annotation(Annotation::Ordinate(d)) => Some((d.axis, d.value())),
            _ => None,
        })
        .collect();
    got.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!(got[0].0, OrdinateAxis::Y);
    assert!((got[0].1 - 15.0).abs() < 1e-9);
    assert_eq!(got[1].0, OrdinateAxis::X);
    assert!((got[1].1 - 30.0).abs() < 1e-9);
}

#[test]
fn block_definitions_without_instances_come_in_from_dxf_and_dwg() {
    // Rhino 8's DXF and DWG of "Used Block" placed once and "Unused Block" and "Unused Line
    // Block" with no instances (#1048). Rhino keeps all three; Purge is what removes the unused
    // ones. Rhino also writes an empty "_EmptyDefinition", which it does not read back as a
    // block, and the layouts' and dimensions' own blocks (named with "*"), which are not blocks
    // in Curva either.
    for (name, format) in [
        ("rhino8_unused_blocks.dxf", curva_dxf::Format::Dxf),
        ("rhino8_unused_blocks.dwg", curva_dxf::Format::Dwg),
    ] {
        let path = format!("{}/tests/files/{name}", env!("CARGO_MANIFEST_DIR"));
        let cad = curva_dxf::read(&std::fs::read(path).unwrap(), format).unwrap();
        let mut doc = Document::default();
        curva_dxf::import(&cad, &mut doc);
        let mut names: Vec<&str> = doc.definitions().iter().map(|b| b.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["Unused Block", "Unused Line Block", "Used Block"],
            "{name}"
        );
        assert!(
            doc.definitions().iter().all(|b| b.objects.len() == 1),
            "{name}"
        );
        // Only the used one is placed in the model.
        let placed = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.shape.as_instance().is_some())
            .count();
        assert_eq!(placed, 1, "{name}");
        // And Curva writes them all again.
        let (bytes, _) = curva_dxf::export(&doc, None, format).unwrap();
        let mut again = Document::default();
        curva_dxf::import(&curva_dxf::read(&bytes, format).unwrap(), &mut again);
        assert_eq!(again.definitions().len(), 3, "{name} written by Curva");
    }
}

#[test]
fn rhinos_empty_layers_come_in() {
    // Rhino 8's DXF of two ordinate dimensions lists "Defpoints", AutoCAD's layer for
    // dimension points, with nothing on it; every layer in the LAYER table comes in (#1052).
    let doc = open("rhino8_ordinate.dxf");
    let state = doc.state();
    let paths: Vec<String> = state
        .layers
        .iter()
        .map(|l| state.layer_path(l.id))
        .collect();
    for want in ["0", "Default", "Defpoints"] {
        assert!(paths.iter().any(|p| p == want), "{want} in {paths:?}");
    }
}

#[test]
fn a_hatch_keeps_its_pattern_scale_from_rhino_and_back() {
    // Rhino 8's DXF and DWG, in millimetres: a Hatch1 hatch on (8, -20)–(14, -16) at pattern
    // scale 2, turned 0.5 rad. Rhino's Hatch1 is lines 0.125 apart at 0°, not Curva's, so the
    // hatch comes in with Rhino's pattern at scale 2, and goes back the same (#1055).
    use curva_document::annotation::{Annotation, Hatch};
    let hatch = |doc: &Document| -> Hatch {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                curva_document::Shape::Annotation(Annotation::Hatch(h)) => Some(h.clone()),
                _ => None,
            })
            .expect("a hatch")
    };
    // The drawn lines: their angle in degrees and how far apart they are, in millimetres.
    let drawn = |doc: &Document| -> (f64, f64) {
        let h = hatch(doc);
        let pattern = doc
            .state()
            .patterns()
            .into_iter()
            .find(|p| p.name == h.pattern)
            .expect("its pattern");
        let line = &pattern.lines[0];
        (
            line.angle + h.rotation.to_degrees(),
            line.spacing.abs() * h.scale,
        )
    };
    for (name, format) in [
        ("rhino8_hatch_scale.dxf", curva_dxf::Format::Dxf),
        ("rhino8_hatch_scale.dwg", curva_dxf::Format::Dwg),
    ] {
        let path = format!("{}/tests/files/{name}", env!("CARGO_MANIFEST_DIR"));
        let cad = curva_dxf::read(&std::fs::read(path).unwrap(), format).unwrap();
        let mut doc = Document::default();
        curva_dxf::import(&cad, &mut doc);
        let h = hatch(&doc);
        assert_eq!(h.pattern, "Hatch1", "{name}");
        assert!((h.scale - 2.0).abs() < 1e-9, "{name}: scale {}", h.scale);
        assert!(
            (h.rotation - 0.5).abs() < 1e-9,
            "{name}: rotation {}",
            h.rotation
        );
        let (angle, apart) = drawn(&doc);
        assert!(
            (angle - 28.647_889_756_541_16).abs() < 1e-6,
            "{name}: {angle}°"
        );
        assert!((apart - 0.25).abs() < 1e-6, "{name}: {apart} apart");
        // Written by Curva and read again: the same scale, turn and lines.
        let (bytes, _) = curva_dxf::export(&doc, None, format).unwrap();
        let written = curva_dxf::read(&bytes, format).unwrap();
        let mut again = Document::default();
        curva_dxf::import(&written, &mut again);
        let h = hatch(&again);
        assert!(
            (h.scale - 2.0).abs() < 1e-9,
            "{name} by Curva: scale {}",
            h.scale
        );
        assert!((h.rotation - 0.5).abs() < 1e-9, "{name} by Curva");
        let (angle, apart) = drawn(&again);
        assert!(
            (angle - 28.647_889_756_541_16).abs() < 1e-6 && (apart - 0.25).abs() < 1e-6,
            "{name} by Curva: {angle}°, {apart} apart"
        );
    }
}

/// The meshes in a model.
fn meshes(doc: &Document) -> Vec<curva_mesh::Mesh> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            curva_document::Shape::Mesh(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_mesh_box_rhino_wrote_comes_in_as_rhino_reads_it() {
    // Rhino 8's DXF of MeshBox (0, 0, 0) to (2, 2, 2), two faces a side: 54 points in one
    // polyface. Rhino reads it back unwelded at 22.5 degrees (measured): 54 points renumbered,
    // the bottom's centre first, the first face (6, 9, 0, 14).
    let doc = open("rhino8_mesh_box.dxf");
    let got = meshes(&doc);
    assert_eq!(got.len(), 1);
    let mesh = &got[0];
    assert_eq!((mesh.vertex_count(), mesh.face_count()), (54, 24));
    assert_eq!(mesh.vertices()[0], [1.0, 1.0, 0.0]);
    assert_eq!(mesh.face(0), [6, 9, 0, 14]);
}
