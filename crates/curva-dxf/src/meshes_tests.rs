use super::*;
use crate::{Format, export, import, read};
use acadrust::entities::{Face3D, PolygonMeshFlags, PolygonMeshVertex};
use acadrust::types::Vector3;
use curva_document::Document;
use curva_mesh::{Attribute, Frame};

/// A model of one mesh on layer "Mesh", in `colour` when given.
fn model(mesh: Mesh, colour: Option<[f32; 3]>) -> Document {
    let mut doc = Document::default();
    let layer = doc.add_layer("Mesh".to_owned());
    let id = doc.add_shape_on(Shape::Mesh(mesh), Some(layer));
    doc.set_colour(&[id], colour);
    doc
}

/// The polyface meshes a model goes out as.
fn written(doc: &Document, format: Format) -> Vec<PolyfaceMesh> {
    let (bytes, report) = export(doc, None, format).unwrap();
    assert!(report.skipped.is_empty(), "{report:?}");
    read(&bytes, format)
        .unwrap()
        .entities()
        .filter_map(|e| match e {
            EntityType::PolyfaceMesh(p) => Some(p.clone()),
            _ => None,
        })
        .collect()
}

/// A polyface's points and faces as written.
fn records(p: &PolyfaceMesh) -> (Vec<P>, Vec<[i16; 4]>) {
    (
        p.vertices.iter().map(|v| p3(&v.location)).collect(),
        p.faces
            .iter()
            .map(|f| [f.index1, f.index2, f.index3, f.index4])
            .collect(),
    )
}

/// The meshes a model's file comes back as.
fn reread(doc: &Document, format: Format) -> Vec<Mesh> {
    let (bytes, _) = export(doc, None, format).unwrap();
    let mut back = Document::default();
    import(&read(&bytes, format).unwrap(), &mut back);
    meshes_of(&back)
}

fn meshes_of(doc: &Document) -> Vec<Mesh> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Mesh(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

/// Each face's corners as places.
fn face_points(mesh: &Mesh) -> Vec<Vec<P>> {
    mesh.faces()
        .map(|f| f.iter().map(|&v| mesh.vertices()[v as usize]).collect())
        .collect()
}

/// The layer of each VERTEX record in a DXF file's text.
fn record_layers(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut layers = Vec::new();
    let mut in_vertex = false;
    for pair in lines.chunks(2) {
        match pair {
            ["0", kind] => in_vertex = *kind == "VERTEX",
            ["8", layer] if in_vertex => {
                layers.push((*layer).to_owned());
                in_vertex = false;
            }
            _ => {}
        }
    }
    layers
}

/// A grid of 3 × 3 points with three quads and two triangles, as in Rhino's own test mesh.
fn mixed() -> Mesh {
    let points = (0..9)
        .map(|i| [f64::from(i % 3), f64::from(i / 3), 0.0])
        .collect();
    let faces: [&[u32]; 5] = [
        &[0, 1, 4, 3],
        &[1, 2, 5, 4],
        &[3, 4, 7, 6],
        &[4, 5, 8],
        &[4, 8, 7],
    ];
    Mesh::new(points, &faces).unwrap()
}

#[test]
fn a_mesh_goes_out_as_one_polyface_of_its_points_and_faces_as_rhino_writes_it() {
    // Rhino 8's DXF of the same mesh, coloured red (measured): the points in order, quads as they
    // are, a triangle's third corner again as its fourth, the layer and colour on every record.
    let doc = model(mixed(), Some([1.0, 0.0, 0.0]));
    for format in [Format::Dxf, Format::Dwg] {
        let polyfaces = written(&doc, format);
        assert_eq!(polyfaces.len(), 1, "{format:?}");
        let p = &polyfaces[0];
        let (points, faces) = records(p);
        assert_eq!(points, mixed().vertices(), "{format:?}");
        assert_eq!(
            faces,
            [
                [1, 2, 5, 4],
                [2, 3, 6, 5],
                [4, 5, 8, 7],
                [5, 6, 9, 9],
                [5, 9, 8, 8]
            ],
            "{format:?}"
        );
        assert_eq!(p.common.layer, "Mesh");
        if format == Format::Dxf {
            // acadrust reads no layer for a polyface's records, so they are read from the text.
            let (bytes, _) = export(&doc, None, format).unwrap();
            assert_eq!(record_layers(&bytes), ["Mesh"; 14]);
            let red = Some((255, 0, 0));
            assert_eq!(p.common.color.rgb(), red);
            assert!(p.faces.iter().all(|f| f.color.and_then(|c| c.rgb()) == red));
        }
    }
}

#[test]
fn a_point_no_face_uses_goes_out_too_and_comes_back_without_it() {
    // Rhino 8 writes all five points of this mesh (measured) and reads back the four used.
    let points = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [5.0, 5.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let doc = model(Mesh::new(points, &[[0, 1, 3, 4]]).unwrap(), None);
    let (points, faces) = records(&written(&doc, Format::Dxf)[0]);
    assert_eq!(points.len(), 5);
    assert_eq!(faces, [[1, 2, 4, 5]]);
    let back = reread(&doc, Format::Dxf);
    assert_eq!(back[0].vertex_count(), 4);
}

#[test]
fn an_ngon_goes_out_as_its_triangles() {
    let points = (0..6)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::FRAC_PI_3;
            [a.cos(), a.sin(), 0.0]
        })
        .collect();
    let hexagon = Mesh::new(points, &[[0, 1, 2, 3, 4, 5]]).unwrap();
    let (points, faces) = records(&written(&model(hexagon, None), Format::Dxf)[0]);
    assert_eq!(points.len(), 6);
    assert_eq!(faces.len(), 4);
    assert!(faces.iter().all(|f| f[3] == f[2]), "{faces:?}");
}

#[test]
fn a_vertex_whose_corners_differ_goes_out_as_rhinos_points() {
    // Two faces sharing an edge, each with its own normal there: Rhino keeps a point for each.
    let points = vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0]];
    let (a, b) = ([0.0, 0.0, 1.0], [0.0, -0.7, 0.7]);
    let mesh = Mesh::new(points, &[[0, 1, 2], [0, 2, 3]])
        .unwrap()
        .with_normals(Attribute::PerCorner(vec![a, a, a, b, b, b]))
        .unwrap();
    let (points, faces) = records(&written(&model(mesh, None), Format::Dxf)[0]);
    assert_eq!(points.len(), 6);
    assert_eq!(faces, [[1, 3, 4, 4], [2, 5, 6, 6]]);
}

/// A grid of `columns` × `rows` quads, row by row.
fn grid(columns: u32, rows: u32) -> Mesh {
    let n = columns + 1;
    let points = (0..=rows)
        .flat_map(|j| (0..=columns).map(move |i| [f64::from(i), f64::from(j), 0.0]))
        .collect();
    let faces: Vec<[u32; 4]> = (0..rows)
        .flat_map(|j| {
            (0..columns).map(move |i| {
                let a = j * n + i;
                [a, a + 1, a + n + 1, a + n]
            })
        })
        .collect();
    Mesh::new(points, &faces).unwrap()
}

#[test]
fn a_large_mesh_goes_out_in_the_parts_rhino_makes_and_comes_back_as_they_are() {
    // Rhino 8 wrote this 40 401-point grid as three polyfaces (measured).
    let doc = model(grid(200, 200), None);
    let polyfaces = written(&doc, Format::Dxf);
    let sizes: Vec<(usize, usize)> = polyfaces
        .iter()
        .map(|p| (p.vertices.len(), p.faces.len()))
        .collect();
    assert_eq!(sizes, [(16522, 16239), (16522, 16239), (7761, 7522)]);
    // A part's points are the ones its faces use, in order, and its faces keep their places.
    let mesh = grid(200, 200);
    let second = &polyfaces[1];
    let (points, faces) = records(second);
    for (k, face) in faces.iter().enumerate() {
        let old = mesh.face(16239 + k);
        for (corner, &number) in face.iter().enumerate() {
            let at = usize::try_from(number - 1).unwrap();
            assert_eq!(points[at], mesh.vertices()[old[corner] as usize]);
        }
    }
    assert!(
        points
            .windows(2)
            .all(|w| (w[0][1], w[0][0]) < (w[1][1], w[1][0]))
    );
    assert_eq!(reread(&doc, Format::Dxf).len(), 3, "as Rhino reads it");
}

#[test]
fn parts_close_once_their_points_and_faces_pass_rhinos_limit() {
    // Measured in Rhino 8: a strip of quads closes its first part at 21 842 points and 10 920
    // faces, separate triangles at 24 573 points and 8 191 faces.
    let first = |mesh: Mesh| {
        let p = &written(&model(mesh, None), Format::Dxf)[0];
        (p.vertices.len(), p.faces.len())
    };
    assert_eq!(first(grid(12000, 1)), (21842, 10920));
    let points: Vec<P> = (0..30000)
        .map(|k| {
            [
                f64::from(k / 3) + f64::from(k % 3 % 2) / 2.0,
                f64::from(k % 3 / 2),
                0.0,
            ]
        })
        .collect();
    let faces: Vec<[u32; 3]> = (0..10000).map(|t| [3 * t, 3 * t + 1, 3 * t + 2]).collect();
    assert_eq!(first(Mesh::new(points, &faces).unwrap()), (24573, 8191));
}

#[test]
fn a_mesh_box_goes_out_and_comes_back_as_dxf_and_dwg() {
    let mesh = Mesh::mesh_box(&Frame::world(), [2.0; 3], [2, 2, 2]);
    for format in [Format::Dxf, Format::Dwg] {
        let back = reread(&model(mesh.clone(), None), format);
        assert_eq!(back.len(), 1, "{format:?}");
        let mut sent = face_points(&mesh);
        let mut got = face_points(&back[0]);
        sent.sort_by(|a, b| a.partial_cmp(b).unwrap());
        got.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(got, sent, "{format:?}: the same faces");
        assert_eq!(
            back[0].vertex_count(),
            54,
            "{format:?}: its sides still apart"
        );
    }
}

/// A polyface of `points` and 1-based `faces`.
fn polyface_of(points: &[P], faces: &[[i16; 4]]) -> PolyfaceMesh {
    PolyfaceMesh::from_data(
        points.iter().map(|&p| PolyfaceVertex::new(v3(p))).collect(),
        faces
            .iter()
            .map(|&[a, b, c, d]| PolyfaceFace::quad(a, b, c, d))
            .collect(),
    )
}

/// Two quads along the edge x = 0, the second turned up by `degrees`, as in the files Rhino 8
/// read (measured: 22.49° stays welded, 22.5° comes apart).
fn fold(degrees: f64) -> Mesh {
    let (s, c) = degrees.to_radians().sin_cos();
    let points = [
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
        [c, 0.0, s],
        [c, 1.0, s],
    ];
    polyface_in(&polyface_of(&points, &[[1, 2, 3, 4], [2, 5, 6, 3]])).unwrap()
}

#[test]
fn a_polyface_comes_apart_where_it_folds_by_22_5_degrees_or_more() {
    assert_eq!(fold(0.0).vertex_count(), 6);
    assert_eq!(fold(22.49).vertex_count(), 6);
    assert_eq!(fold(22.5).vertex_count(), 8);
    assert_eq!(fold(23.0).vertex_count(), 8);
    // Normals worked out: at a welded fold, the faces' normals summed and made unit.
    let welded = fold(10.0);
    let n = welded.normals().at(usize::MAX, 1).copied().unwrap();
    let half = 5f64.to_radians();
    assert!((n[0] + half.sin()).abs() < 1e-9 && (n[2] - half.cos()).abs() < 1e-9);
}

#[test]
fn faces_already_apart_stay_apart() {
    let points = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let mesh = polyface_in(&polyface_of(&points, &[[1, 2, 3, 4], [5, 6, 7, 8]])).unwrap();
    assert_eq!(mesh.vertex_count(), 8);
}

#[test]
fn a_polyface_reads_negative_corners_and_a_fourth_corner_of_none() {
    // A negative number hides the edge after it; a fourth of 0 makes a triangle.
    let points = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [9.0; 3]];
    let mesh = polyface_in(&polyface_of(&points, &[[1, -2, 3, 0]])).unwrap();
    assert_eq!(mesh.vertex_count(), 3, "the unused point dropped");
    assert_eq!(mesh.face(0), [0, 1, 2]);
}

fn face3d(corners: [[f64; 2]; 4], layer: &str, colour: Color) -> EntityType {
    let [a, b, c, d] = corners.map(|[x, y]| Vector3::new(x, y, 0.0));
    let mut face = Face3D::new(a, b, c, d);
    face.common.layer = layer.to_owned();
    face.common.color = colour;
    EntityType::Face3D(face)
}

#[test]
fn consecutive_3dfaces_are_one_mesh_numbered_as_rhino_reads_them() {
    // Rhino 8 read these three faces as one mesh of 11 points (measured).
    let faces = [
        face3d(
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            "0",
            Color::ByLayer,
        ),
        face3d(
            [[1.0, 0.0], [2.0, 0.0], [1.0, 1.0], [1.0, 1.0]],
            "0",
            Color::ByLayer,
        ),
        face3d(
            [[5.0, 0.0], [6.0, 0.0], [6.0, 1.0], [5.0, 1.0]],
            "0",
            Color::ByLayer,
        ),
    ];
    let run: Vec<&EntityType> = faces.iter().collect();
    let mesh = faces_in(&run).unwrap();
    let flat: Vec<[f64; 2]> = mesh.vertices().iter().map(|p| [p[0], p[1]]).collect();
    assert_eq!(
        flat,
        [
            [0.0, 0.0],
            [0.0, 1.0],
            [2.0, 0.0],
            [5.0, 0.0],
            [6.0, 0.0],
            [6.0, 1.0],
            [5.0, 1.0],
            [1.0, 0.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [1.0, 1.0],
        ]
    );
    let faces: Vec<Vec<u32>> = mesh.faces().map(<[u32]>::to_vec).collect();
    assert_eq!(faces, [vec![0, 8, 9, 1], vec![7, 2, 10], vec![3, 4, 5, 6]]);
}

#[test]
fn a_3dface_run_breaks_at_another_layer_or_colour() {
    // Measured in Rhino 8: faces on layers A, A, B make two meshes; A, B, A three; a red face
    // after one by layer its own.
    let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let red = Color::Index(1);
    let sizes =
        |faces: &[EntityType]| -> Vec<usize> { runs(faces.iter()).iter().map(Vec::len).collect() };
    let on = |layer| face3d(square, layer, Color::ByLayer);
    assert_eq!(sizes(&[on("A"), on("A"), on("B")]), [2, 1]);
    assert_eq!(sizes(&[on("A"), on("B"), on("A")]), [1, 1, 1]);
    assert_eq!(sizes(&[on("0"), face3d(square, "0", red)]), [1, 1]);
    let line = EntityType::Line(acadrust::entities::Line::from_points(
        Vector3::new(0.0, 0.0, 0.0),
        Vector3::new(1.0, 0.0, 0.0),
    ));
    assert_eq!(sizes(&[on("0"), line, on("0")]), [1, 1, 1]);
}

/// A polygon mesh of `m` × `n` points, closed as `flags` says.
fn polygon(points: &[P], m: i16, n: i16, flags: PolygonMeshFlags) -> PolygonMeshEntity {
    let mut mesh = PolygonMeshEntity::new();
    mesh.m_vertex_count = m;
    mesh.n_vertex_count = n;
    mesh.flags = flags | PolygonMeshFlags::POLYGON_MESH;
    mesh.vertices = points
        .iter()
        .map(|&p| PolygonMeshVertex::at(v3(p)))
        .collect();
    mesh
}

#[test]
fn a_polygon_mesh_is_a_quad_per_cell_wrapping_where_it_is_closed() {
    // The square tubes Rhino 8 read (measured), closed in M (4 × 2) and in N (2 × 4).
    let around = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let in_m: Vec<P> = around
        .iter()
        .flat_map(|&[x, y]| [[x, y, 0.0], [x, y, 1.0]])
        .collect();
    let tube = polygon_mesh_in(&polygon(&in_m, 4, 2, PolygonMeshFlags::CLOSED_M)).unwrap();
    let expected_m: Vec<Vec<P>> = (0..4)
        .map(|m| {
            [2 * m, 2 * m + 1, (2 * m + 3) % 8, (2 * m + 2) % 8]
                .map(|k| in_m[k])
                .to_vec()
        })
        .collect();
    assert_eq!(face_points(&tube), expected_m);
    assert_eq!(tube.vertex_count(), 16, "apart at its four folds");
    let in_n: Vec<P> = [0.0, 1.0]
        .iter()
        .flat_map(|&z| around.iter().map(move |&[x, y]| [x, y, z]))
        .collect();
    let tube = polygon_mesh_in(&polygon(&in_n, 2, 4, PolygonMeshFlags::CLOSED_N)).unwrap();
    let expected_n: Vec<Vec<P>> = (0..4)
        .map(|n| {
            [n, (n + 1) % 4, (n + 1) % 4 + 4, n + 4]
                .map(|k| in_n[k])
                .to_vec()
        })
        .collect();
    assert_eq!(face_points(&tube), expected_n);
}

/// A box, a sphere and an open surface go out as meshes on their own layers and come back with
/// the bounds they had, to within the facets of their mesh, and on the same layers.
#[test]
fn surfaces_and_solids_go_out_as_meshes_with_their_bounds_and_layers() {
    let mut doc = Document::default();
    let solids = doc.add_layer("Solids".to_owned());
    let surfaces = doc.add_layer("Surfaces".to_owned());
    let line = |a: P, b: P| curva_kernel::Curve::line(a, b).unwrap();
    let sheet = curva_kernel::Body::lofted(
        &[
            line([0.0, 0.0, 0.0], [4.0, 0.0, 0.0]),
            line([0.0, 3.0, 1.0], [4.0, 3.0, 2.0]),
        ],
        false,
    )
    .unwrap();
    let sources = [
        (
            curva_kernel::Body::cuboid([0.0; 3], [2.0, 3.0, 4.0]).unwrap(),
            solids,
        ),
        (
            curva_kernel::Body::sphere([10.0, 0.0, 0.0], 2.0).unwrap(),
            solids,
        ),
        (sheet, surfaces),
    ];
    for (body, layer) in &sources {
        doc.add_shape_on(Shape::Body(body.clone()), Some(*layer));
    }
    for format in [Format::Dxf, Format::Dwg] {
        let (bytes, report) = export(&doc, None, format).unwrap();
        assert!(report.skipped.is_empty(), "{format:?}: {report:?}");
        assert_eq!(
            report.brought,
            vec![("surfaces and solids written as meshes".to_owned(), 3)],
            "{format:?}"
        );
        let mut back = Document::default();
        import(&read(&bytes, format).unwrap(), &mut back);
        let objects = &back.state().objects;
        assert_eq!(objects.len(), 3, "{format:?}");
        for ((body, layer), object) in sources.iter().zip(objects) {
            let (low, high) = body.bounds().unwrap();
            let (got_low, got_high) = object.shape.bounds().unwrap();
            let size = (0..3).map(|a| high[a] - low[a]).fold(0.0, f64::max);
            for axis in 0..3 {
                assert!(
                    (low[axis] - got_low[axis]).abs() <= 0.02 * size,
                    "{format:?}"
                );
                assert!(
                    (high[axis] - got_high[axis]).abs() <= 0.02 * size,
                    "{format:?}"
                );
            }
            assert_eq!(
                back.state().layer_path(object.layer),
                doc.state().layer_path(*layer),
                "{format:?}"
            );
        }
    }
}

#[test]
fn a_subd_goes_out_as_its_mesh() {
    // curva3d/curva#1275: a SubD was left out of DXF and DWG files.
    let cage = Mesh::mesh_box(&curva_mesh::Frame::world(), [2.0, 3.0, 4.0], [1, 1, 1]);
    let mut doc = Document::default();
    doc.add_shape(Shape::SubD(curva_mesh::SubD::new(cage)));
    for format in [Format::Dxf, Format::Dwg] {
        let (bytes, report) = export(&doc, None, format).unwrap();
        assert!(report.skipped.is_empty(), "{format:?}: {report:?}");
        assert_eq!(
            report.brought,
            vec![("SubDs written as meshes".to_owned(), 1)],
            "{format:?}"
        );
        let mut back = Document::default();
        import(&read(&bytes, format).unwrap(), &mut back);
        let objects = &back.state().objects;
        assert_eq!(objects.len(), 1, "{format:?}");
        let mesh = objects[0].shape.mesh().unwrap();
        assert!(mesh.face_count() > 6, "{format:?}: the smooth surface");
    }
}
