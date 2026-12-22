//! Writes one small model in every format Curva writes, for Rhino 8 to open and check (the
//! expected contents are in `check/rhino-round-trip`'s README). It runs only when
//! `CURVA_RHINO_SET_DIR` names a folder, so normal test runs write nothing.

use curva_document::annotation::{
    Annotation, AnnotationStyle, Dimension, DimensionKind, Hatch, Text, TextAlign,
};
use curva_document::blocks::Placement;
use curva_document::opo::{OpoObject, OpoType, PATH, Rebuilt};
use curva_document::{Document, Shape};
use curva_kernel::{Body, Curve};
use curva_mesh::{Mesh, SubD};
use std::path::Path;
use std::sync::Arc;

const WALL: &str = "IfcWall";

/// A stand-in for `curva-architecture`: a wall is built where it stands, as its path.
fn build(doc: &Document, ids: &[u64]) -> Vec<Rebuilt> {
    ids.iter()
        .filter_map(|&id| {
            let object = doc.opo_object(id)?;
            let path = object.inputs.get(PATH)?.clone();
            Some(Rebuilt {
                object: id,
                key: format!("wall {id}"),
                shapes: Some(vec![Shape::Curve(Curve::polyline(path, false).ok()?)]),
                placement: Some(curva_document::blocks::PLACED_AS_IS),
                opo_type: None,
                plan: None,
            })
        })
        .collect()
}

fn move_by(x: f64, y: f64, z: f64) -> Placement {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [x, y, z, 1.0],
    ]
}

fn square(x0: f64, y0: f64, side: f64) -> Curve {
    Curve::polyline(
        vec![
            [x0, y0, 0.0],
            [x0 + side, y0, 0.0],
            [x0 + side, y0 + side, 0.0],
            [x0, y0 + side, 0.0],
        ],
        true,
    )
    .unwrap()
}

#[test]
fn the_rhino_round_trip_set_is_written_when_asked() {
    let Some(dir) = std::env::var_os("CURVA_RHINO_SET_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).unwrap();
    let mut doc = Document::default();
    doc.set_opo_builder(Some(build));
    doc.add_opo_type(OpoType {
        key: WALL.to_owned(),
        bytes: Arc::from(&b"wall type"[..]),
    });

    // Three layers with colours.
    let walls = doc.add_layer("Walls".to_owned());
    doc.set_layer_colour(walls, [1.0, 0.0, 0.0]);
    let solids = doc.add_layer("Solids".to_owned());
    doc.set_layer_colour(solids, [0.0, 0.8, 0.0]);
    let notes = doc.add_layer("Notes".to_owned());
    doc.set_layer_colour(notes, [0.0, 0.0, 1.0]);

    // A solid, a mesh (tetrahedron) and a SubD (cube cage).
    doc.add_shape_on(
        Shape::Body(Body::cuboid([0.0; 3], [1000.0; 3]).unwrap()),
        Some(solids),
    );
    let tetra = Mesh::new(
        vec![
            [3000.0, 0.0, 0.0],
            [4000.0, 0.0, 0.0],
            [3500.0, 1000.0, 0.0],
            [3500.0, 500.0, 1000.0],
        ],
        &[[0u32, 1, 2], [0, 1, 3], [1, 2, 3], [0, 2, 3]],
    )
    .unwrap();
    doc.add_shape_on(Shape::Mesh(tetra), Some(solids));
    let cube_vertices = vec![
        [5000.0, 0.0, 0.0],
        [6000.0, 0.0, 0.0],
        [6000.0, 1000.0, 0.0],
        [5000.0, 1000.0, 0.0],
        [5000.0, 0.0, 1000.0],
        [6000.0, 0.0, 1000.0],
        [6000.0, 1000.0, 1000.0],
        [5000.0, 1000.0, 1000.0],
    ];
    let cube_faces = [
        [0u32, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ];
    let cage = Mesh::new(cube_vertices, &cube_faces).unwrap();
    doc.add_shape_on(Shape::SubD(SubD::new(cage)), Some(solids));

    // Three curves: a line, an arc and a spline.
    doc.add_shape_on(
        Shape::Curve(Curve::line([0.0, -2000.0, 0.0], [1000.0, -2000.0, 0.0]).unwrap()),
        Some(notes),
    );
    doc.add_shape_on(
        Shape::Curve(
            Curve::arc(
                [2000.0, -2000.0, 0.0],
                [3000.0, -2000.0, 0.0],
                [2000.0, -1000.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            )
            .unwrap(),
        ),
        Some(notes),
    );
    doc.add_shape_on(
        Shape::Curve(
            Curve::interpolated(
                vec![
                    [4000.0, -2000.0, 0.0],
                    [4500.0, -1500.0, 0.0],
                    [5000.0, -2000.0, 0.0],
                    [5500.0, -1200.0, 0.0],
                ],
                false,
            )
            .unwrap(),
        ),
        Some(notes),
    );

    // A block "Pin" (a circle and a line), placed twice; a block "Post" holding a Pin and a line,
    // placed once, so Pin is nested.
    let pin_circle = doc.add_shape_on(
        Shape::Curve(Curve::circle([0.0; 3], 100.0).unwrap()),
        Some(notes),
    );
    let pin_line = doc.add_shape_on(
        Shape::Curve(Curve::line([0.0, 0.0, 0.0], [0.0, 300.0, 0.0]).unwrap()),
        Some(notes),
    );
    // define_block also places an instance where the objects were: that instance goes into Post.
    let (pin, pin_at_origin) =
        doc.define_block("Pin".to_owned(), [0.0; 3], &[pin_circle, pin_line]);
    doc.insert_block(pin, move_by(-4000.0, 4000.0, 0.0));
    doc.insert_block(pin, move_by(-4000.0, 5000.0, 0.0));
    // Post holds the Pin instance from above and a line; define_block places Post where they were.
    let post_line = doc.add_shape_on(
        Shape::Curve(Curve::line([0.0, 0.0, 0.0], [400.0, 0.0, 0.0]).unwrap()),
        Some(notes),
    );
    let (post, _post_at_origin) =
        doc.define_block("Post".to_owned(), [0.0; 3], &[post_line, pin_at_origin]);
    let _ = post;

    // A hatch, a text with a style, and a horizontal dimension.
    let style = doc.add_annotation_style(AnnotationStyle {
        id: 0,
        name: "Plans".to_owned(),
        font: Some("Arial".to_owned()),
        text_height: 250.0,
        imperial: false,
        arrow_size: Some(100.0),
        extension_offset: Some(50.0),
        extension_extension: Some(100.0),
        text_gap: Some(50.0),
        linear_resolution: Some(1),
    });
    doc.add_shape_on(
        Shape::Annotation(Annotation::Hatch(Hatch {
            loops: vec![square(7000.0, 0.0, 1000.0)],
            pattern: "ANSI31".to_owned(),
            scale: 1.0,
            rotation: 0.0,
            base: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        })),
        Some(notes),
    );
    doc.add_shape_on(
        Shape::Annotation(Annotation::Text(Text {
            content: "Curva round trip".to_owned(),
            origin: [0.0, -500.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::Left,
            style,
        })),
        Some(notes),
    );
    doc.add_shape_on(
        Shape::Annotation(Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0; 3],
            second: [1000.0, 0.0, 0.0],
            line: [0.0, -800.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style,
            text: None,
        })),
        Some(notes),
    );

    // One wall (a stand-in: its path, built as it stands), on the Walls layer.
    let path = vec![[0.0, 8000.0, 0.0], [4000.0, 8000.0, 0.0]];
    doc.add_opo(OpoObject::new(WALL).with_input(PATH, path));
    doc.refresh_history();

    let formats = curva_formats::all();
    doc.set_formats(Arc::clone(&formats));
    let targets: [(&str, Option<f64>); 6] = [
        ("rhino-set.3dm", None),
        ("rhino-set-dwg2000.dwg", Some(0.0)),
        ("rhino-set-dwg2013.dwg", Some(4.0)),
        ("rhino-set.dxf", None),
        ("rhino-set.stp", None),
        ("rhino-set.obj", None),
    ];
    for (name, dwg_version) in targets {
        let path = dir.join(name);
        if let Some(index) = dwg_version {
            doc.remember("dwg.version", index);
        }
        let format = formats.of(&path).expect("a format for the file");
        let written = match format.save {
            Some(save) => save(&mut doc, &path, name),
            None => (format.export.expect("writes files"))(&doc, None, &path, name),
        };
        match written {
            Ok(done) => println!("{name}: {:?}", done.args),
            Err(error) => println!("{name}: NOT WRITTEN: {error}"),
        }
    }
}
