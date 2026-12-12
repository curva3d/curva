//! CollapseMeshFace against Rhino 8's, on the 3 × 3 grids measured on 5 December 2026.

use crate::mesh_collapse_edge::tests::{GRID, faces, grid, rhino_box};
use crate::{CollapseRefusal, Mesh, Point};

/// A face that Rhino 8's CollapseMeshFace collapsed on a 3 × 3 grid, and the mesh it left.
struct Measured {
    /// Whether the grid is of triangles, split from each quad's first corner, or of quads.
    triangles: bool,
    /// The face picked.
    face: usize,
    /// The points that went.
    went: &'static [u32],
    /// The faces left.
    faces: &'static [&'static [u32]],
    /// What Rhino left of the face: an edge from the point that stays to the one it left out,
    /// numbered after.
    left: (u32, u32),
}

/// The middle face of the quads, (5, 6, 10, 9): 5 and 6 went into 9, and 10 was left out.
const MIDDLE: Measured = Measured {
    triangles: false,
    face: 4,
    went: &[5, 6],
    faces: &[
        &[0, 1, 7, 4],
        &[1, 2, 7],
        &[2, 3, 5, 7],
        &[6, 4, 7],
        &[7, 5, 9, 8],
        &[6, 7, 11, 10],
        &[7, 8, 12, 11],
        &[8, 9, 13, 12],
    ],
    left: (7, 8),
};

/// A border face of the quads, (1, 2, 6, 5): 6 and 5 went into 2, on the border, and 1 was left
/// out.
const BORDER: Measured = Measured {
    triangles: false,
    face: 1,
    went: &[5, 6],
    faces: &[
        &[0, 1, 2, 4],
        &[3, 5, 2],
        &[4, 2, 7, 6],
        &[8, 7, 2],
        &[2, 5, 9, 8],
        &[6, 7, 11, 10],
        &[7, 8, 12, 11],
        &[8, 9, 13, 12],
    ],
    left: (2, 1),
};

/// The corner face of the quads, (0, 1, 5, 4): 0 and 5 went into 1, and 4 was left out.
const CORNER: Measured = Measured {
    triangles: false,
    face: 0,
    went: &[0, 5],
    faces: &[
        &[1, 4, 0],
        &[1, 2, 5, 4],
        &[3, 0, 7, 6],
        &[0, 4, 8, 7],
        &[4, 5, 9, 8],
        &[6, 7, 11, 10],
        &[7, 8, 12, 11],
        &[8, 9, 13, 12],
    ],
    left: (0, 3),
};

/// An inner face of the triangles, (5, 6, 10): 5 went into 10, and 6 was left out.
const TRIANGLE: Measured = Measured {
    triangles: true,
    face: 8,
    went: &[5],
    faces: &[
        &[0, 1, 9],
        &[0, 9, 4],
        &[1, 2, 5],
        &[1, 5, 9],
        &[2, 3, 6],
        &[2, 6, 5],
        &[4, 9, 8],
        &[4, 8, 7],
        &[5, 6, 10],
        &[5, 10, 9],
        &[7, 8, 12],
        &[7, 12, 11],
        &[8, 9, 13],
        &[8, 13, 12],
        &[9, 10, 14],
        &[9, 14, 13],
    ],
    left: (9, 5),
};

impl Measured {
    fn grid(&self) -> Mesh {
        grid(3, self.triangles)
    }

    /// The points Rhino left: the grid's, less those that went, where they were.
    fn points(&self) -> Vec<Point> {
        (0..16)
            .filter(|v| !self.went.contains(v))
            .map(|v| GRID[v as usize])
            .collect()
    }

    /// The mesh Rhino left.
    fn rhinos(&self) -> Mesh {
        let faces: Vec<Vec<u32>> = self.faces.iter().map(|f| f.to_vec()).collect();
        Mesh::new(self.points(), &faces)
            .unwrap()
            .with_rebuilt_normals()
    }
}

#[test]
fn short_of_the_last_point_the_mesh_is_rhinos() {
    for m in [MIDDLE, BORDER, TRIANGLE] {
        let (out, _) = m.grid().face_joined(m.face, 1).unwrap();
        assert_eq!(faces(&out), m.faces, "face {}", m.face);
        assert_eq!(out.vertices(), m.points(), "face {}", m.face);
    }
}

#[test]
fn the_last_point_closes_the_edge_rhino_leaves() {
    for m in [MIDDLE, BORDER, CORNER, TRIANGLE] {
        let (stays, left) = m.left;
        let (closed, _) = m.rhinos().with_edge_collapsed_onto(stays, left).unwrap();
        let (out, _) = m.grid().with_face_collapsed(m.face).unwrap();
        assert_eq!(faces(&out), faces(&closed), "face {}", m.face);
        assert_eq!(out.vertices(), closed.vertices(), "face {}", m.face);
    }
}

#[test]
fn a_face_goes_into_one_point_that_stays_where_it_was() {
    let (out, number) = grid(3, false).with_face_collapsed(4).unwrap();
    let after: [&[u32]; 8] = [
        &[0, 1, 7, 4],
        &[1, 2, 7],
        &[2, 3, 5, 7],
        &[6, 4, 7],
        &[5, 8, 7],
        &[6, 7, 10, 9],
        &[11, 10, 7],
        &[7, 8, 12, 11],
    ];
    assert_eq!(faces(&out), after);
    assert_eq!(out.vertex_count(), 13);
    // 5, 6 and 10 went into 9, now 7, which stayed where it was; the points after them are
    // numbered down.
    for v in [5, 6, 9, 10] {
        assert_eq!(number[v], Some(7));
    }
    assert_eq!(out.vertices()[7], GRID[9]);
    assert_eq!(
        (number[4], number[11], number[15]),
        (Some(4), Some(8), Some(12))
    );
}

#[test]
fn the_point_that_stays_is_rhinos() {
    // An inner quad listed from each of its corners: its last corner stays, as in Rhino.
    for turn in 0..4 {
        let mut quads = faces(&grid(3, false));
        quads[4].rotate_left(turn);
        let m = Mesh::new(GRID.to_vec(), &quads)
            .unwrap()
            .with_rebuilt_normals();
        let last = quads[4][3];
        let (out, number) = m.with_face_collapsed(4).unwrap();
        let stays = number[last as usize].unwrap();
        assert_eq!(out.vertices()[stays as usize], GRID[last as usize]);
        assert!(quads[4].iter().all(|&c| number[c as usize] == Some(stays)));
    }
    // On the border: the last fixed corner but for the face's last, 2 of (1, 2, 6, 5) and 1 of
    // (0, 1, 5, 4).
    for (face, last_fixed) in [(1, 2), (0, 1)] {
        let m = grid(3, false);
        let (out, number) = m.with_face_collapsed(face).unwrap();
        let stays = number[last_fixed].unwrap();
        assert_eq!(out.vertices()[stays as usize], GRID[last_fixed]);
        let corners = &faces(&m)[face];
        assert!(corners.iter().all(|&c| number[c as usize] == Some(stays)));
    }
}

#[test]
fn an_unwelded_box_stays_closed() {
    // The bottom's first face of a box whose sides have points of their own, (0, 1, 4, 3): the
    // corner 0 and the edges' middles 1 and 3 have copies on the back and left sides, the middle
    // 4 none. 1 stays, and the copies of 0 and 3 come to it too.
    let m = rhino_box(2);
    let (out, number) = m.with_face_collapsed(0).unwrap();
    assert!(out.is_closed());
    assert_eq!((out.vertex_count(), out.face_count()), (49, 23));
    let stays = m.vertices()[1];
    for c in [0, 3, 4] {
        let went = m.vertices()[c];
        assert!(out.vertices().iter().all(|&p| p != went), "{went:?}");
        assert_eq!(out.vertices()[number[c].unwrap() as usize], stays);
    }
    // Rhino 8, measured on 6 December 2026, joined 4 into 1 and 0 into 3 there: the copies of 0
    // went to 3's place, the left side's copy of 3 went, and the face was left as the edge 1-3,
    // closed. Collapsing that edge with 1 staying gives Curva's mesh.
    let mut points = m.vertices().to_vec();
    points[38] = points[3];
    points[45] = points[3];
    let points = (0..)
        .zip(points)
        .filter(|(v, _)| ![0, 4, 46].contains(v))
        .map(|(_, p)| p)
        .collect();
    let mut left: Vec<Vec<u32>> = vec![vec![1, 3, 0], vec![2, 0, 5, 4], vec![0, 3, 6, 5]];
    for a in [7, 8, 10, 11, 16, 17, 19, 20, 25, 26, 28, 29, 34, 35, 37, 38] {
        left.push(vec![a, a + 1, a + 4, a + 3]);
    }
    left.extend([vec![46, 45, 43], vec![43, 44, 47, 46]]);
    left.extend([vec![45, 46, 49, 48], vec![46, 47, 50, 49]]);
    let rhinos = Mesh::new(points, &left).unwrap().with_rebuilt_normals();
    assert!(rhinos.is_closed());
    let (closed, _) = rhinos.with_edge_collapsed_onto(0, 2).unwrap();
    assert_eq!(faces(&out), faces(&closed));
    assert_eq!(out.vertices(), closed.vertices());
}

#[test]
fn what_cannot_be_collapsed_is_refused() {
    // A lone face: Rhino 8 refuses a lone triangle, saying "Cannot collapse last mesh face.", and
    // asks for a face again on a lone quad.
    let quad = Mesh::new(
        vec![GRID[0], GRID[1], GRID[5], GRID[4]],
        &[vec![0, 1, 2, 3]],
    )
    .unwrap();
    assert!(matches!(
        quad.with_face_collapsed(0),
        Err(CollapseRefusal::LastFace)
    ));
    let triangle = Mesh::new(GRID[..3].to_vec(), &[vec![0, 1, 2]]).unwrap();
    assert!(matches!(
        triangle.with_face_collapsed(0),
        Err(CollapseRefusal::LastFace)
    ));
    // Curva's own: either of two triangles would take the other with it.
    let two = Mesh::new(
        grid(1, false).vertices().to_vec(),
        &[vec![0, 1, 3], vec![0, 3, 2]],
    )
    .unwrap();
    assert!(matches!(
        two.with_face_collapsed(0),
        Err(CollapseRefusal::LastFace)
    ));
    // No such face.
    let refused = grid(3, false).with_face_collapsed(9);
    assert!(matches!(refused, Err(CollapseRefusal::NotAFace)));
}
