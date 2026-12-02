//! Rhino 8's RebuildMesh, as measured on 3 December 2026 (#847): the mesh is stripped to its points
//! and faces. Points no face uses go, as do texture coordinates and colours unless asked to stay;
//! faces keep their order, corners and direction (unwelded edges, duplicates and turned faces too);
//! normals are worked out again with every face counting the same, whatever its size. Rhino turns
//! n-gons back into the quads and triangles they are made of; a face of more than four corners here
//! is one polygon, and becomes triangles.

use crate::mesh::NewCorner;
use crate::{Attribute, Mesh};

impl Mesh {
    /// The mesh made again from its points and faces, as Rhino's RebuildMesh (see the module
    /// notes), with its texture coordinates and colours only when asked.
    // CUSTOM MESH OPERATION: rebuild-mesh
    #[must_use]
    pub fn rebuilt_plain(&self, keep_texture: bool, keep_colours: bool) -> Self {
        let mut mesh = self.without_large_faces().without_unused_vertices().0;
        if !keep_texture {
            mesh = mesh.clone().with_texture(Attribute::None).unwrap_or(mesh);
        }
        if !keep_colours {
            mesh = mesh.clone().with_colours(Attribute::None).unwrap_or(mesh);
        }
        mesh.with_normals_weighed(|n| {
            let length = n[0].hypot(n[1]).hypot(n[2]);
            if length > 0.0 {
                n.map(|c| c / length)
            } else {
                n
            }
        })
    }

    /// The mesh with each face of more than four corners split into triangles.
    fn without_large_faces(&self) -> Self {
        if self.faces().all(|f| f.len() <= 4) {
            return self.clone();
        }
        let corner = |c: usize| NewCorner {
            vertex: self.corners()[c],
            from: c,
            flip: false,
        };
        let split = self.triangles();
        let mut pieces: Vec<Vec<[u32; 3]>> = vec![Vec::new(); self.face_count()];
        for (&face, &corners) in split.faces.iter().zip(&split.corners) {
            pieces[face as usize].push(corners);
        }
        let mut faces: Vec<Vec<NewCorner>> = Vec::new();
        for (f, triangles) in pieces.iter().enumerate() {
            if self.face(f).len() <= 4 {
                faces.push(self.face_range(f).map(corner).collect());
            } else {
                faces.extend(
                    triangles
                        .iter()
                        .map(|t| t.iter().map(|&c| corner(c as usize)).collect()),
                );
            }
        }
        self.rebuilt(&self.all_vertices(), &faces)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Mesh, Point};

    /// Rhino's first measured mesh: a point no face uses, then a unit square, with data on each.
    fn square_with_data() -> Mesh {
        let points = vec![
            [9.0, 9.0, 9.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        Mesh::new(points, &[[1, 2, 3, 4]])
            .unwrap()
            .with_texture(Attribute::PerVertex(
                (0..5).map(|i| [f64::from(i) / 8.0, 0.0]).collect(),
            ))
            .unwrap()
            .with_colours(Attribute::PerVertex(
                [0.0, 0.1, 0.2, 0.3, 0.4].map(|r| [r, 0.0, 0.0]).to_vec(),
            ))
            .unwrap()
            .with_normals(Attribute::PerVertex(vec![[1.0, 0.0, 0.0]; 5]))
            .unwrap()
    }

    #[test]
    fn unused_points_and_data_go_and_wrong_normals_are_put_right_as_in_rhino() {
        let m = square_with_data().rebuilt_plain(false, false);
        assert_eq!((m.vertex_count(), m.face(0)), (4, &[0, 1, 2, 3][..]));
        assert!(m.texture().is_none() && m.colours().is_none());
        let up = Attribute::PerVertex(vec![[0.0, 0.0, 1.0]; 4]);
        assert_eq!(m.normals(), &up);
    }

    #[test]
    fn each_option_keeps_its_own_data_with_its_points_as_in_rhino() {
        let texture = square_with_data().rebuilt_plain(true, false);
        let kept = vec![[0.125, 0.0], [0.25, 0.0], [0.375, 0.0], [0.5, 0.0]];
        assert_eq!(texture.texture(), &Attribute::PerVertex(kept));
        assert!(texture.colours().is_none());
        let colours = square_with_data().rebuilt_plain(false, true);
        let kept = [0.1, 0.2, 0.3, 0.4].map(|r| [r, 0.0, 0.0]).to_vec();
        assert_eq!(colours.colours(), &Attribute::PerVertex(kept));
        assert!(colours.texture().is_none());
    }

    #[test]
    fn every_face_counts_the_same_in_the_normals_as_in_rhino() {
        let points: Vec<Point> = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 5.0],
            [1.0, 1.0, 5.0],
        ];
        let m = Mesh::new(points, &[[0, 1, 2, 3], [1, 4, 5, 2]]).unwrap();
        let rebuilt = m.rebuilt_plain(false, false);
        let Attribute::PerVertex(n) = rebuilt.normals() else {
            panic!("one normal per point")
        };
        let h = 0.5_f64.sqrt();
        let rhino = [
            [0.0, 0.0, 1.0],
            [-h, 0.0, h],
            [-h, 0.0, h],
            [0.0, 0.0, 1.0],
            [-1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
        ];
        for (a, b) in n.iter().zip(rhino) {
            assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-12), "{a:?} {b:?}");
        }
    }

    #[test]
    fn unwelded_edges_and_duplicate_and_turned_faces_stay_as_in_rhino() {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut points: Vec<Point> = square.map(|[x, y]| [x, y, 0.0]).to_vec();
        points.extend(square.map(|[x, y]| [x + 1.0, y, 0.0]));
        let faces = [[0, 1, 2, 3], [0, 1, 2, 3], [4, 5, 6, 7], [7, 6, 5, 4]];
        let m = Mesh::new(points, &faces).unwrap();
        let rebuilt = m.rebuilt_plain(false, false);
        assert_eq!(rebuilt.vertices(), m.vertices());
        assert!(rebuilt.faces().eq(m.faces()));
    }

    #[test]
    fn a_large_face_becomes_triangles_and_the_others_stay() {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [2.0, 0.5, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
        ];
        let m = Mesh::new(points, &[vec![0, 1, 2, 3, 4], vec![5, 6, 1, 0]]).unwrap();
        let rebuilt = m.rebuilt_plain(false, false);
        let sizes: Vec<usize> = rebuilt.faces().map(<[u32]>::len).collect();
        assert_eq!(sizes, [3, 3, 3, 4]);
        assert!((rebuilt.area() - m.area()).abs() < 1e-12);
    }
}
