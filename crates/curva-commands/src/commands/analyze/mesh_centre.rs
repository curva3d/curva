//! The centres of a mesh's area and volume, as Rhino's AreaCentroid and VolumeCentroid give for
//! meshes (#925). Worked out from its triangles, each measured from the mesh's own middle, so a
//! mesh far from the origin keeps its digits.

use curva_kernel::Point;
use curva_mesh::Mesh;

/// The middle of the mesh's bounding box, from which its triangles are measured.
fn middle(mesh: &Mesh) -> Option<Point> {
    let (lo, hi) = mesh.bounds()?;
    Some(std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0))
}

/// Its triangles' corners, measured from `from`.
fn triangles(mesh: &Mesh, from: Point) -> Vec<[Point; 3]> {
    let at = |v: u32| {
        let p = mesh.vertices()[v as usize];
        [p[0] - from[0], p[1] - from[1], p[2] - from[2]]
    };
    mesh.triangles()
        .triangles
        .iter()
        .map(|&[a, b, c]| [at(a), at(b), at(c)])
        .collect()
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `sum / weight`, moved back by `from`; `None` when nothing was weighed.
fn centre(sum: Point, weight: f64, from: Point) -> Option<Point> {
    (weight.abs() > f64::EPSILON).then(|| std::array::from_fn(|i| sum[i] / weight + from[i]))
}

/// The centre of its area: each triangle's middle, weighted by its area.
pub(crate) fn area_centre(mesh: &Mesh) -> Option<Point> {
    let from = middle(mesh)?;
    let (mut sum, mut total) = ([0.0; 3], 0.0);
    for [a, b, c] in triangles(mesh, from) {
        let n = cross(sub(b, a), sub(c, a));
        let area = dot(n, n).sqrt() / 2.0;
        for i in 0..3 {
            sum[i] += area * (a[i] + b[i] + c[i]) / 3.0;
        }
        total += area;
    }
    centre(sum, total, from)
}

/// The centre of the volume it encloses, when it is closed: the tetrahedra from its middle to
/// each triangle, each weighted by its signed volume, so faces pointing inwards still give the
/// right centre.
pub(crate) fn volume_centre(mesh: &Mesh) -> Option<Point> {
    if !mesh.is_closed() {
        return None;
    }
    let from = middle(mesh)?;
    let (mut sum, mut total) = ([0.0; 3], 0.0);
    for [a, b, c] in triangles(mesh, from) {
        let volume = dot(a, cross(b, c)) / 6.0;
        for i in 0..3 {
            sum[i] += volume * (a[i] + b[i] + c[i]) / 4.0;
        }
        total += volume;
    }
    centre(sum, total, from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_mesh::Frame;

    /// Rhino 8, `MeshBox 0,0,0 2,2,0 2` at 10 faces a side, 5 December 2026 (#925): both
    /// centroids at 1,1,1.
    #[test]
    fn a_mesh_box_has_its_centres_in_its_middle() {
        let mesh = Mesh::mesh_box(&Frame::world(), [2.0; 3], [10, 10, 10]);
        for found in [area_centre(&mesh), volume_centre(&mesh)] {
            let found = found.unwrap();
            assert!(found.iter().all(|c| (c - 1.0).abs() < 1e-9), "{found:?}");
        }
    }

    #[test]
    fn a_lopsided_closed_mesh_far_away_keeps_its_centre() {
        // A tetrahedron's volume centre is its corners' mean; its area centre is not.
        let corners = [[0.0; 3], [4.0, 0.0, 0.0], [0.0, 4.0, 0.0], [0.0, 0.0, 4.0]];
        let far = corners.map(|p| [p[0] + 1e8, p[1] - 2e8, p[2] + 3e7]);
        let faces: Vec<Vec<u32>> = vec![vec![0, 2, 1], vec![0, 1, 3], vec![0, 3, 2], vec![1, 2, 3]];
        let mesh = Mesh::new(far.to_vec(), &faces).unwrap();
        let found = volume_centre(&mesh).unwrap();
        let want = [1.0 + 1e8, 1.0 - 2e8, 1.0 + 3e7];
        assert!(
            (0..3).all(|i| (found[i] - want[i]).abs() < 1e-6),
            "{found:?}"
        );
        // Inside out, the same centre.
        let found = volume_centre(&mesh.flipped()).unwrap();
        assert!(
            (0..3).all(|i| (found[i] - want[i]).abs() < 1e-6),
            "{found:?}"
        );
    }

    #[test]
    fn an_open_mesh_has_an_area_centre_but_no_volume_centre() {
        let square = vec![[0.0; 3], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0], [0.0, 2.0, 0.0]];
        let mesh = Mesh::new(square, &[vec![0, 1, 2, 3]]).unwrap();
        assert_eq!(volume_centre(&mesh), None);
        let found = area_centre(&mesh).unwrap();
        assert!((found[0] - 1.0).abs() < 1e-12 && (found[1] - 1.0).abs() < 1e-12);
    }
}
