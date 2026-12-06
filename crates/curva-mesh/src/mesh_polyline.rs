//! Rhino 8's MeshPolyline, as measured on 3 December 2026 (#847): a closed polyline filled with
//! triangles, one point for each corner and none between. The points are sorted by x, then y, then
//! z, and the faces point by the polyline's direction (up when it runs anticlockwise seen from
//! above). The triangles are the constrained Delaunay ones (spade) in the polyline's own plane.
//! Where corners tie on one circle, as a rectangle's do, the triangles depend on the order the
//! points go in, and they go in Rhino's order (see `rhino_order`). A polyline that crosses itself
//! has none, and is filled by ear clipping.

use crate::triangulate::{ear_clip, newell_normal};
use crate::{Mesh, MeshError, Point};
use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};
use std::collections::HashMap;

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: Point) -> Option<Point> {
    let length = dot(a, a).sqrt();
    (length > 0.0).then(|| a.map(|c| c / length))
}

/// Rhino's `ON_3dVector::PerpendicularTo`: a vector at right angles to `v`, made from its two
/// largest parts as openNURBS makes it, so the plane below turns as Rhino's does.
fn perpendicular(v: Point) -> Point {
    let [x, y, z] = v.map(f64::abs);
    let (i, j, a, b) = if y > x {
        if z > y {
            (2, 1, v[2], -v[1])
        } else if z >= x {
            (1, 2, v[1], -v[2])
        } else {
            (1, 0, v[1], -v[0])
        }
    } else if z > x {
        (2, 0, v[2], -v[0])
    } else if z > y {
        (0, 2, v[0], -v[2])
    } else {
        (0, 1, v[0], -v[1])
    };
    let mut out = [0.0; 3];
    out[i] = b;
    out[j] = a;
    out
}

/// The order the corners go into the triangulation, which decides the triangles where corners tie
/// on one circle: up the y-axis of the plane Rhino makes from the polygon's normal
/// (`ON_Plane::CreateFromNormal`, its x-axis from `perpendicular`), then along its x-axis, measured
/// from the first corner. A flat polygon facing up goes by y, then x; facing down, by y, then x
/// the other way. Measured in Rhino 8 on 5 December 2026 (#946): this gave Rhino's triangles on
/// square and 2 × 2 holes, a hexagon and rectangles, except two, where Rhino's diagonal changed
/// with the corner its loop started at.
fn rhino_order(points: &[Point]) -> Option<Vec<usize>> {
    let normal = unit(newell_normal(points))?;
    let x = unit(perpendicular(normal))?;
    let y = unit(cross(normal, x))?;
    let first = *points.first()?;
    let key = |p: Point| {
        let d = [p[0] - first[0], p[1] - first[1], p[2] - first[2]];
        (dot(d, y), dot(d, x))
    };
    let mut order: Vec<usize> = (0..points.len()).collect();
    order.sort_by(|&a, &b| {
        let (ka, kb) = (key(points[a]), key(points[b]));
        let along = |p: f64, q: f64| p.partial_cmp(&q).unwrap_or(std::cmp::Ordering::Equal);
        along(ka.0, kb.0).then_with(|| along(ka.1, kb.1))
    });
    Some(order)
}

/// The points laid flat on the plane their polygon faces, anticlockwise; `None` without an area.
fn flat(points: &[Point]) -> Option<Vec<[f64; 2]>> {
    let normal = unit(newell_normal(points))?;
    let least = (0..3).min_by(|&i, &j| normal[i].abs().total_cmp(&normal[j].abs()))?;
    let mut axis = [0.0; 3];
    axis[least] = 1.0;
    let u = unit(cross(axis, normal))?;
    let v = cross(normal, u);
    Some(points.iter().map(|&p| [dot(p, u), dot(p, v)]).collect())
}

/// Whether `p` is inside the polygon: a line from it to one side crosses an odd number of edges.
fn inside(polygon: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut within = false;
    for (k, a) in polygon.iter().enumerate() {
        let b = polygon[(k + 1) % polygon.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1])
        {
            within = !within;
        }
    }
    within
}

/// The constrained Delaunay triangles of a polygon, as its point numbers; `None` when it crosses or
/// touches itself.
fn delaunay(points: &[Point]) -> Option<Vec<[usize; 3]>> {
    let flat = flat(points)?;
    let mut triangulation = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
    let mut handles = vec![None; flat.len()];
    let mut number = HashMap::new();
    for k in rhino_order(points)? {
        let handle = triangulation
            .insert(Point2::new(flat[k][0], flat[k][1]))
            .ok()?;
        if number.insert(handle, k).is_some() {
            return None;
        }
        handles[k] = Some(handle);
    }
    let handles: Vec<_> = handles.into_iter().collect::<Option<_>>()?;
    for (k, &from) in handles.iter().enumerate() {
        let to = handles[(k + 1) % handles.len()];
        if !triangulation.can_add_constraint(from, to) {
            return None;
        }
        triangulation.add_constraint(from, to);
    }
    let mut out = Vec::with_capacity(flat.len().saturating_sub(2));
    for face in triangulation.inner_faces() {
        let corners = face.vertices().map(|v| number.get(&v.fix()).copied());
        let [Some(a), Some(b), Some(c)] = corners else {
            return None;
        };
        let middle = [0, 1].map(|i| (flat[a][i] + flat[b][i] + flat[c][i]) / 3.0);
        if inside(&flat, middle) {
            out.push([a, b, c]);
        }
    }
    (out.len() + 2 == points.len()).then_some(out)
}

/// A polygon's triangles as Rhino lays them in MeshPolyline, FillMeshHole and FillMeshHoles (the
/// same on every polygon measured): the constrained Delaunay ones, by ear clipping when it crosses
/// itself. Each runs the polygon's way round; none with fewer than three corners.
pub(crate) fn polygon_triangles(points: &[Point]) -> Vec<[usize; 3]> {
    delaunay(points).unwrap_or_else(|| {
        if points.len() < 3 {
            Vec::new()
        } else {
            ear_clip(points)
        }
    })
}

impl Mesh {
    /// A closed polyline filled with triangles, as Rhino's MeshPolyline (see the module notes).
    /// `points` are its corners, the first not repeated at the end.
    ///
    /// # Errors
    /// With fewer than three corners, or points that are not finite numbers.
    // CUSTOM MESH OPERATION: mesh-polyline
    pub fn from_polyline(points: &[Point]) -> Result<Self, MeshError> {
        let triangles = polygon_triangles(points);
        let mut order: Vec<usize> = (0..points.len()).collect();
        order.sort_by(|&a, &b| {
            (0..3)
                .map(|i| points[a][i].total_cmp(&points[b][i]))
                .find(|o| o.is_ne())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut place = vec![0_u32; points.len()];
        for (new, &old) in order.iter().enumerate() {
            place[old] = u32::try_from(new).unwrap_or(u32::MAX);
        }
        let faces: Vec<[u32; 3]> = triangles.iter().map(|t| t.map(|v| place[v])).collect();
        let sorted = order.iter().map(|&v| points[v]).collect();
        Ok(Self::new(sorted, &faces)?.with_rebuilt_normals())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Attribute, Mesh, Point};

    /// Each face's point numbers in order, and the faces in order.
    fn faces(m: &Mesh) -> Vec<Vec<u32>> {
        sorted(m.faces().map(<[u32]>::to_vec).collect())
    }

    fn sorted(mut faces: Vec<Vec<u32>>) -> Vec<Vec<u32>> {
        for f in &mut faces {
            f.sort_unstable();
        }
        faces.sort();
        faces
    }

    fn mesh(points: &[[f64; 2]]) -> Mesh {
        let points: Vec<Point> = points.iter().map(|&[x, y]| [x, y, 0.0]).collect();
        Mesh::from_polyline(&points).unwrap()
    }

    const L: [[f64; 2]; 6] = [
        [0.0, 0.0],
        [4.0, 0.0],
        [4.0, 1.0],
        [1.0, 1.0],
        [1.0, 4.0],
        [0.0, 4.0],
    ];

    #[test]
    fn an_l_has_rhinos_points_and_triangles() {
        let m = mesh(&L);
        let rhino = [
            [0.0, 0.0],
            [0.0, 4.0],
            [1.0, 1.0],
            [1.0, 4.0],
            [4.0, 0.0],
            [4.0, 1.0],
        ];
        assert_eq!(m.vertices(), rhino.map(|[x, y]| [x, y, 0.0]));
        let rhino = [[2, 0, 4], [5, 2, 4], [1, 2, 3], [0, 2, 1]];
        assert_eq!(faces(&m), sorted(rhino.map(|f| f.to_vec()).to_vec()));
        assert!((m.area() - 7.0).abs() < 1e-12);
    }

    #[test]
    fn faces_point_by_the_polylines_direction_as_in_rhino() {
        let mut back = L;
        back.reverse();
        for (points, up) in [(L, 1.0), (back, -1.0)] {
            let m = mesh(&points);
            let all = Attribute::PerVertex(vec![[0.0, 0.0, up]; 6]);
            assert_eq!(m.normals(), &all);
        }
    }

    #[test]
    fn a_twisted_quad_has_rhinos_diagonal_and_normals() {
        let points = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 1.0],
            [0.0, 1.0, 0.0],
        ];
        let m = Mesh::from_polyline(&points).unwrap();
        assert_eq!(faces(&m), [[0, 1, 2], [1, 2, 3]]);
        let Attribute::PerVertex(n) = m.normals() else {
            panic!("one normal per point")
        };
        let rhino = [-0.325, -0.325, 0.888];
        assert!((0..3).all(|i| (n[1][i] - rhino[i]).abs() < 1e-3), "{n:?}");
    }

    #[test]
    fn a_rectangles_diagonal_is_rhinos_where_its_corners_tie() {
        // Rhino 8's MeshPolyline on a 4 × 3 rectangle, whose corners lie on one circle (#946),
        // points numbered as sorted: anticlockwise from (0,0), then clockwise from (0,0). Started
        // at (4,3), anticlockwise, Rhino took the other diagonal.
        let acw = mesh(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]);
        assert_eq!(faces(&acw), sorted(vec![vec![2, 1, 0], vec![1, 2, 3]]));
        let cw = mesh(&[[0.0, 0.0], [0.0, 3.0], [4.0, 3.0], [4.0, 0.0]]);
        assert_eq!(faces(&cw), sorted(vec![vec![0, 3, 2], vec![3, 0, 1]]));
    }

    #[test]
    fn rhinos_plane_turns_as_open_nurbs_turns_it() {
        // ON_Plane::CreateFromNormal: facing up, x along x; facing down, along -x; facing -y (a
        // rectangle in XZ, as measured for MeshPolyline's texture), along -z.
        assert_eq!(super::perpendicular([0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
        assert_eq!(super::perpendicular([0.0, 0.0, -1.0]), [-1.0, 0.0, 0.0]);
        assert_eq!(super::perpendicular([0.0, -1.0, 0.0]), [0.0, 0.0, -1.0]);
    }

    #[test]
    fn regular_polygons_have_two_triangles_fewer_than_corners() {
        for n in [3_u32, 4, 5, 8, 40] {
            let at = |k: u32| std::f64::consts::TAU * f64::from(k) / f64::from(n);
            let points: Vec<[f64; 2]> = (0..n).map(|k| [at(k).cos(), at(k).sin()]).collect();
            let m = mesh(&points);
            assert_eq!(m.face_count(), n as usize - 2);
            assert_eq!(m.vertex_count(), n as usize);
            let area = f64::from(n) / 2.0 * at(1).sin();
            assert!((m.area() - area).abs() < 1e-9, "{n}");
        }
    }

    #[test]
    fn a_polyline_that_crosses_itself_is_still_filled() {
        let m = mesh(&[[0.0, 0.0], [4.0, 4.0], [4.0, 0.0], [0.0, 3.0]]);
        assert_eq!(m.face_count(), 2);
    }
}
