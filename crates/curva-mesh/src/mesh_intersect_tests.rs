//! `mesh_intersect.rs`'s tests: the cases measured in Rhino 8 on 6 and 7 December 2026 (#847),
//! with the meshes made as the measuring script made them.

use super::*;

/// Rhino's `Tolerance=Auto`.
const AUTO: f64 = 1e-7;

/// Faces of a grid of `n[0]` by `n[1]` quads, row by row, each from its first corner.
fn grid_faces([nx, ny]: [u32; 2]) -> Vec<[u32; 4]> {
    let row = nx + 1;
    (0..ny)
        .flat_map(|j| {
            (0..nx).map(move |i| {
                [
                    j * row + i,
                    j * row + i + 1,
                    (j + 1) * row + i + 1,
                    (j + 1) * row + i,
                ]
            })
        })
        .collect()
}

/// The `i`th of `n` steps from `from` to `to`, worked out as the script did.
fn step(from: f64, to: f64, i: u32, n: u32) -> f64 {
    from + (to - from) * f64::from(i) / f64::from(n)
}

/// A flat grid of `n[0]` by `n[1]` quads from `from` to `to` at height `z`: points row by row,
/// faces counter-clockwise from above, each from its corner of least x and y.
fn sheet_xy(from: [f64; 2], to: [f64; 2], z: f64, n: [u32; 2]) -> Mesh {
    let mut points = Vec::new();
    for j in 0..=n[1] {
        for i in 0..=n[0] {
            points.push([
                step(from[0], to[0], i, n[0]),
                step(from[1], to[1], j, n[1]),
                z,
            ]);
        }
    }
    Mesh::new(points, &grid_faces(n)).unwrap()
}

/// A wall of `n[0]` by `n[1]` quads from `from` to `to` (x and z) in the plane at `y`, facing -y.
fn sheet_xz(from: [f64; 2], to: [f64; 2], y: f64, n: [u32; 2]) -> Mesh {
    let mut points = Vec::new();
    for k in 0..=n[1] {
        for i in 0..=n[0] {
            points.push([
                step(from[0], to[0], i, n[0]),
                y,
                step(from[1], to[1], k, n[1]),
            ]);
        }
    }
    Mesh::new(points, &grid_faces(n)).unwrap()
}

/// A box from `low` to `high`, each side with its own four points as Rhino 8's mesh boxes have,
/// and numbered so that its first diagonal falls where Rhino's did (seen where a wall crossed two
/// boxes): from least y and z to most on the side of most x, from most z to most y on the side of
/// least x, from least x and y to most on top, and from most x to most y underneath.
fn boxed(low: Point, high: Point) -> Mesh {
    let ([x0, y0, z0], [x1, y1, z1]) = (low, high);
    let sides = [
        [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
        [[x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]],
        [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
    ];
    let points: Vec<Point> = sides.iter().flatten().copied().collect();
    let faces: Vec<[u32; 4]> = (0..6)
        .map(|s| [4 * s, 4 * s + 1, 4 * s + 2, 4 * s + 3])
        .collect();
    Mesh::new(points, &faces).unwrap()
}

/// The same mesh with points at one place made one.
fn welded(mesh: &Mesh) -> Mesh {
    let mut points: Vec<Point> = Vec::new();
    let mut number = |p: Point| {
        let at = points.iter().position(|&q| q == p).unwrap_or_else(|| {
            points.push(p);
            points.len() - 1
        });
        u32::try_from(at).unwrap()
    };
    let faces: Vec<Vec<u32>> = mesh
        .faces()
        .map(|f| {
            f.iter()
                .map(|&v| number(mesh.vertices()[v as usize]))
                .collect()
        })
        .collect();
    Mesh::new(points, &faces).unwrap()
}

fn crossed(meshes: &[Mesh], tolerance: f64, coplanar: CoplanarFaces) -> Vec<(Vec<Point>, bool)> {
    intersect_meshes(meshes, tolerance, coplanar).curves
}

/// Points along y = `y`, z = 0 at these x.
fn row(y: f64, xs: &[f64]) -> Vec<Point> {
    xs.iter().map(|&x| [x, y, 0.0]).collect()
}

/// The two boxes overlapping at a corner, as measured.
fn two_boxes() -> [Mesh; 2] {
    [boxed([0.0; 3], [2.0; 3]), boxed([1.0; 3], [3.0; 3])]
}

#[test]
fn two_boxes_cross_in_rhinos_loop_whichever_comes_first_and_welded_or_not() {
    // A1, A3 and W1: this loop, from this point and this way round, every time.
    let rhino = vec![(
        vec![
            [2.0, 2.0, 1.0],
            [1.0, 2.0, 1.0],
            [1.0, 2.0, 2.0],
            [1.0, 1.0, 2.0],
            [2.0, 1.0, 2.0],
            [2.0, 1.0, 1.0],
        ],
        true,
    )];
    let [a, b] = two_boxes();
    assert_eq!(
        crossed(&[a.clone(), b.clone()], AUTO, CoplanarFaces::Polylines),
        rhino
    );
    assert_eq!(
        crossed(&[b.clone(), a.clone()], AUTO, CoplanarFaces::Polylines),
        rhino
    );
    assert_eq!(
        crossed(&[welded(&a), welded(&b)], AUTO, CoplanarFaces::Polylines),
        rhino
    );
    // Tolerance=Document and Zero changed nothing.
    assert_eq!(
        crossed(&[a.clone(), b.clone()], 0.001, CoplanarFaces::Polylines),
        rhino
    );
    assert_eq!(crossed(&[a, b], 0.0, CoplanarFaces::Polylines), rhino);
}

#[test]
fn a_wall_across_a_grid_keeps_every_point_in_a_row() {
    // S1 and S2: where the grid's edges and diagonals and the wall's diagonal cross, 0.5 apart,
    // whichever is picked first; S3: the wall's own points too.
    let flat = sheet_xy([0.0, 0.0], [3.0, 3.0], 0.0, [3, 3]);
    let wall = sheet_xz([-1.0, -1.0], [4.0, 1.0], 1.5, [1, 1]);
    let rhino = vec![(row(1.5, &[3.0, 2.5, 2.0, 1.5, 1.0, 0.5, 0.0]), false)];
    let both = [flat.clone(), wall.clone()];
    assert_eq!(crossed(&both, AUTO, CoplanarFaces::Polylines), rhino);
    assert_eq!(
        crossed(&[wall, flat.clone()], AUTO, CoplanarFaces::Polylines),
        rhino
    );
    let finer = sheet_xz([-1.0, -1.0], [4.0, 1.0], 1.5, [4, 2]);
    let xs = [3.0, 2.75, 2.5, 2.0, 1.5, 1.0, 0.5, 0.25, 0.0];
    let rhino = vec![(row(1.5, &xs), false)];
    assert_eq!(
        crossed(&[flat, finer], AUTO, CoplanarFaces::Polylines),
        rhino
    );
}

#[test]
fn quads_split_along_their_shorter_diagonal() {
    // D1: square quads split from their first corner, so their diagonals cross y = 0.25 at x =
    // 0.25 and 1.25.
    let grid = sheet_xy([0.0, 0.0], [2.0, 1.0], 0.0, [2, 1]);
    let wall = sheet_xz([-1.0, -1.0], [3.0, 1.0], 0.25, [1, 1]);
    let rhino = vec![(row(0.25, &[2.0, 1.25, 1.0, 0.25, 0.0]), false)];
    assert_eq!(
        crossed(&[grid, wall], AUTO, CoplanarFaces::Polylines),
        rhino
    );
    // P1 and P2: a parallelogram is split along its shorter diagonal, whichever corner comes
    // first, which crosses y = 0.25 at x = 2.5 (the wall's diagonal crosses at x = 2). Rhino ran
    // these from x = 0.25.
    let wall = sheet_xz([-1.0, -1.0], [5.0, 1.0], 0.25, [1, 1]);
    let corners = [
        [0.0, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [4.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let expected = vec![(row(0.25, &[3.25, 2.5, 2.0, 0.25]), false)];
    for first in 0..2 {
        let quad: Vec<u32> = (0..4).map(|k| (k + first) % 4).collect();
        let quad = Mesh::new(corners.to_vec(), &[quad]).unwrap();
        let found = crossed(&[quad, wall.clone()], AUTO, CoplanarFaces::Polylines);
        assert_eq!(found, expected);
    }
}

#[test]
fn where_three_meshes_meet_each_polyline_has_a_point() {
    // T1: two boxes and a wall through both. Rhino's three loops have the two points where all
    // three meet; Curva's go round as Rhino's do, without Rhino's turn through (0.75, 1.5, 1.25).
    let [a, b] = two_boxes();
    let wall = sheet_xz([-1.0, -1.0], [4.0, 4.0], 1.5, [1, 1]);
    let found = crossed(&[a, b, wall], AUTO, CoplanarFaces::Polylines);
    let at = |points: &[[f64; 3]]| (points.to_vec(), true);
    assert_eq!(
        found,
        vec![
            at(&[
                [2.0, 2.0, 1.0],
                [1.0, 2.0, 1.0],
                [1.0, 2.0, 2.0],
                [1.0, 1.5, 2.0],
                [1.0, 1.0, 2.0],
                [2.0, 1.0, 2.0],
                [2.0, 1.0, 1.0],
                [2.0, 1.5, 1.0],
            ]),
            at(&[
                [2.0, 1.5, 2.0],
                [1.5, 1.5, 2.0],
                [1.0, 1.5, 2.0],
                [0.0, 1.5, 2.0],
                [0.0, 1.5, 0.5],
                [0.0, 1.5, 0.0],
                [0.5, 1.5, 0.0],
                [2.0, 1.5, 0.0],
                [2.0, 1.5, 1.0],
                [2.0, 1.5, 1.5],
            ]),
            at(&[
                [3.0, 1.5, 3.0],
                [1.5, 1.5, 3.0],
                [1.0, 1.5, 3.0],
                [1.0, 1.5, 2.5],
                [1.0, 1.5, 2.0],
                [1.0, 1.5, 1.0],
                [2.0, 1.5, 1.0],
                [2.5, 1.5, 1.0],
                [3.0, 1.5, 1.0],
                [3.0, 1.5, 1.5],
            ]),
        ]
    );
}

#[test]
fn faces_in_one_plane_are_outlined_left_out_or_made_a_mesh() {
    // C2: a box standing on a sheet gives the square under it whatever the choice, as the box's
    // sides meet the sheet there too; Polylines' square starts and runs as Rhino's did.
    let sheet = sheet_xy([0.0, 0.0], [3.0, 3.0], 0.0, [3, 3]);
    let both = [sheet, boxed([1.0, 1.0, 0.0], [2.0, 2.0, 1.0])];
    let rhino = vec![(
        vec![
            [2.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
        ],
        true,
    )];
    for coplanar in [
        CoplanarFaces::Polylines,
        CoplanarFaces::Drop,
        CoplanarFaces::Mesh,
    ] {
        assert_eq!(crossed(&both, AUTO, coplanar), rhino);
    }
    // C4 and C5: a one-quad sheet over a 2 by 2 sheet. Polylines gives the outline of their
    // overlap with a point wherever an edge of either crosses it, going round as Rhino's did;
    // the other choices give no polyline.
    let under = sheet_xy([0.0, 0.0], [2.0, 2.0], 0.0, [2, 2]);
    let over = sheet_xy([0.5, 0.5], [2.5, 1.5], 0.0, [1, 1]);
    let pair = [under, over];
    let outline = [
        [2.0, 1.5],
        [1.5, 1.5],
        [1.0, 1.5],
        [0.5, 1.5],
        [0.5, 1.0],
        [0.5, 0.5],
        [1.0, 0.5],
        [1.5, 0.5],
        [2.0, 0.5],
        [2.0, 1.0],
        [2.0, 1.25],
    ];
    let outline: Vec<Point> = outline.iter().map(|&[x, y]| [x, y, 0.0]).collect();
    assert_eq!(
        crossed(&pair, AUTO, CoplanarFaces::Polylines),
        vec![(outline, true)]
    );
    assert!(crossed(&pair, AUTO, CoplanarFaces::Drop).is_empty());
    // Mesh makes a mesh of the overlap, as Rhino's help says, where Rhino 8 made nothing.
    let found = intersect_meshes(&pair, AUTO, CoplanarFaces::Mesh);
    assert!(found.curves.is_empty());
    let [overlap] = found.overlaps.as_slice() else {
        panic!("one overlap mesh: {:?}", found.overlaps)
    };
    assert!((overlap.area() - 1.5).abs() < 1e-12, "{}", overlap.area());
    // Its border is the outline's eleven sides: the overlaps share every edge inside it.
    assert_eq!(
        overlap.naked_edges().len(),
        11,
        "{:?}",
        overlap.naked_edges()
    );
}

#[test]
fn sheets_nearer_than_the_tolerance_lie_in_one_plane() {
    // N: sheets 0.0001 apart are outlined at the document's 0.001, on the first sheet, and not
    // at Auto or Zero; 1e-8 apart, Auto takes them as one plane, and Zero does not.
    let first = sheet_xy([0.0, 0.0], [2.0, 2.0], 0.0, [2, 2]);
    let square = vec![(
        vec![
            [2.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
        ],
        true,
    )];
    let apart = |gap: f64| [first.clone(), sheet_xy([1.0, 1.0], [3.0, 3.0], gap, [2, 2])];
    assert_eq!(
        crossed(&apart(1e-4), 0.001, CoplanarFaces::Polylines),
        square
    );
    assert!(crossed(&apart(1e-4), AUTO, CoplanarFaces::Polylines).is_empty());
    assert!(crossed(&apart(1e-4), 0.0, CoplanarFaces::Polylines).is_empty());
    assert!(crossed(&apart(1e-6), AUTO, CoplanarFaces::Polylines).is_empty());
    assert_eq!(
        crossed(&apart(1e-8), AUTO, CoplanarFaces::Polylines),
        square
    );
    assert!(crossed(&apart(1e-8), 0.0, CoplanarFaces::Polylines).is_empty());
}

#[test]
fn rhinos_extra_edges_in_one_plane_are_not_drawn() {
    // C1: two 2 by 2 sheets overlapping in one quad, both split along the same diagonal. Rhino 8
    // added that diagonal to the outline, and with Drop gave the outline and the diagonal as one
    // open polyline; Curva gives the outline alone, and nothing with Drop.
    let pair = [
        sheet_xy([0.0, 0.0], [2.0, 2.0], 0.0, [2, 2]),
        sheet_xy([1.0, 1.0], [3.0, 3.0], 0.0, [2, 2]),
    ];
    let square = vec![(
        vec![
            [2.0, 2.0, 0.0],
            [1.0, 2.0, 0.0],
            [1.0, 1.0, 0.0],
            [2.0, 1.0, 0.0],
        ],
        true,
    )];
    assert_eq!(crossed(&pair, AUTO, CoplanarFaces::Polylines), square);
    assert!(crossed(&pair, AUTO, CoplanarFaces::Drop).is_empty());
}

#[test]
fn boxes_side_by_side_meet_round_the_side_they_share() {
    // E2: under Drop and Polylines alike, one square round the shared side.
    let pair = [
        boxed([0.0; 3], [1.0; 3]),
        boxed([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]),
    ];
    let square = vec![(
        vec![
            [1.0, 1.0, 1.0],
            [1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
        ],
        true,
    )];
    assert_eq!(crossed(&pair, AUTO, CoplanarFaces::Drop), square);
    assert_eq!(crossed(&pair, AUTO, CoplanarFaces::Polylines), square);
}

#[test]
fn meshes_apart_give_nothing() {
    // Z1: two boxes apart.
    let pair = [boxed([0.0; 3], [1.0; 3]), boxed([2.0; 3], [3.0; 3])];
    assert_eq!(
        intersect_meshes(&pair, AUTO, CoplanarFaces::Polylines),
        MeshIntersections::default()
    );
}
