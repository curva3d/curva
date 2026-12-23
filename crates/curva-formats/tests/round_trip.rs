//! What already round-trips through .3dm, DXF and DWG stays that way (decision 0023): a model
//! Rhino 8 saved in each format is opened, saved again by Curva, opened again, and must come back
//! the same, object for object. Curva's own writing is checked the same way, from the .3dm into
//! every format.
//!
//! The model (`tests/files/rhino8_round_trip.*`, saved by Rhino 8 in millimetres) holds what the
//! testing stream's round-trip sweep found crossing intact: curves (a line, a polyline, an arc, a
//! circle, an ellipse, a NURBS curve, a point) on the nested layer `RT Geometry::Curves`; a text,
//! two rectangles, a solid hatch and a `Hatch1` hatch (turned 0.5 rad, scale 2) on `RT Annotation`;
//! three instances of the block `RT Block` (a circle and a line), one turned 90° and scaled 2; and
//! the layout `RT Layout` (A3) with a top detail and the text `Sheet title` on `RT Sheet`.
//! What does not cross yet is left out: meshes, surfaces and solids in DXF and DWG, dimensions,
//! leaders, and empty layers (#1045 to #1052).

use curva_document::annotation::Annotation;
use curva_document::{Document, Shape};
use std::path::{Path, PathBuf};

/// A number as the fingerprint writes it: to a thousandth, with no negative zero.
fn n(x: f64) -> String {
    let r = (x * 1000.0).round() / 1000.0;
    format!("{:.3}", r + 0.0)
}

fn point(p: [f64; 3]) -> String {
    format!("({} {} {})", n(p[0]), n(p[1]), n(p[2]))
}

fn bounds(shape: &Shape) -> String {
    shape.bounds().map_or_else(
        || "no bounds".to_owned(),
        |(lo, hi)| format!("{}-{}", point(lo), point(hi)),
    )
}

/// One object, as far as it must survive a round trip: what it is, its layer, and its measures.
fn object(doc: &Document, o: &curva_document::Object, through: &str) -> String {
    let state = doc.state();
    let layer = state.layer_path(o.layer);
    let what = match &o.shape {
        Shape::Curve(c) => format!(
            "curve length {} {}",
            n(c.length().unwrap_or(f64::NAN)),
            bounds(&o.shape)
        ),
        Shape::Instance(i) => {
            let name = doc
                .definitions()
                .iter()
                .find(|d| d.id == i.definition)
                .map_or("?", |d| d.name.as_str());
            let m: Vec<String> = i.placement.iter().flatten().map(|&x| n(x)).collect();
            format!("instance of {name} placed [{}]", m.join(" "))
        }
        Shape::Annotation(Annotation::Text(t)) => {
            format!(
                "text {:?} height {} at {}",
                t.content,
                n(t.height),
                point(t.origin)
            )
        }
        Shape::Annotation(Annotation::Hatch(h)) => format!(
            "hatch {} scale {} turned {} loops {} {}",
            h.pattern.to_lowercase(),
            if through == "3dm" || through == "curva" || h.pattern.eq_ignore_ascii_case("solid") {
                n(h.scale)
            } else {
                "left aside (#1055)".to_owned()
            },
            n(h.rotation),
            h.loops.len(),
            bounds(&o.shape)
        ),
        other => format!("unexpected {}", bounds(other)),
    };
    format!("{layer}: {what}")
}

/// The model's objects, sheets and blocks, each as a line, sorted, as they must survive a trip
/// `through` a format: a pattern hatch's scale does not survive DXF or DWG yet (#1055).
fn fingerprint(doc: &Document, through: &str) -> Vec<String> {
    let state = doc.state();
    let mut lines: Vec<String> = Vec::new();
    for o in &state.objects {
        let space = match o.space {
            None => "model".to_owned(),
            Some(id) => {
                let layout = doc.layouts().iter().find(|l| l.id == id);
                let name = layout.map_or("?", |l| l.name.as_str());
                if layout.is_some_and(|l| l.details.iter().any(|d| d.frame == o.id)) {
                    lines.push(format!("{name}: detail frame {}", bounds(&o.shape)));
                    continue;
                }
                name.to_owned()
            }
        };
        lines.push(format!("{space}: {}", object(doc, o, through)));
    }
    for layout in doc.layouts() {
        lines.push(format!(
            "layout {} {}x{} details {:?}",
            layout.name,
            n(layout.size[0]),
            n(layout.size[1]),
            layout
                .details
                .iter()
                .map(|d| d.projection.clone())
                .collect::<Vec<_>>()
        ));
    }
    for d in doc.definitions() {
        lines.push(format!("block {} of {} objects", d.name, d.objects.len()));
    }
    lines.sort();
    lines
}

/// Fails with the lines only one side has.
fn same(first: &[String], second: &[String], what: &str) {
    let gone: Vec<&String> = first.iter().filter(|l| !second.contains(l)).collect();
    let new: Vec<&String> = second.iter().filter(|l| !first.contains(l)).collect();
    assert!(
        gone.is_empty() && new.is_empty() && first.len() == second.len(),
        "{what}: lost {gone:#?}
gained {new:#?}"
    );
}

fn fixture(ext: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/files/rhino8_round_trip.{ext}"))
}

fn open(path: &Path) -> Document {
    let formats = curva_formats::all();
    let format = formats.of(path).expect("a format for the file");
    let opener = format.open.expect("the format opens files");
    let (mut doc, _) = opener(path, "in", &curva_formats::new_document()).expect("opens");
    doc.set_formats(curva_formats::all());
    doc
}

fn write(doc: &mut Document, path: &Path) {
    let formats = curva_formats::all();
    let format = formats.of(path).expect("a format for the file");
    let written = if let Some(save) = format.save {
        save(doc, path, "out")
    } else {
        (format.export.expect("the format writes files"))(doc, None, path, "out")
    };
    written.expect("writes");
}

fn scratch(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("curva-round-trip-{}-{name}", std::process::id()))
}

/// What Rhino 8 wrote, as every format must bring it in.
fn rhinos_model() -> Vec<String> {
    let curves = "model: RT Geometry::Curves: curve";
    let mut lines = vec![
        format!("{curves} length 0.000 (14.000 6.000 0.000)-(14.000 6.000 0.000)"),
        format!("{curves} length 10.000 (0.000 0.000 0.000)-(10.000 0.000 0.000)"),
        format!("{curves} length 12.566 (18.000 -2.000 0.000)-(22.000 2.000 0.000)"),
        format!("{curves} length 10.817 (0.000 2.000 0.000)-(9.000 4.000 0.000)"),
        format!("{curves} length 14.533 (23.000 -1.500 0.000)-(29.000 1.500 0.000)"),
        format!("{curves} length 13.532 (0.000 6.000 0.000)-(12.000 7.875 1.314)"),
        "model: RT Annotation: curve length 20.000 (0.000 -20.000 0.000)-(6.000 -16.000 0.000)"
            .to_owned(),
        "model: RT Annotation: curve length 20.000 (8.000 -20.000 0.000)-(14.000 -16.000 0.000)"
            .to_owned(),
        "model: RT Geometry::Curves: instance of RT Block placed [1.000 0.000 0.000 0.000 \
         0.000 1.000 0.000 0.000 0.000 0.000 1.000 0.000 40.000 0.000 0.000 1.000]"
            .to_owned(),
        "model: RT Geometry::Curves: instance of RT Block placed [1.000 0.000 0.000 0.000 \
         0.000 1.000 0.000 0.000 0.000 0.000 1.000 0.000 40.000 6.000 0.000 1.000]"
            .to_owned(),
        // Turned a quarter turn and scaled 2 about its base point, placed at (40, 14).
        "model: RT Geometry::Curves: instance of RT Block placed [0.000 2.000 0.000 0.000 \
         -2.000 0.000 0.000 0.000 0.000 0.000 2.000 0.000 40.000 14.000 0.000 1.000]"
            .to_owned(),
        "block RT Block of 2 objects".to_owned(),
    ];
    lines.sort();
    lines
}

/// Checks the lines Rhino's model must have, and how many objects of each sort.
fn has_rhinos_model(print: &[String], ext: &str) {
    for line in rhinos_model() {
        assert!(print.contains(&line), "{ext}: no {line:?} in {print:#?}");
    }
    let count = |s: &str| print.iter().filter(|l| l.contains(s)).count();
    assert_eq!(
        count("RT Geometry::Curves: curve"),
        7,
        "{ext}: curves in {print:#?}"
    );
    // The arc's extent is found to within a thousandth, so only its start is pinned.
    assert_eq!(
        count("RT Geometry::Curves: curve length 6.283 (12.000 0.000 0.000)-(16.000 "),
        1,
        "{ext}: the arc in {print:#?}"
    );
    assert_eq!(
        count("RT Annotation: text \"Round trip text\" height 2.500 at "),
        1,
        "{ext}: the text in {print:#?}"
    );
    assert_eq!(
        count("RT Annotation: curve"),
        2,
        "{ext}: rectangles in {print:#?}"
    );
    assert_eq!(
        count(": hatch solid"),
        1,
        "{ext}: solid hatch in {print:#?}"
    );
    let pattern = if ext == "3dm" {
        "scale 2.000"
    } else {
        "scale left aside (#1055)"
    };
    assert_eq!(
        count(&format!(": hatch hatch1 {pattern} turned 0.500 loops 1")),
        1,
        "{ext}: pattern hatch in {print:#?}"
    );
    assert_eq!(
        count("instance of RT Block"),
        3,
        "{ext}: instances in {print:#?}"
    );
    assert_eq!(count("unexpected"), 0, "{ext}: {print:#?}");
}

#[test]
fn what_rhino_8_wrote_comes_back_the_same_after_curva_saves_it_in_its_own_format() {
    for ext in ["3dm", "dxf", "dwg"] {
        let first = fingerprint(&open(&fixture(ext)), ext);
        has_rhinos_model(&first, ext);
        let again = scratch(&format!("same.{ext}"));
        let mut doc = open(&fixture(ext));
        write(&mut doc, &again);
        let second = fingerprint(&open(&again), ext);
        let _ = std::fs::remove_file(&again);
        same(&first, &second, &format!("{ext} after a save by Curva"));
    }
}

#[test]
fn rhinos_layout_comes_in_from_its_3dm_and_its_dxf() {
    for ext in ["3dm", "dxf"] {
        let print = fingerprint(&open(&fixture(ext)), ext);
        let layout: Vec<&String> = print.iter().filter(|l| l.starts_with("layout ")).collect();
        assert_eq!(layout.len(), 1, "{ext}: {print:#?}");
        assert!(
            layout[0].contains("RT Layout 420.000x297.000"),
            "{ext}: {layout:?}"
        );
        assert!(
            print
                .iter()
                .any(|l| l.starts_with("RT Layout: detail frame (20.000 20.000")),
            "{ext}: the detail's frame in {print:#?}"
        );
        assert!(
            print
                .iter()
                .any(|l| l.starts_with("RT Layout: RT Sheet: text \"Sheet title\"")),
            "{ext}: the sheet's text in {print:#?}"
        );
    }
}

#[test]
fn curvas_own_files_in_every_format_come_back_as_they_were_written() {
    let mut doc = open(&fixture("3dm"));
    for ext in ["3dm", "dxf", "dwg"] {
        let model = fingerprint(&doc, ext);
        let path = scratch(&format!("from-3dm.{ext}"));
        write(&mut doc, &path);
        let back = fingerprint(&open(&path), ext);
        let _ = std::fs::remove_file(&path);
        same(&model, &back, &format!("Curva's {ext}"));
    }
}

/// Each object's layer, colour, linetype, name and flags, each layer's settings, and the units:
/// what the sweep checks beyond the geometry in `fingerprint`.
fn attributes(doc: &Document) -> Vec<String> {
    let state = doc.state();
    let mut lines: Vec<String> = doc
        .layers()
        .iter()
        .map(|l| {
            format!(
                "layer {} colour {:?} visible {} locked {} linetype {:?} width {:?}",
                l.name, l.colour, l.visible, l.locked, l.linetype, l.print_width
            )
        })
        .collect();
    for o in &state.objects {
        let layer = doc
            .layers()
            .iter()
            .find(|l| l.id == o.layer)
            .map_or("?", |l| l.name.as_str());
        lines.push(format!(
            "object {} on {layer} colour {:?} linetype {:?} hidden {} locked {} width {:?}",
            o.name, o.colour, o.linetype, o.hidden, o.locked, o.print_width
        ));
    }
    lines.push(format!("units {:?}", state.unit));
    lines.sort();
    lines
}

#[test]
fn sweep_curva_own_file_keeps_geometry_and_attributes() {
    let mut doc = open(&fixture("3dm"));
    let model = fingerprint(&doc, "3dm");
    let model_attrs = attributes(&doc);
    let path = scratch("sweep.curva");
    write(&mut doc, &path);
    let reopened = open(&path);
    let _ = std::fs::remove_file(&path);
    same(
        &model,
        &fingerprint(&reopened, "curva"),
        "Curva's own .curva file",
    );
    same(
        &model_attrs,
        &attributes(&reopened),
        "Curva's own .curva attributes",
    );
}

#[test]
fn sweep_curva_3dm_file_keeps_geometry_and_attributes() {
    let mut doc = open(&fixture("3dm"));
    let model = fingerprint(&doc, "3dm");
    let model_attrs = attributes(&doc);
    let path = scratch("sweep.3dm");
    write(&mut doc, &path);
    let reopened = open(&path);
    let _ = std::fs::remove_file(&path);
    same(&model, &fingerprint(&reopened, "3dm"), "Curva's .3dm file");
    same(
        &model_attrs,
        &attributes(&reopened),
        "Curva's .3dm attributes",
    );
}

/// A stand-in builder: a wall is its path as a polyline, a door a line where it stands. It gives
/// the built copies that the real builder gives, so the file carries the OPO objects.
fn sweep_build(doc: &Document, ids: &[u64]) -> Vec<curva_document::opo::Rebuilt> {
    use curva_document::opo::Rebuilt;
    use curva_kernel::Curve;
    ids.iter()
        .filter_map(|&id| {
            let object = doc.opo_object(id)?;
            if object.opo_type == "IfcWall" {
                let path = object.inputs.get("path")?.clone();
                let shape = Shape::Curve(Curve::polyline(path, false).ok()?);
                return Some(Rebuilt {
                    object: id,
                    key: format!("wall {id}"),
                    shapes: Some(vec![shape]),
                    placement: Some(curva_document::PLACED_AS_IS),
                    opo_type: None,
                    plan: None,
                });
            }
            let at = [2000.0, 0.0, 0.0];
            let shape = Shape::Curve(Curve::line(at, [at[0], at[1], at[2] + 1.0]).ok()?);
            Some(Rebuilt {
                object: id,
                key: "door 900".to_owned(),
                shapes: doc.built_copy("door 900").is_none().then(|| vec![shape]),
                placement: None,
                opo_type: None,
                plan: None,
            })
        })
        .collect()
}

/// Curva's own data, as a model that uses it: levels, an OPO wall with its door and a group.
fn curvas_own_model() -> Document {
    let mut doc = curva_formats::new_document();
    doc.set_opo_builder(Some(sweep_build));
    doc.add_level("Ground", 0.0);
    doc.add_level("First", 3000.0);
    for (key, bytes) in [
        ("IfcWall", &b"wall type"[..]),
        ("door-single-swing", &b"door type"[..]),
    ] {
        doc.add_opo_type(curva_document::opo::OpoType {
            key: key.to_owned(),
            bytes: std::sync::Arc::from(bytes),
        });
    }
    let wall = doc.add_opo(
        curva_document::opo::OpoObject::new("IfcWall")
            .with_input("path", vec![[0.0; 3], [5000.0, 0.0, 0.0]]),
    );
    doc.add_opo(
        curva_document::opo::OpoObject::new("door-single-swing")
            .hosted(curva_document::opo::Host::new(wall, 2000.0)),
    );
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    doc.add_to_group(&ids, "Group A");
    doc.refresh_history();
    doc
}

/// Curva's own data as a sorted list: each level, each OPO object with its type, inputs and host,
/// and each object's group.
fn own_data(doc: &Document) -> Vec<String> {
    let state = doc.state();
    let mut lines: Vec<String> = state
        .levels
        .highest_first()
        .iter()
        .map(|l| format!("level {} at {}", l.name, l.elevation))
        .collect();
    for o in &state.objects {
        if let Some(opo) = doc.opo_object(o.id) {
            lines.push(format!(
                "opo {} inputs {:?} host {:?}",
                opo.opo_type, opo.inputs, opo.host
            ));
        }
        lines.push(format!("object {} in group {:?}", o.id, o.group));
    }
    lines.sort();
    lines
}

#[test]
fn sweep_curvas_own_data_keeps_levels_opo_objects_and_groups() {
    let mut doc = curvas_own_model();
    let model = own_data(&doc);
    let model_geometry = fingerprint(&doc, "curva");
    let path = scratch("own.curva");
    write(&mut doc, &path);
    let reopened = open(&path);
    let _ = std::fs::remove_file(&path);
    same(&own_data(&reopened), &model, "Curva's own data in .curva");
    same(
        &model_geometry,
        &fingerprint(&reopened, "curva"),
        "geometry in .curva",
    );
}
