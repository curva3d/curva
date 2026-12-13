//! Tests for `MeshSplit` (`mesh_split.rs`), against Rhino 8 as measured on 7 December 2026 (the
//! cases' names are the measurements'). Rhino listed its pieces in no order found, so where Curva's
//! order is not the point the tests find each piece by what it holds.

use super::*;
use crate::{Attribute, Point};

/// Rhino's defaults, as measured: `Tolerance=Auto` (1e-7), `CreateNgons=Yes`,
/// `DiscardUnsplitMeshes=Yes`.
const RHINO: SplitOptions = SplitOptions {
    tolerance: 1e-7,
    ngons: true,
    keep_unsplit: false,
};

const TRIANGLES: SplitOptions = SplitOptions {
    ngons: false,
    ..RHINO
};

const KEEP: SplitOptions = SplitOptions {
    keep_unsplit: true,
    ..RHINO
};

/// A flat grid of `nx` by `ny` quads at height `z`, points row by row, faces counter-clockwise
/// from above, as the measurements made them.
fn sheet_xy(low: [f64; 2], high: [f64; 2], z: f64, nx: u32, ny: u32) -> Mesh {
    let at = |k: usize, n: u32, s: u32| low[k] + (high[k] - low[k]) * f64::from(s) / f64::from(n);
    let mut points = Vec::new();
    for j in 0..=ny {
        for i in 0..=nx {
            points.push([at(0, nx, i), at(1, ny, j), z]);
        }
    }
    Mesh::new(points, &grid_faces(nx, ny)).unwrap()
}

/// A wall of one quad standing in the plane at `y`, from (x0, z0) to (x1, z1), facing -y.
fn wall(x: [f64; 2], z: [f64; 2], y: f64) -> Mesh {
    let points = vec![
        [x[0], y, z[0]],
        [x[1], y, z[0]],
        [x[0], y, z[1]],
        [x[1], y, z[1]],
    ];
    Mesh::new(points, &grid_faces(1, 1)).unwrap()
}

fn grid_faces(nx: u32, ny: u32) -> Vec<[u32; 4]> {
    let mut faces = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let a = j * (nx + 1) + i;
            faces.push([a, a + 1, a + nx + 2, a + nx + 1]);
        }
    }
    faces
}

/// The 3 × 3 sheet most cases cut, from the origin to (3, 3).
fn sheet() -> Mesh {
    sheet_xy([0.0, 0.0], [3.0, 3.0], 0.0, 3, 3)
}

/// Rhino's box mesh (`Mesh.CreateFromBox`): one face a side, each side with points of its own.
fn rhino_box(a: Point, b: Point) -> Mesh {
    let points = vec![
        [a[0], b[1], a[2]],
        [b[0], b[1], a[2]],
        [a[0], a[1], a[2]],
        [b[0], a[1], a[2]],
        [a[0], a[1], b[2]],
        [b[0], a[1], b[2]],
        [a[0], b[1], b[2]],
        [b[0], b[1], b[2]],
        [a[0], a[1], a[2]],
        [b[0], a[1], a[2]],
        [a[0], a[1], b[2]],
        [b[0], a[1], b[2]],
        [b[0], a[1], a[2]],
        [b[0], b[1], a[2]],
        [b[0], a[1], b[2]],
        [b[0], b[1], b[2]],
        [b[0], b[1], a[2]],
        [a[0], b[1], a[2]],
        [b[0], b[1], b[2]],
        [a[0], b[1], b[2]],
        [a[0], b[1], a[2]],
        [a[0], a[1], a[2]],
        [a[0], b[1], b[2]],
        [a[0], a[1], b[2]],
    ];
    let faces: Vec<[u32; 4]> = (0..6)
        .map(|s| [4 * s, 4 * s + 1, 4 * s + 3, 4 * s + 2])
        .collect();
    Mesh::new(points, &faces).unwrap()
}

/// A closed welded box from the origin to (2, 2, 2), two faces a side, its points ordered as
/// Rhino's were (by x, then y, then z, each from the top).
fn welded_box() -> Mesh {
    let mut points = Vec::new();
    for x in [2, 1, 0] {
        for y in [2, 1, 0] {
            for z in [2, 1, 0] {
                if [x, y, z] != [1, 1, 1] {
                    points.push([x, y, z].map(f64::from));
                }
            }
        }
    }
    let number = |p: [i32; 3]| {
        let p = p.map(f64::from);
        u32::try_from(points.iter().position(|q| *q == p).unwrap()).unwrap()
    };
    let mut faces = Vec::new();
    for k in 0..3 {
        let (u, v) = ((k + 1) % 3, (k + 2) % 3);
        for side in [0, 2] {
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let corner = |du: i32, dv: i32| {
                    let mut p = [side; 3];
                    p[u] = a + du;
                    p[v] = b + dv;
                    number(p)
                };
                let mut quad = vec![corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
                if side == 0 {
                    quad.reverse();
                }
                faces.push(quad);
            }
        }
    }
    Mesh::new(points, &faces).unwrap()
}

fn flat(list: &[[f64; 2]]) -> Vec<Point> {
    list.iter().map(|&[x, y]| [x, y, 0.0]).collect()
}

/// The points are these, in this order, to rounding (new points are mixed from the corners).
fn same_points(found: &[Point], wanted: &[Point]) {
    let close = |a: &Point, b: &Point| (0..3).all(|c| (a[c] - b[c]).abs() < 1e-12);
    let same = found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| close(a, b));
    assert!(same, "found {found:?}\nwanted {wanted:?}");
}

/// The unit grid's points from number `from` up to `to`, as the sheet numbers them.
fn grid_points(from: u32, to: u32) -> Vec<[f64; 2]> {
    (from..to)
        .map(|k| [f64::from(k % 4), f64::from(k / 4)])
        .collect()
}

/// A face's corners from its least, so faces equal up to where they start compare equal.
fn from_least(ring: &[u32]) -> Vec<u32> {
    let k = (0..ring.len()).min_by_key(|&k| ring[k]).unwrap_or(0);
    [&ring[k..], &ring[..k]].concat()
}

fn faces(mesh: &Mesh) -> Vec<Vec<u32>> {
    mesh.faces().map(from_least).collect()
}

fn listed(rings: &[&[u32]]) -> Vec<Vec<u32>> {
    rings.iter().map(|r| from_least(r)).collect()
}

/// The faces after the first `skip`, in any order.
fn face_set(mesh: &Mesh, skip: usize) -> Vec<Vec<u32>> {
    let mut list = faces(mesh)[skip..].to_vec();
    list.sort();
    list
}

fn set(rings: &[&[u32]]) -> Vec<Vec<u32>> {
    let mut list = listed(rings);
    list.sort();
    list
}

/// Each piece's numbers of points and faces, least first.
fn counts(pieces: &[Mesh]) -> Vec<(usize, usize)> {
    let mut list: Vec<(usize, usize)> = pieces
        .iter()
        .map(|p| (p.vertex_count(), p.face_count()))
        .collect();
    list.sort_unstable();
    list
}

/// The new points of S2 and S3, in Rhino's order.
const ACROSS: [[f64; 2]; 7] = [
    [1.0, 1.5],
    [0.5, 1.5],
    [0.0, 1.5],
    [2.0, 1.5],
    [1.5, 1.5],
    [3.0, 1.5],
    [2.5, 1.5],
];

fn across() -> Mesh {
    wall([-1.0, 4.0], [-1.0, 1.0], 1.5)
}

#[test]
fn a_wall_cuts_a_sheet_into_rhinos_two_pieces() {
    // S2: the 3 × 3 sheet cut by a wall at y = 1.5.
    let pieces = split_mesh(&sheet(), &[across()], RHINO);
    assert_eq!(pieces.len(), 2);
    let (below, above) = (&pieces[0], &pieces[1]);
    let low = grid_points(0, 8);
    let high = grid_points(8, 16);
    same_points(below.vertices(), &flat(&[&low[..], &ACROSS[..]].concat()));
    same_points(above.vertices(), &flat(&[&high[..], &ACROSS[..]].concat()));
    let whole: [&[u32]; 3] = [&[0, 1, 5, 4], &[1, 2, 6, 5], &[2, 3, 7, 6]];
    let cut_below: [&[u32]; 3] = [&[4, 5, 8, 9, 10], &[5, 6, 11, 12, 8], &[6, 7, 13, 14, 11]];
    let cut_above: [&[u32]; 3] = [&[9, 8, 1, 0, 10], &[12, 11, 2, 1, 8], &[14, 13, 3, 2, 11]];
    assert_eq!(faces(below), listed(&[whole, cut_below].concat()));
    assert_eq!(faces(above), listed(&[whole, cut_above].concat()));
}

#[test]
fn without_ngons_the_cut_faces_are_rhinos_triangles() {
    // S3: the same cut with CreateNgons=No.
    let pieces = split_mesh(&sheet(), &[across()], TRIANGLES);
    let (below, above) = (&pieces[0], &pieces[1]);
    let rhino_below: [&[u32]; 9] = [
        &[5, 9, 4],
        &[9, 5, 8],
        &[9, 10, 4],
        &[6, 12, 5],
        &[12, 6, 11],
        &[12, 8, 5],
        &[7, 14, 6],
        &[14, 7, 13],
        &[14, 11, 6],
    ];
    let rhino_above: [&[u32]; 9] = [
        &[9, 8, 1],
        &[0, 9, 1],
        &[10, 9, 0],
        &[12, 11, 2],
        &[1, 12, 2],
        &[8, 12, 1],
        &[14, 13, 3],
        &[2, 14, 3],
        &[11, 14, 2],
    ];
    assert_eq!(face_set(below, 3), set(&rhino_below));
    assert_eq!(face_set(above, 3), set(&rhino_above));
}

#[test]
fn a_wall_along_edges_redoes_the_faces_on_both_sides() {
    // S4: a wall along the grid line y = 1; its diagonal crosses the sheet at (1.5, 1).
    let pieces = split_mesh(&sheet(), &[wall([-1.0, 4.0], [-1.0, 1.0], 1.0)], RHINO);
    assert_eq!(pieces.len(), 2);
    let (below, above) = (&pieces[0], &pieces[1]);
    let low = grid_points(0, 8);
    let high = grid_points(4, 16);
    same_points(below.vertices(), &flat(&[&low[..], &[[1.5, 1.0]]].concat()));
    same_points(
        above.vertices(),
        &flat(&[&high[..], &[[1.5, 1.0]]].concat()),
    );
    assert_eq!(
        faces(below),
        listed(&[&[0, 1, 5, 4], &[1, 2, 6, 8, 5], &[2, 3, 7, 6]])
    );
    assert_eq!(
        faces(above),
        listed(&[
            &[4, 5, 9, 8],
            &[5, 6, 10, 9],
            &[6, 7, 11, 10],
            &[0, 1, 5, 4],
            &[1, 12, 2, 6, 5],
            &[2, 3, 7, 6],
        ])
    );
}

#[test]
fn a_cutters_diagonal_cuts_too() {
    // D1: cut at y = 1.25 without ngons; the wall's diagonal crosses the sheet at (1.5, 1.25).
    let pieces = split_mesh(&sheet(), &[wall([-1.0, 4.0], [-1.0, 1.0], 1.25)], TRIANGLES);
    let (below, above) = (&pieces[0], &pieces[1]);
    let new = [
        [1.0, 1.25],
        [0.25, 1.25],
        [0.0, 1.25],
        [2.0, 1.25],
        [1.5, 1.25],
        [1.25, 1.25],
        [3.0, 1.25],
        [2.25, 1.25],
    ];
    same_points(
        below.vertices(),
        &flat(&[&grid_points(0, 8)[..], &new[..]].concat()),
    );
    same_points(
        above.vertices(),
        &flat(&[&grid_points(8, 16)[..], &new[..]].concat()),
    );
    let rhino_below: [&[u32]; 10] = [
        &[5, 9, 4],
        &[9, 5, 8],
        &[9, 10, 4],
        &[13, 5, 12],
        &[6, 12, 5],
        &[12, 6, 11],
        &[13, 8, 5],
        &[7, 15, 6],
        &[15, 7, 14],
        &[15, 11, 6],
    ];
    let rhino_above: [&[u32]; 10] = [
        &[9, 8, 1],
        &[0, 9, 1],
        &[10, 9, 0],
        &[2, 13, 12],
        &[12, 11, 2],
        &[1, 13, 2],
        &[8, 13, 1],
        &[15, 14, 3],
        &[2, 15, 3],
        &[11, 15, 2],
    ];
    assert_eq!(face_set(below, 3), set(&rhino_below));
    assert_eq!(face_set(above, 3), set(&rhino_above));
}

/// A flat mesh's faces as rings of points (in thousandths), each from its least, in any order.
fn shapes(mesh: &Mesh) -> Vec<Vec<[i64; 2]>> {
    let mut list: Vec<Vec<[i64; 2]>> = mesh
        .faces()
        .map(|f| {
            let mut ring: Vec<[i64; 2]> = f
                .iter()
                .map(|&v| thousandths(mesh.vertices()[v as usize]))
                .collect();
            let k = (0..ring.len()).min_by_key(|&k| ring[k]).unwrap_or(0);
            ring.rotate_left(k);
            ring
        })
        .collect();
    list.sort();
    list
}

#[allow(clippy::cast_possible_truncation)]
fn thousandths(p: Point) -> [i64; 2] {
    [p[0], p[1]].map(|c| (c * 1000.0).round() as i64)
}

fn rings(list: &[[[f64; 2]; 3]]) -> Vec<Vec<[i64; 2]>> {
    let mut out: Vec<Vec<[i64; 2]>> = list
        .iter()
        .map(|ring| {
            let mut ring: Vec<[i64; 2]> = ring
                .iter()
                .map(|&[x, y]| thousandths([x, y, 0.0]))
                .collect();
            let k = (0..ring.len()).min_by_key(|&k| ring[k]).unwrap_or(0);
            ring.rotate_left(k);
            ring
        })
        .collect();
    out.sort();
    out
}

#[test]
fn a_quad_is_cut_as_its_shorter_diagonals_triangles() {
    // D2: a parallelogram whose 1-3 diagonal is the shorter, cut at y = 0.25. Rhino numbered the
    // new points in another order, so the triangles are compared by their points.
    let quad = Mesh::new(
        vec![
            [0.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [4.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        &[[0u32, 1, 2, 3]],
    )
    .unwrap();
    let pieces = split_mesh(&quad, &[wall([-1.0, 5.0], [-1.0, 1.0], 0.25)], TRIANGLES);
    assert_eq!(pieces.len(), 2);
    let (below, above): (Vec<&Mesh>, Vec<&Mesh>) = pieces
        .iter()
        .partition(|p| p.vertices().contains(&[0.0; 3]));
    // Rhino's bottom piece: (0,0) (3,0) and the new points; faces (3,2,0) (4,3,1) (0,1,3) (4,1,5).
    assert_eq!(
        shapes(below[0]),
        rings(&[
            [[2.0, 0.25], [0.25, 0.25], [0.0, 0.0]],
            [[2.5, 0.25], [2.0, 0.25], [3.0, 0.0]],
            [[0.0, 0.0], [3.0, 0.0], [2.0, 0.25]],
            [[2.5, 0.25], [3.0, 0.0], [3.25, 0.25]],
        ])
    );
    // The top: (4,1) (1,1) and the new points; faces (3,1,2) (1,3,4) (0,1,4) (4,5,0).
    assert_eq!(
        shapes(above[0]),
        rings(&[
            [[2.0, 0.25], [1.0, 1.0], [0.25, 0.25]],
            [[1.0, 1.0], [2.0, 0.25], [2.5, 0.25]],
            [[4.0, 1.0], [1.0, 1.0], [2.5, 0.25]],
            [[2.5, 0.25], [3.25, 0.25], [4.0, 1.0]],
        ])
    );
}

#[test]
fn a_slit_splits_nothing_unless_kept() {
    // S5 and S6: a cutter crossing the middle face only partway.
    let slit = wall([1.2, 1.8], [-1.0, 1.0], 1.5);
    assert!(split_mesh(&sheet(), std::slice::from_ref(&slit), RHINO).is_empty());
    let pieces = split_mesh(&sheet(), &[slit], KEEP);
    assert_eq!(pieces.len(), 1);
    let mesh = &pieces[0];
    // Rhino put the ends at 1.7998 and 1.2002; Curva puts them where the cutter ends.
    let new = [[1.8, 1.5], [1.5, 1.5], [1.2, 1.5]];
    same_points(
        mesh.vertices(),
        &flat(&[&grid_points(0, 16)[..], &new[..]].concat()),
    );
    // Eight faces stay; the middle one, with the slit inside, is left as its eight triangles.
    let kept: [&[u32]; 8] = [
        &[0, 1, 5, 4],
        &[1, 2, 6, 5],
        &[2, 3, 7, 6],
        &[4, 5, 9, 8],
        &[6, 7, 11, 10],
        &[8, 9, 13, 12],
        &[9, 10, 14, 13],
        &[10, 11, 15, 14],
    ];
    assert_eq!(faces(mesh)[..8], listed(&kept));
    assert_eq!(mesh.face_count(), 16);
    assert!(mesh.faces().skip(8).all(|f| f.len() == 3));
}

#[test]
fn nothing_comes_back_when_no_cut_touches_the_mesh() {
    // S7: a wall apart from the sheet. With DiscardUnsplitMeshes=No too (not measured), as there
    // is nothing cut to give back.
    let apart = wall([-1.0, 4.0], [1.0, 2.0], 1.5);
    assert!(split_mesh(&sheet(), std::slice::from_ref(&apart), RHINO).is_empty());
    assert!(split_mesh(&sheet(), &[apart], KEEP).is_empty());
}

#[test]
fn a_welded_box_comes_apart_in_two_open_pieces_sharing_the_cut() {
    // U1: a welded closed box, two faces a side, cut by a wall at y = 0.5. Rhino's pieces had 25
    // and 33 points: 9 and 17 of the box's and 16 new ones round the cut, in both.
    let pieces = split_mesh(&welded_box(), &[wall([-1.0, 3.0], [-1.0, 3.0], 0.5)], RHINO);
    assert_eq!(counts(&pieces), [(25, 12), (33, 20)]);
    for piece in &pieces {
        assert!(!piece.is_closed());
        assert_eq!(piece.naked_edges().len(), 16);
    }
    let new = |p: &Mesh| {
        let mut list = p.vertices()[p.vertex_count() - 16..].to_vec();
        list.sort_by(|a, b| a.partial_cmp(b).unwrap());
        list
    };
    assert_eq!(new(&pieces[0]), new(&pieces[1]));
    assert!(new(&pieces[0]).iter().all(|p| (p[1] - 0.5).abs() < 1e-12));
}

#[test]
fn an_unwelded_box_keeps_new_points_for_each_side() {
    // S1: box A cut by box B round A's corner (2, 2, 2): Rhino's pieces had 30 and 12 points.
    let a = rhino_box([0.0; 3], [2.0; 3]);
    let b = rhino_box([1.0; 3], [3.0; 3]);
    let pieces = split_mesh(&a, &[b], RHINO);
    assert_eq!(pieces.len(), 2);
    assert_eq!((pieces[0].vertex_count(), pieces[0].face_count()), (30, 6));
    assert_eq!((pieces[1].vertex_count(), pieces[1].face_count()), (12, 3));
    // The corner piece: the corner of each of the three sides, then three new points on each.
    assert_eq!(pieces[1].vertices()[..3], [[2.0; 3]; 3]);
    assert!(pieces[1].faces().all(|f| f.len() == 4));
}

#[test]
fn sheets_lying_on_each_other_cut_along_their_overlap_and_shared_diagonal() {
    // C1 (and S9, S10, whichever CoplanarFaces): two sheets in one plane overlapping in one face.
    let low = sheet_xy([0.0, 0.0], [2.0, 2.0], 0.0, 2, 2);
    let high = sheet_xy([1.0, 1.0], [3.0, 3.0], 0.0, 2, 2);
    let pieces = split_mesh(&low, &[high], RHINO);
    assert_eq!(pieces.len(), 3);
    let l = &pieces[0];
    assert_eq!(
        l.vertices(),
        flat(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [2.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0],
            [2.0, 1.0],
            [0.0, 2.0],
            [1.0, 2.0],
        ])
    );
    assert_eq!(
        faces(l),
        listed(&[&[0, 1, 4, 3], &[1, 2, 5, 4], &[3, 4, 7, 6]])
    );
    let mut triangles: Vec<Vec<Point>> =
        pieces[1..].iter().map(|p| p.vertices().to_vec()).collect();
    triangles.sort_by(|a, b| a[1][0].total_cmp(&b[1][0]));
    assert_eq!(
        triangles,
        [
            flat(&[[1.0, 1.0], [1.0, 2.0], [2.0, 2.0]]),
            flat(&[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0]]),
        ]
    );
    assert!(pieces[1..].iter().all(|p| p.face_count() == 1));
}

#[test]
fn a_box_touching_a_side_cuts_out_only_where_they_touch() {
    // K: box A and a small box touching its side x = 2. The rest of that side, a square with a
    // square hole, is left as eight triangles, as Rhino's.
    let a = rhino_box([0.0; 3], [2.0; 3]);
    let small = rhino_box([2.0, 0.5, 0.5], [3.0, 1.5, 1.5]);
    let pieces = split_mesh(&a, &[small], RHINO);
    assert_eq!(counts(&pieces), [(4, 1), (28, 13)]);
    let square = pieces.iter().find(|p| p.vertex_count() == 4).unwrap();
    assert!(square.vertices().iter().all(|p| p[0] == 2.0));
}

#[test]
fn a_box_standing_on_a_sheet_cuts_round_its_foot() {
    // L: the sheet and a box standing on it from (0.5, 0.5) to (2.5, 2.5).
    let standing = rhino_box([0.5, 0.5, 0.0], [2.5, 2.5, 1.0]);
    let pieces = split_mesh(&sheet(), &[standing], RHINO);
    assert_eq!(counts(&pieces), [(20, 9), (28, 8)]);
    // Inside, the middle face is not cut and comes first.
    let inside = pieces.iter().find(|p| p.vertex_count() == 20).unwrap();
    assert_eq!(
        inside.vertices()[..4],
        flat(&[[1.0, 1.0], [2.0, 1.0], [1.0, 2.0], [2.0, 2.0]])[..]
    );
    assert_eq!(from_least(inside.face(0)), [0, 1, 3, 2]);
}

#[test]
fn texture_coordinates_at_new_points_are_mixed_from_the_triangle() {
    let texture: Vec<[f64; 2]> = sheet()
        .vertices()
        .iter()
        .map(|p| [p[0] / 3.0, p[1] / 3.0])
        .collect();
    let textured = sheet().with_texture(Attribute::PerVertex(texture)).unwrap();
    let pieces = split_mesh(&textured, &[across()], RHINO);
    assert_eq!(pieces.len(), 2);
    for piece in &pieces {
        let Attribute::PerVertex(uv) = piece.texture() else {
            panic!("texture coordinates for each point")
        };
        assert_eq!(uv.len(), piece.vertex_count());
        for (p, t) in piece.vertices().iter().zip(uv) {
            assert!((t[0] - p[0] / 3.0).abs() < 1e-12 && (t[1] - p[1] / 3.0).abs() < 1e-12);
        }
    }
}
