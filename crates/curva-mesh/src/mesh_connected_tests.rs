//! Tests of ExtractConnectedMeshFaces's geometry (`mesh_connected.rs`), each case as Rhino 8 did
//! it on 6 December 2026 unless it says otherwise.

use super::*;
use crate::Attribute;

/// Quads along a profile in the x-z plane, one unit across in y: points 2k and 2k + 1 are profile
/// point k at y = 0 and y = 1, and face k is (2k, 2k + 2, 2k + 3, 2k + 1).
fn strip(profile: &[[f64; 2]]) -> Mesh {
    let points = profile
        .iter()
        .flat_map(|&[x, z]| [[x, 0.0, z], [x, 1.0, z]])
        .collect();
    let faces: Vec<[u32; 4]> = (0..index(profile.len()) - 1)
        .map(|k| [2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1])
        .collect();
    Mesh::new(points, &faces).unwrap()
}

/// Round a circle of radius 3 from 0 to 120 degrees, turning 20 degrees at each point.
fn arc() -> Vec<[f64; 2]> {
    (0..7)
        .map(|k| {
            let a = f64::from(20 * k).to_radians();
            [3.0 * a.cos(), 3.0 * a.sin()]
        })
        .collect()
}

/// The arc's strip with each face on points of its own.
fn arc_apart() -> Mesh {
    let mut points = Vec::new();
    let mut faces = Vec::new();
    for pair in arc().windows(2) {
        let ([x0, z0], [x1, z1]) = (pair[0], pair[1]);
        let first = index(points.len());
        points.extend([[x0, 0.0, z0], [x1, 0.0, z1], [x1, 1.0, z1], [x0, 1.0, z0]]);
        faces.push([first, first + 1, first + 2, first + 3]);
    }
    Mesh::new(points, &faces).unwrap()
}

/// Flat, flat, straight up, flat and flat.
fn steps() -> Mesh {
    strip(&[
        [0.0, 0.0],
        [1.0, 0.0],
        [2.0, 0.0],
        [2.0, 1.0],
        [3.0, 1.0],
        [4.0, 1.0],
    ])
}

/// Unit sides heading 0, 30, 35, 40, 45 and 75 degrees up, so bent 30, 5, 5, 5 and 30 degrees.
fn fan() -> Mesh {
    let mut profile = vec![[0.0, 0.0]];
    for degrees in [0.0_f64, 30.0, 35.0, 40.0, 45.0, 75.0] {
        let [x, z] = profile[profile.len() - 1];
        let a = degrees.to_radians();
        profile.push([x + a.cos(), z + a.sin()]);
    }
    strip(&profile)
}

/// Points (x, j, z) for each pair of `x` and `z` and each row j up to `rows`, numbered row by row,
/// and a quad on each square of them, numbered row by row, counter-clockwise seen from above.
fn grid(x: &[f64], z: &[f64], rows: u32) -> (Vec<Point>, Vec<Vec<u32>>) {
    let points = (0..=rows)
        .flat_map(|j| x.iter().zip(z).map(move |(&x, &z)| [x, f64::from(j), z]))
        .collect();
    let n = index(x.len());
    let faces = (0..rows)
        .flat_map(|j| {
            (0..n - 1).map(move |i| {
                let a = j * n + i;
                vec![a, a + 1, a + n + 1, a + n]
            })
        })
        .collect();
    (points, faces)
}

/// A 3 by 3 grid bent up 30 degrees along its last column.
fn bent_grid() -> Mesh {
    let (s, c) = 30_f64.to_radians().sin_cos();
    let (points, faces) = grid(&[0.0, 1.0, 2.0, 2.0 + c], &[0.0, 0.0, 0.0, s], 3);
    Mesh::new(points, &faces).unwrap()
}

/// A flat grid whose faces numbered `raised` are lifted half a unit onto points of their own,
/// numbered after the grid's.
fn holed(columns: u32, rows: u32, raised: &[usize]) -> Mesh {
    let x: Vec<f64> = (0..=columns).map(f64::from).collect();
    let (mut points, mut faces) = grid(&x, &vec![0.0; x.len()], rows);
    for &f in raised {
        let first = index(points.len());
        let lifted: Vec<Point> = faces[f]
            .iter()
            .map(|&v| {
                let [x, y, _] = points[v as usize];
                [x, y, 0.5]
            })
            .collect();
        points.extend(lifted);
        faces[f] = (first..first + 4).collect();
    }
    Mesh::new(points, &faces).unwrap()
}

/// A 3 by 3 grid round a hole, its middle face lifted away.
fn ring() -> Mesh {
    holed(3, 3, &[4])
}

/// A 5 by 3 grid round two holes, its faces 6 and 8 lifted away.
fn two_holes() -> Mesh {
    holed(5, 3, &[6, 8])
}

/// Every face of the grid round two holes but the lifted ones.
fn round_two_holes() -> Vec<usize> {
    (0..15).filter(|f| ![6, 8].contains(f)).collect()
}

/// Two quads touching only at the point (1, 1, 0), the second tilted 30 degrees.
fn bowtie() -> Mesh {
    let (s, c) = 30_f64.to_radians().sin_cos();
    let points = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0 + c, 1.0, s],
        [1.0 + c, 2.0, s],
        [1.0, 2.0, 0.0],
    ];
    Mesh::new(points, &[[0, 1, 2, 3], [2, 4, 5, 6]]).unwrap()
}

fn all(n: usize) -> Vec<usize> {
    (0..n).collect()
}

fn quads(list: &[[u32; 4]]) -> Vec<Vec<u32>> {
    list.iter().map(|q| q.to_vec()).collect()
}

/// Which point of `whole` each of `points` is.
fn old_points(whole: &Mesh, points: &[Point]) -> Vec<u32> {
    points
        .iter()
        .map(|p| index(whole.vertices().iter().position(|q| q == p).unwrap()))
        .collect()
}

/// A part's points, as the points of `whole` they are, and its faces.
fn described(whole: &Mesh, part: &Mesh) -> (Vec<u32>, Vec<Vec<u32>>) {
    let faces = part.faces().map(<[u32]>::to_vec).collect();
    (old_points(whole, part.vertices()), faces)
}

/// Whether each point of `part` has the normal its point of `whole` has.
fn normals_carried(whole: &Mesh, part: &Mesh) -> bool {
    let (Attribute::PerVertex(all), Attribute::PerVertex(own)) = (whole.normals(), part.normals())
    else {
        return false;
    };
    let old = old_points(whole, part.vertices());
    old.len() == own.len() && old.iter().zip(own).all(|(&v, n)| all[v as usize] == *n)
}

/// The border of `faces` as the points of `mesh` along each loop, every loop closed.
fn loops(mesh: &Mesh, faces: &[usize]) -> Vec<Vec<u32>> {
    mesh.face_set_border(faces)
        .into_iter()
        .map(|(points, closed)| {
            assert!(closed);
            old_points(mesh, &points)
        })
        .collect()
}

#[test]
fn faces_spread_across_bends_gentler_than_the_angle() {
    // Bent 20 degrees at each edge, from face 2: 10 degrees keeps to it, 30 takes the strip.
    let arc = strip(&arc());
    assert_eq!(arc.connected_faces(&[2], 10.0, false), vec![2]);
    assert_eq!(arc.connected_faces(&[2], 30.0, false), all(6));
    // Bent 30, 5, 5, 5 and 30 degrees, from face 3: the gentle run, past faces far from face 3.
    assert_eq!(fan().connected_faces(&[3], 10.0, false), vec![1, 2, 3, 4]);
}

#[test]
fn greater_than_crosses_only_sharper_bends() {
    // From the flat before the riser: up the riser and onto the next flat, no further.
    assert_eq!(steps().connected_faces(&[1], 45.0, true), vec![1, 2, 3]);
}

#[test]
fn an_angle_of_zero_takes_every_connected_face_either_way() {
    assert_eq!(bent_grid().connected_faces(&[4], 0.0, false), all(9));
    assert_eq!(steps().connected_faces(&[1], 0.0, true), all(5));
}

#[test]
fn faces_apart_along_an_edge_join_but_faces_touching_at_a_point_do_not() {
    assert_eq!(arc_apart().connected_faces(&[2], 30.0, false), all(6));
    assert_eq!(bowtie().connected_faces(&[0], 0.0, false), vec![0]);
    let round_hole = vec![0, 1, 2, 3, 5, 6, 7, 8];
    assert_eq!(ring().connected_faces(&[0], 0.0, false), round_hole);
    assert_eq!(
        two_holes().connected_faces(&[0], 0.0, false),
        round_two_holes()
    );
}

#[test]
fn the_faces_taken_number_their_points_as_they_first_use_them() {
    let arc = strip(&arc()).with_rebuilt_normals();
    let (taken, rest) = arc.split_off_connected(&[2]);
    assert_eq!(
        described(&arc, &taken),
        (vec![4, 6, 7, 5], quads(&[[0, 1, 2, 3]]))
    );
    let others = quads(&[
        [0, 2, 3, 1],
        [2, 4, 5, 3],
        [6, 8, 9, 7],
        [8, 10, 11, 9],
        [10, 12, 13, 11],
    ]);
    assert_eq!(described(&arc, &rest), ((0..14).collect(), others));
    assert!(normals_carried(&arc, &taken) && normals_carried(&arc, &rest));
    let steps = steps();
    let (taken, rest) = steps.split_off_connected(&[1, 2, 3]);
    let three = quads(&[[0, 1, 2, 3], [1, 4, 5, 2], [4, 6, 7, 5]]);
    assert_eq!(
        described(&steps, &taken),
        (vec![2, 4, 5, 3, 6, 7, 8, 9], three)
    );
    let ends = quads(&[[0, 2, 3, 1], [4, 6, 7, 5]]);
    assert_eq!(
        described(&steps, &rest),
        (vec![0, 1, 2, 3, 8, 9, 10, 11], ends)
    );
}

#[test]
fn the_rest_keep_their_order_and_drop_the_points_they_no_longer_use() {
    let fan = fan().with_rebuilt_normals();
    let (taken, rest) = fan.split_off_connected(&[1, 2, 3, 4]);
    let four = quads(&[[0, 1, 2, 3], [1, 4, 5, 2], [4, 6, 7, 5], [6, 8, 9, 7]]);
    assert_eq!(
        described(&fan, &taken),
        (vec![2, 4, 5, 3, 6, 7, 8, 9, 10, 11], four)
    );
    let ends = quads(&[[0, 2, 3, 1], [4, 6, 7, 5]]);
    assert_eq!(
        described(&fan, &rest),
        (vec![0, 1, 2, 3, 10, 11, 12, 13], ends)
    );
    assert!(normals_carried(&fan, &taken) && normals_carried(&fan, &rest));
    let bowtie = bowtie();
    let (taken, rest) = bowtie.split_off_connected(&[0]);
    let one = quads(&[[0, 1, 2, 3]]);
    assert_eq!(described(&bowtie, &taken), (vec![0, 1, 2, 3], one.clone()));
    assert_eq!(described(&bowtie, &rest), (vec![2, 4, 5, 6], one));
}

#[test]
fn faces_round_holes_come_out_numbered_as_rhino_numbers_them() {
    let ring = ring();
    let (taken, rest) = ring.split_off_connected(&[0, 1, 2, 3, 5, 6, 7, 8]);
    let round = quads(&[
        [0, 1, 2, 3],
        [1, 4, 5, 2],
        [4, 6, 7, 5],
        [3, 2, 8, 9],
        [5, 7, 10, 11],
        [9, 8, 12, 13],
        [8, 11, 14, 12],
        [11, 10, 15, 14],
    ]);
    let order = vec![0, 1, 5, 4, 2, 6, 3, 7, 9, 8, 11, 10, 13, 12, 14, 15];
    assert_eq!(described(&ring, &taken), (order, round));
    let lifted = quads(&[[0, 1, 2, 3]]);
    assert_eq!(described(&ring, &rest), (vec![16, 17, 18, 19], lifted));
    let holes = two_holes();
    let (taken, rest) = holes.split_off_connected(&round_two_holes());
    let round = quads(&[
        [0, 1, 2, 3],
        [1, 4, 5, 2],
        [4, 6, 7, 5],
        [6, 8, 9, 7],
        [8, 10, 11, 9],
        [3, 2, 12, 13],
        [5, 7, 14, 15],
        [9, 11, 16, 17],
        [13, 12, 18, 19],
        [12, 15, 20, 18],
        [15, 14, 21, 20],
        [14, 17, 22, 21],
        [17, 16, 23, 22],
    ]);
    let order = vec![
        0, 1, 7, 6, 2, 8, 3, 9, 4, 10, 5, 11, 13, 12, 15, 14, 17, 16, 19, 18, 20, 21, 22, 23,
    ];
    assert_eq!(described(&holes, &taken), (order, round));
    let lifted = quads(&[[0, 1, 2, 3], [4, 5, 6, 7]]);
    assert_eq!(described(&holes, &rest), ((24..32).collect(), lifted));
}

#[test]
fn the_border_runs_the_faces_way_from_its_point_furthest_along_x_then_y() {
    assert_eq!(
        loops(&bent_grid(), &all(9)),
        vec![vec![15, 14, 13, 12, 8, 4, 0, 1, 2, 3, 7, 11]]
    );
    assert_eq!(
        loops(&steps(), &[1, 2, 3]),
        vec![vec![9, 7, 5, 3, 2, 4, 6, 8]]
    );
}

#[test]
fn holes_come_after_the_outside_in_the_order_the_faces_reach_them() {
    assert_eq!(
        loops(&ring(), &[0, 1, 2, 3, 5, 6, 7, 8]),
        vec![
            vec![15, 14, 13, 12, 8, 4, 0, 1, 2, 3, 7, 11],
            vec![10, 6, 5, 9]
        ]
    );
    assert_eq!(
        loops(&two_holes(), &round_two_holes()),
        vec![
            vec![23, 22, 21, 20, 19, 18, 12, 6, 0, 1, 2, 3, 4, 5, 11, 17],
            vec![14, 8, 7, 13],
            vec![16, 10, 9, 15],
        ]
    );
}

#[test]
fn a_border_that_cannot_close_stays_open() {
    // Not measured: three triangles on one edge, all taken, leave that edge out of the border,
    // and what is left of it closes once round and once not.
    let points = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    let three = Mesh::new(points, &[[0, 1, 2], [1, 0, 3], [0, 1, 4]]).unwrap();
    let runs: Vec<(Vec<u32>, bool)> = three
        .face_set_border(&[0, 1, 2])
        .into_iter()
        .map(|(points, closed)| (old_points(&three, &points), closed))
        .collect();
    assert_eq!(runs, vec![(vec![1, 2, 0, 3], true), (vec![1, 4, 0], false)]);
}
