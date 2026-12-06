//! The loops Rhino 8 took with a Ctrl+Shift double-click on 7 December 2026 (#333), case by case
//! (the case names are the measuring run's).

use super::*;
use crate::{Frame, Point};

/// A flat grid of `nx` by `ny` unit cells, point (i, j) numbered `j * (nx + 1) + i`; `skip` leaves
/// cells out and `tris` splits cells in two across from (i, j) to (i + 1, j + 1).
fn grid(nx: u32, ny: u32, skip: &[(u32, u32)], tris: &[(u32, u32)]) -> Mesh {
    let w = nx + 1;
    let points: Vec<Point> = (0..=ny)
        .flat_map(|j| (0..=nx).map(move |i| [f64::from(i), f64::from(j), 0.0]))
        .collect();
    let mut faces: Vec<Vec<u32>> = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let (a, b, c, d) = (
                j * w + i,
                j * w + i + 1,
                (j + 1) * w + i + 1,
                (j + 1) * w + i,
            );
            if skip.contains(&(i, j)) {
            } else if tris.contains(&(i, j)) {
                faces.extend([vec![a, b, c], vec![a, c, d]]);
            } else {
                faces.push(vec![a, b, c, d]);
            }
        }
    }
    Mesh::new(points, &faces).unwrap()
}

fn cells(nx: u32, ny: u32) -> Vec<(u32, u32)> {
    (0..ny).flat_map(|j| (0..nx).map(move |i| (i, j))).collect()
}

/// A box of 2 x 2 x 2 cells from the origin, welded.
fn welded_box() -> Mesh {
    Mesh::mesh_box(&Frame::world(), [2.0; 3], [2, 2, 2])
        .welded(0.0)
        .0
}

/// Five quads round the origin, and a ring of ten quads round them.
fn five_round() -> Mesh {
    let mut points: Vec<Point> = vec![[0.0; 3]];
    for k in 0..5 {
        let (a, b) = (
            (72.0 * f64::from(k)).to_radians(),
            (72.0 * f64::from(k) + 36.0).to_radians(),
        );
        for (r, t) in [(1.0, a), (1.3, b), (2.2, a), (2.5, b)] {
            points.push([r * t.cos(), r * t.sin(), 0.0]);
        }
    }
    let (s, m, e, f) = (
        |k: u32| 1 + 4 * (k % 5),
        |k: u32| 2 + 4 * (k % 5),
        |k: u32| 3 + 4 * (k % 5),
        |k: u32| 4 + 4 * (k % 5),
    );
    let faces: Vec<Vec<u32>> = (0..5)
        .flat_map(|k| {
            [
                vec![0, s(k), m(k), s(k + 1)],
                vec![s(k), e(k), f(k), m(k)],
                vec![m(k), f(k), e(k + 1), s(k + 1)],
            ]
        })
        .collect();
    Mesh::new(points, &faces).unwrap()
}

/// A square of four triangles round its middle.
fn four_triangles() -> Mesh {
    let points = vec![
        [0.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [2.0, 2.0, 0.0],
        [0.0, 2.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    Mesh::new(points, &[[0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]]).unwrap()
}

/// The lowest-numbered point at `at`.
fn point(mesh: &Mesh, at: Point) -> u32 {
    let k = mesh
        .vertices()
        .iter()
        .position(|p| (0..3).all(|i| (p[i] - at[i]).abs() < 1e-9));
    u32::try_from(k.unwrap_or_else(|| panic!("no point at {at:?}"))).unwrap()
}

fn xy(x: f64, y: f64) -> Point {
    [x, y, 0.0]
}

/// The edges along a straight run of unit steps from `from` to `to`, on z = 0.
fn run(from: (f64, f64), to: (f64, f64)) -> Vec<(Point, Point)> {
    let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).round();
    let at = |k: f64| {
        xy(
            from.0 + (to.0 - from.0) * k / steps,
            from.1 + (to.1 - from.1) * k / steps,
        )
    };
    (0..steps as u32)
        .map(|k| (at(f64::from(k)), at(f64::from(k + 1))))
        .collect()
}

/// The border of the rectangle from `lo` to `hi`.
fn ring(lo: (f64, f64), hi: (f64, f64)) -> Vec<(Point, Point)> {
    [
        run(lo, (hi.0, lo.1)),
        run((hi.0, lo.1), hi),
        run((lo.0, hi.1), hi),
        run(lo, (lo.0, hi.1)),
    ]
    .concat()
}

/// The loop through the edge from `a` to `b`, and its edges by place.
fn picked(mesh: &Mesh, a: Point, b: Point) -> EdgeLoop {
    mesh.edge_loop(point(mesh, a), point(mesh, b)).unwrap()
}

fn edges(mesh: &Mesh, list: &[(Point, Point)]) -> Vec<[u32; 2]> {
    let mut out: Vec<[u32; 2]> = list
        .iter()
        .map(|&(a, b)| {
            let (p, q) = (point(mesh, a), point(mesh, b));
            [p.min(q), p.max(q)]
        })
        .collect();
    out.sort_unstable();
    out
}

#[track_caller]
fn takes(mesh: &Mesh, found: &EdgeLoop, wanted: &[(Point, Point)]) {
    let mut got = found.edges();
    got.sort_unstable();
    assert_eq!(got, edges(mesh, wanted));
}

#[test]
fn an_inside_edge_runs_straight_across_a_quad_grid() {
    // L1: border to border; on from its higher-numbered end (point 12) first.
    let mesh = grid(4, 4, &[], &[]);
    let found = picked(&mesh, xy(1.0, 2.0), xy(2.0, 2.0));
    takes(&mesh, &found, &run((0.0, 2.0), (4.0, 2.0)));
    assert_eq!(found.start, [[11, 12]]);
    assert_eq!(
        found.ways,
        [vec![vec![[12, 13]], vec![[13, 14]]], vec![vec![[10, 11]]]]
    );
    assert!(!found.closed);
}

#[test]
fn a_quad_grids_border_stops_at_its_corners_and_a_holes_corners() {
    // L2: the side, corner to corner, not the whole border.
    let mesh = grid(4, 4, &[], &[]);
    takes(
        &mesh,
        &picked(&mesh, xy(1.0, 0.0), xy(2.0, 0.0)),
        &run((0.0, 0.0), (4.0, 0.0)),
    );
    // L3: a 2 x 2 hole's side, between its corners (border points with four edges).
    let hole = grid(4, 4, &[(1, 1), (2, 1), (1, 2), (2, 2)], &[]);
    takes(
        &hole,
        &picked(&hole, xy(1.0, 1.0), xy(2.0, 1.0)),
        &run((1.0, 1.0), (3.0, 1.0)),
    );
    // B1, B2, B4: a lone quad, a strip's short end, a 1 x 1 hole: the edge alone.
    let one = grid(1, 1, &[], &[]);
    takes(
        &one,
        &picked(&one, xy(0.0, 0.0), xy(1.0, 0.0)),
        &run((0.0, 0.0), (1.0, 0.0)),
    );
    let strip = grid(4, 1, &[], &[]);
    takes(
        &strip,
        &picked(&strip, xy(0.0, 0.0), xy(0.0, 1.0)),
        &run((0.0, 0.0), (0.0, 1.0)),
    );
    let small = grid(4, 4, &[(1, 1)], &[]);
    takes(
        &small,
        &picked(&small, xy(1.0, 1.0), xy(2.0, 1.0)),
        &run((1.0, 1.0), (2.0, 1.0)),
    );
}

#[test]
fn a_loop_goes_round_a_box_and_stops_at_its_corners() {
    let mesh = welded_box();
    // L4: across the middle of the top, all round the box, closed.
    let found = picked(&mesh, [0.0, 1.0, 2.0], [1.0, 1.0, 2.0]);
    let round = [
        ([0.0, 1.0, 2.0], [1.0, 1.0, 2.0]),
        ([1.0, 1.0, 2.0], [2.0, 1.0, 2.0]),
        ([2.0, 1.0, 2.0], [2.0, 1.0, 1.0]),
        ([2.0, 1.0, 1.0], [2.0, 1.0, 0.0]),
        ([2.0, 1.0, 0.0], [1.0, 1.0, 0.0]),
        ([1.0, 1.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [0.0, 1.0, 1.0]),
        ([0.0, 1.0, 1.0], [0.0, 1.0, 2.0]),
    ];
    takes(&mesh, &found, &round);
    assert!(found.closed);
    assert_eq!(found.ways[0].len(), 7);
    assert_eq!(
        found.ways[1],
        found.ways[0].iter().rev().cloned().collect::<Vec<_>>()
    );
    // L5: along the box's top front edge, corner to corner (corners have three edges).
    let edge = picked(&mesh, [0.0, 0.0, 2.0], [1.0, 0.0, 2.0]);
    takes(
        &mesh,
        &edge,
        &[
            ([0.0, 0.0, 2.0], [1.0, 0.0, 2.0]),
            ([1.0, 0.0, 2.0], [2.0, 0.0, 2.0]),
        ],
    );
    assert!(!edge.closed);
}

#[test]
fn points_with_three_five_or_six_edges_end_a_loop() {
    // L6, L7: a triangle grid's points have six edges: the edge alone, straight or diagonal.
    let tris = grid(4, 4, &[], &cells(4, 4));
    takes(
        &tris,
        &picked(&tris, xy(1.0, 2.0), xy(2.0, 2.0)),
        &run((1.0, 2.0), (2.0, 2.0)),
    );
    takes(
        &tris,
        &picked(&tris, xy(1.0, 1.0), xy(2.0, 2.0)),
        &[(xy(1.0, 1.0), xy(2.0, 2.0))],
    );
    // L8: five quads round a point: stops there and at the border.
    let five = five_round();
    let spoke = picked(&five, xy(1.0, 0.0), xy(2.2, 0.0));
    takes(
        &five,
        &spoke,
        &[(xy(0.0, 0.0), xy(1.0, 0.0)), (xy(1.0, 0.0), xy(2.2, 0.0))],
    );
    // L9: a triangle's diagonal gives (2,2) five edges.
    let mixed = grid(
        4,
        4,
        &[],
        &cells(4, 1).iter().map(|&(i, _)| (i, 1)).collect::<Vec<_>>(),
    );
    takes(
        &mixed,
        &picked(&mixed, xy(2.0, 2.0), xy(2.0, 3.0)),
        &run((2.0, 2.0), (2.0, 4.0)),
    );
}

#[test]
fn triangles_round_a_four_edge_point_do_not_stop_a_loop() {
    // L11: through the middle of four triangles, corner to corner.
    let four = four_triangles();
    let found = picked(&four, xy(0.0, 0.0), xy(1.0, 1.0));
    takes(
        &four,
        &found,
        &[(xy(0.0, 0.0), xy(1.0, 1.0)), (xy(1.0, 1.0), xy(2.0, 2.0))],
    );
    // L14: past (2,1), which has four edges and a triangle, up to (2,2), which has five.
    let mesh = grid(3, 3, &[], &[(1, 1)]);
    takes(
        &mesh,
        &picked(&mesh, xy(2.0, 0.0), xy(2.0, 1.0)),
        &run((2.0, 0.0), (2.0, 2.0)),
    );
}

#[test]
fn a_loop_reaching_a_holes_corner_goes_on_along_its_side() {
    // L13: from the outer border to the hole's corner, along the hole's side, on to the far border.
    let hole = grid(4, 4, &[(1, 1), (2, 1), (1, 2), (2, 2)], &[]);
    takes(
        &hole,
        &picked(&hole, xy(1.0, 0.0), xy(1.0, 1.0)),
        &run((1.0, 0.0), (1.0, 4.0)),
    );
}

#[test]
fn a_border_by_triangles_is_taken_all_round() {
    // L10: a triangle grid's whole border, closed.
    let tris = grid(4, 4, &[], &cells(4, 4));
    let found = picked(&tris, xy(1.0, 0.0), xy(2.0, 0.0));
    takes(&tris, &found, &ring((0.0, 0.0), (4.0, 4.0)));
    assert!(found.closed);
    // B5: a 2 x 2 hole in a triangle grid: the hole's whole border.
    let hole = [(1, 1), (2, 1), (1, 2), (2, 2)];
    let holed = grid(4, 4, &hole, &cells(4, 4));
    takes(
        &holed,
        &picked(&holed, xy(1.0, 1.0), xy(2.0, 1.0)),
        &ring((1.0, 1.0), (3.0, 3.0)),
    );
}

#[test]
fn a_border_goes_on_past_points_where_triangles_are() {
    // B6, B7, B9: the bottom row in triangles: the bottom and both sides, not the top, from any
    // of their edges.
    let row: Vec<(u32, u32)> = (0..4).map(|i| (i, 0)).collect();
    let mesh = grid(4, 4, &[], &row);
    let wanted = [
        run((0.0, 0.0), (4.0, 0.0)),
        run((0.0, 0.0), (0.0, 4.0)),
        run((4.0, 0.0), (4.0, 4.0)),
    ]
    .concat();
    takes(&mesh, &picked(&mesh, xy(1.0, 0.0), xy(2.0, 0.0)), &wanted);
    takes(&mesh, &picked(&mesh, xy(0.0, 2.0), xy(0.0, 3.0)), &wanted);
    takes(&mesh, &picked(&mesh, xy(4.0, 2.0), xy(4.0, 3.0)), &wanted);
    // B8: one corner cell in triangles: the bottom and the left side.
    let corner = grid(4, 4, &[], &[(0, 0)]);
    let wanted = [run((0.0, 0.0), (4.0, 0.0)), run((0.0, 0.0), (0.0, 4.0))].concat();
    takes(
        &corner,
        &picked(&corner, xy(1.0, 0.0), xy(2.0, 0.0)),
        &wanted,
    );
}

#[test]
fn a_mesh_box_loop_crosses_its_unwelded_edges() {
    // A MeshBox keeps its sides apart, as Rhino's does; the loop joins edges by place, as Rhino's
    // topology does, so it goes round as on the welded box.
    let mesh = Mesh::mesh_box(&Frame::world(), [2.0; 3], [2, 2, 2]);
    let found = picked(&mesh, [0.0, 1.0, 2.0], [1.0, 1.0, 2.0]);
    assert!(found.closed);
    assert_eq!(found.ways[0].len(), 7);
    // Along an edge of the box, each step names the edges of both sides on it.
    let edge = picked(&mesh, [0.0, 0.0, 2.0], [1.0, 0.0, 2.0]);
    assert_eq!(edge.start.len(), 2);
    assert_eq!(edge.ways.iter().map(Vec::len).sum::<usize>(), 1);
    assert_eq!(edge.edges().len(), 4);
}

#[test]
fn a_subd_crease_is_followed_through_every_point_with_two_creases() {
    // S2: a SubD's border is creased: the whole of it, through the corners.
    let subd = SubD::new(grid(4, 4, &[], &[]));
    let at = |x, y| point(subd.cage(), xy(x, y));
    let border = subd.edge_loop(at(1.0, 0.0), at(2.0, 0.0)).unwrap();
    takes(subd.cage(), &border, &ring((0.0, 0.0), (4.0, 4.0)));
    assert!(border.closed);
    // S5: corners tagged as corners do not stop it either.
    let corners = [at(0.0, 0.0), at(4.0, 0.0), at(4.0, 4.0), at(0.0, 4.0)];
    let tagged = subd.clone().with_corners(&corners);
    let found = tagged.edge_loop(at(1.0, 0.0), at(2.0, 0.0)).unwrap();
    takes(subd.cage(), &found, &ring((0.0, 0.0), (4.0, 4.0)));
    // S4: a hole's border, all round its corners.
    let hole = SubD::new(grid(4, 4, &[(1, 1), (2, 1), (1, 2), (2, 2)], &[]));
    let at_hole = |x, y| point(hole.cage(), xy(x, y));
    let found = hole
        .edge_loop(at_hole(1.0, 1.0), at_hole(2.0, 1.0))
        .unwrap();
    takes(hole.cage(), &found, &ring((1.0, 1.0), (3.0, 3.0)));
    // S6: a crease across the middle, border to border, where three creases meet.
    let middle: Vec<[u32; 2]> = (0..4)
        .map(|i| [at(f64::from(i), 2.0), at(f64::from(i + 1), 2.0)])
        .collect();
    let creased = subd.clone().with_creases(&middle);
    let found = creased.edge_loop(at(1.0, 2.0), at(2.0, 2.0)).unwrap();
    takes(creased.cage(), &found, &run((0.0, 2.0), (4.0, 2.0)));
}

#[test]
fn a_subd_smooth_edge_crosses_a_crease_but_stops_on_one() {
    // S1: border to border, as on a mesh.
    let subd = SubD::new(grid(4, 4, &[], &[]));
    let at = |x, y| point(subd.cage(), xy(x, y));
    let found = subd.edge_loop(at(1.0, 2.0), at(2.0, 2.0)).unwrap();
    takes(subd.cage(), &found, &run((0.0, 2.0), (4.0, 2.0)));
    // S7: straight across a crease along y = 2.
    let middle: Vec<[u32; 2]> = (0..4)
        .map(|i| [at(f64::from(i), 2.0), at(f64::from(i + 1), 2.0)])
        .collect();
    let creased = subd.clone().with_creases(&middle);
    let found = creased.edge_loop(at(2.0, 1.0), at(2.0, 2.0)).unwrap();
    takes(creased.cage(), &found, &run((2.0, 0.0), (2.0, 4.0)));
    // S8: to a hole's corner, where the edge two places round is the hole's creased border.
    let hole = SubD::new(grid(4, 4, &[(1, 1), (2, 1), (1, 2), (2, 2)], &[]));
    let at_hole = |x, y| point(hole.cage(), xy(x, y));
    let found = hole
        .edge_loop(at_hole(1.0, 0.0), at_hole(1.0, 1.0))
        .unwrap();
    takes(hole.cage(), &found, &run((1.0, 0.0), (1.0, 1.0)));
    // S3: round a SubD box, closed.
    let boxed = SubD::new(welded_box());
    let found = boxed
        .edge_loop(
            point(boxed.cage(), [0.0, 1.0, 2.0]),
            point(boxed.cage(), [1.0, 1.0, 2.0]),
        )
        .unwrap();
    assert!(found.closed);
    assert_eq!(found.edges().len(), 8);
}

#[test]
fn there_is_no_loop_where_there_is_no_edge() {
    // A lone quad 0, 1, 3, 2: its diagonals are no edges, and there is no point 9.
    let mesh = grid(1, 1, &[], &[]);
    assert_eq!(mesh.edge_loop(0, 3), None);
    assert_eq!(mesh.edge_loop(1, 2), None);
    assert_eq!(mesh.edge_loop(0, 9), None);
    assert_eq!(SubD::new(mesh).edge_loop(0, 3), None);
}
