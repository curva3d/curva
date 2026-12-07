use crate::{Attribute, Mesh, Point};

/// Rhino's measuring prism: a hexagon of radius 1, 2 high, its sides quads and its caps fans
/// of triangles about their centres, every face with points of its own (60 points).
fn prism() -> Mesh {
    let ring: Vec<(f64, f64)> = (0..6)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::PI / 3.0;
            (a.cos(), a.sin())
        })
        .collect();
    let mut points: Vec<Point> = Vec::new();
    let mut faces: Vec<Vec<u32>> = Vec::new();
    let mut add = |face: &[Point]| {
        let start = u32::try_from(points.len()).unwrap();
        points.extend_from_slice(face);
        faces.push((start..start + u32::try_from(face.len()).unwrap()).collect());
    };
    for k in 0..6 {
        let (a, b) = (ring[k], ring[(k + 1) % 6]);
        add(&[
            [a.0, a.1, 0.0],
            [b.0, b.1, 0.0],
            [b.0, b.1, 2.0],
            [a.0, a.1, 2.0],
        ]);
        add(&[[0.0, 0.0, 2.0], [a.0, a.1, 2.0], [b.0, b.1, 2.0]]);
        add(&[[0.0, 0.0, 0.0], [b.0, b.1, 0.0], [a.0, a.1, 0.0]]);
    }
    Mesh::new(points, &faces).unwrap()
}

#[test]
fn the_prism_welds_as_in_rhino_8() {
    for (angle, points) in [
        (0.0, 38),
        (22.5, 38),
        (59.0, 38),
        (61.0, 26),
        (89.0, 26),
        (91.0, 14),
        (180.0, 14),
    ] {
        let (welded, removed) = prism().welded_by_angle(angle).unwrap();
        assert_eq!(welded.vertex_count(), points, "at {angle}°");
        assert_eq!(removed, 60 - points);
    }
}

#[test]
fn a_welded_mesh_is_left_as_it_was() {
    let (welded, _) = prism().welded_by_angle(180.0).unwrap();
    let (again, removed) = welded.welded_by_angle(180.0).unwrap();
    assert_eq!(removed, 0);
    assert_eq!(again, welded);
}

#[test]
fn faces_touching_at_one_point_stay_apart() {
    let points = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, -1.0, 0.0],
    ];
    let bow_tie = Mesh::new(points, &[[0, 1, 2], [3, 4, 5]]).unwrap();
    assert_eq!(bow_tie.welded_by_angle(180.0).unwrap().1, 0);
}

/// Rhino 8's two triangles of a square, apart along the diagonal, with texture coordinates and
/// colours per point.
#[test]
fn two_triangles_join_and_average_as_in_rhino_8() {
    let points = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let texture = vec![
        [0.0, 0.0],
        [0.5, 0.0],
        [0.0, 0.5],
        [0.6, 0.1],
        [1.0, 1.0],
        [0.1, 0.6],
    ];
    let bytes: [[f32; 3]; 6] = [
        [255.0, 0.0, 0.0],
        [0.0, 255.0, 0.0],
        [0.0, 0.0, 255.0],
        [10.0, 20.0, 30.0],
        [40.0, 50.0, 60.0],
        [70.0, 80.0, 90.0],
    ];
    let square = Mesh::new(points, &[[0, 1, 2], [3, 4, 5]])
        .unwrap()
        .with_texture(Attribute::PerVertex(texture))
        .unwrap()
        .with_colours(Attribute::PerVertex(
            bytes.iter().map(|c| c.map(|x| x / 255.0)).collect(),
        ))
        .unwrap();
    let (welded, removed) = square.welded_by_angle(10.0).unwrap();
    assert_eq!(removed, 2);
    // Rhino keeps points 0, 3, 4 and 5, in that order.
    let faces: Vec<&[u32]> = welded.faces().collect();
    assert_eq!(faces, [&[0, 1, 3][..], &[1, 2, 3][..]]);
    let Attribute::PerVertex(t) = welded.texture() else {
        panic!("texture per point")
    };
    let rhino_t = [[0.0, 0.0], [0.55, 0.05], [1.0, 1.0], [0.05, 0.55]];
    for (got, want) in t.iter().zip(rhino_t) {
        assert!((got[0] - want[0]).abs() < 1e-9 && (got[1] - want[1]).abs() < 1e-9);
    }
    // Rhino's colours are whole bytes: 137.5 shows as 138.
    let Attribute::PerVertex(c) = welded.colours() else {
        panic!("colours per point")
    };
    let rhino_c = [
        [255.0, 0.0, 0.0],
        [5.0, 138.0, 15.0],
        [40.0, 50.0, 60.0],
        [35.0, 40.0, 173.0],
    ];
    for (got, want) in c.iter().zip(rhino_c) {
        for i in 0..3 {
            assert!((got[i] * 255.0 - want[i]).abs() <= 0.51, "{got:?} {want:?}");
        }
    }
}

/// Rhino 8's tilted fan of six triangles about (0, 0, 0.1), every face on points of its own.
fn tilted_fan() -> Mesh {
    let ring: [Point; 6] = [
        [1.0, 0.0, 0.0],
        [0.75, 1.299, 0.2],
        [-0.4, 0.6928, -0.1],
        [-1.2, 0.0, 0.3],
        [-0.5, -0.866, 0.0],
        [0.65, -1.1258, -0.2],
    ];
    let mut points = Vec::new();
    for k in 0..6 {
        points.extend([[0.0, 0.0, 0.1], ring[k], ring[(k + 1) % 6]]);
    }
    let faces: Vec<[u32; 3]> = (0..6u32).map(|k| [3 * k, 3 * k + 1, 3 * k + 2]).collect();
    // Rhino stored each face's normal at its points.
    let face: [Point; 6] = [
        [0.0986, -0.1329, 0.9862],
        [-0.3004, 0.1004, 0.9485],
        [0.1537, 0.3549, 0.9222],
        [0.1609, -0.2044, 0.9656],
        [0.1274, -0.1861, 0.9742],
        [0.0974, -0.2034, 0.9742],
    ];
    let normals = Attribute::PerVertex(face.iter().flat_map(|&n| [n; 3]).collect());
    Mesh::new(points, &faces)
        .unwrap()
        .with_normals(normals)
        .unwrap()
}

/// Each point with its normal, sorted, to compare with Rhino's whatever the numbering.
fn shading(mesh: &Mesh) -> Vec<[f64; 6]> {
    let Attribute::PerVertex(normals) = mesh.normals() else {
        panic!("normals per point")
    };
    let mut rows: Vec<[f64; 6]> = mesh
        .vertices()
        .iter()
        .zip(normals)
        .map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2]])
        .collect();
    rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
    rows
}

fn assert_shading(mesh: &Mesh, rhino: &[[f64; 6]]) {
    let mut rhino = rhino.to_vec();
    rhino.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let got = shading(mesh);
    assert_eq!(got.len(), rhino.len());
    for (g, r) in got.iter().zip(&rhino) {
        assert!(
            g.iter().zip(r).all(|(a, b)| (a - b).abs() < 6e-5),
            "{g:?} against Rhino's {r:?}"
        );
    }
}

#[test]
fn a_fan_joined_in_turn_shades_as_in_rhino_8() {
    // Round the fan the middle leans to the later faces; the last place, between faces 4
    // and 5, joins without averaging.
    let (welded, removed) = tilted_fan().welded_by_angle(180.0).unwrap();
    assert_eq!(removed, 11);
    assert_shading(
        &welded,
        &[
            [0.75, 1.299, 0.2, -0.1037, -0.0167, 0.9945],
            [-0.4, 0.6928, -0.1, -0.0760, 0.2358, 0.9688],
            [-1.2, 0.0, 0.3, 0.1639, 0.0784, 0.9834],
            [-0.5, -0.866, 0.0, 0.1442, -0.1953, 0.9701],
            [0.0, 0.0, 0.1, 0.1116, -0.1035, 0.9883],
            [0.65, -1.1258, -0.2, 0.0974, -0.2034, 0.9742],
            [1.0, 0.0, 0.0, 0.0981, -0.1682, 0.9809],
        ],
    );
}

#[test]
fn a_fan_joined_in_part_shades_as_in_rhino_8() {
    // At 15° faces 1 and 2 stay apart and keep their normals; the others join.
    let (welded, removed) = tilted_fan().welded_by_angle(15.0).unwrap();
    assert_eq!(removed, 6);
    let mut rows = vec![
        [0.75, 1.299, 0.2, 0.0986, -0.1329, 0.9862],
        [0.0, 0.0, 0.1, -0.3004, 0.1004, 0.9485],
        [0.75, 1.299, 0.2, -0.3004, 0.1004, 0.9485],
        [-0.4, 0.6928, -0.1, -0.3004, 0.1004, 0.9485],
        [0.0, 0.0, 0.1, 0.1537, 0.3549, 0.9222],
        [-0.4, 0.6928, -0.1, 0.1537, 0.3549, 0.9222],
        [-1.2, 0.0, 0.3, 0.1537, 0.3549, 0.9222],
        [-1.2, 0.0, 0.3, 0.1609, -0.2044, 0.9656],
        [-0.5, -0.866, 0.0, 0.1442, -0.1953, 0.9701],
        [0.0, 0.0, 0.1, 0.1212, -0.1818, 0.9758],
        [0.65, -1.1258, -0.2, 0.0974, -0.2034, 0.9742],
        [1.0, 0.0, 0.0, 0.0981, -0.1682, 0.9809],
    ];
    rows.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_shading(&welded, &rows);
}
