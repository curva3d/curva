//! AddNgonsToMesh: connected triangles that lie in one plane are grouped into one n-gon each.
//! Measured in Rhino 8 (12 Dec 2026, headless, slot aardvark; whole-object preselection, no picks;
//! the document's absolute tolerance is 0.001):
//! - two triangles sharing an edge, and a fan of four triangles round a centre: "2 faces were
//!   merged into 1 n-gons" and "4 faces were merged into 1 n-gons". The triangles stay; the n-gon's
//!   boundary is the outer loop (4 corners; the centre is not on it).
//! - a pair with one corner lifted off the first triangle's plane: merged at lifts of 0.0005 and
//!   0.0009, not at 0.0011 or 0.0015, at both size 10 and size 1000. The angle between the two
//!   triangles does not count: a 90 degree fold 0.0007 off the plane merged.
//! - a fan of five triangles whose rim rises 0.0004 per corner: forward order merged faces 0 and 1;
//!   reversed, faces 2 and 3. So each group grows from a seed, and the groups are tried in face
//!   order, the first seed whose group has two faces winning.
//! - a coplanar pair beside a triangle folded at 90 degrees: the pair merged, the folded one stayed.
//! - two triangles touching at one corner, and a single triangle: not merged.
//! - a ring of eight coplanar triangles round a hole: "8 faces were merged into 1 n-gons", with an
//!   n-gon whose boundary is the outer 4 corners only.
//!
//! Curva keeps a face of any number of corners, so a group with one boundary loop becomes one
//! polygon face: that loop, in the triangles' direction. A ring cannot be one face (a face has no
//! hole), so it stays as its triangles, grouped with its outer and inner loops (see
//! [`Mesh::ngon_groups`]). Rhino draws the n-gon over the whole square, its outer loop only; Curva
//! keeps the hole, because the triangles are the surface.
//!
//! The command is AddNgonsToMesh, in curva-commands.

use crate::mesh::NewCorner;
use crate::{Mesh, NgonGroup, Point};
use std::collections::{HashMap, HashSet};

fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Mesh {
    /// The mesh with each group of connected triangles whose corners all lie within `tolerance` of
    /// the plane of the group's seed triangle made into one polygon face, its boundary loop. A
    /// group whose boundary is more than one loop (a ring) stays as its triangles, grouped with its
    /// loops (see [`Mesh::ngon_groups`]). See the module notes.
    #[must_use]
    pub fn with_ngons(&self, tolerance: f64) -> Self {
        self.with_ngons_counted(tolerance).0
    }

    /// `with_ngons`, and the number of faces merged and of n-gons made. Each group made into an
    /// n-gon counts its faces and one n-gon, a ring too.
    #[must_use]
    // CUSTOM MESH OPERATION: mesh-add-ngons
    pub fn with_ngons_counted(&self, tolerance: f64) -> (Self, usize, usize) {
        let n = self.face_count();
        let unit: Vec<Option<Point>> = (0..n).map(|f| self.triangle_normal(f)).collect();
        let mut across: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for f in (0..n).filter(|&f| unit[f].is_some()) {
            let v = self.face(f);
            for (k, &a) in v.iter().enumerate() {
                let b = v[(k + 1) % 3];
                across.entry((a.min(b), a.max(b))).or_default().push(f);
            }
        }
        let mut claimed = vec![false; n];
        let mut absorbed = vec![false; n];
        let mut polygon_at: HashMap<usize, Vec<NewCorner>> = HashMap::new();
        let mut rings: Vec<Vec<usize>> = Vec::new();
        for (seed, seed_unit) in unit.iter().enumerate() {
            let Some(normal) = *seed_unit else { continue };
            if claimed[seed] {
                continue;
            }
            let origin = self.vertices()[self.face(seed)[0] as usize];
            let near =
                |w: u32| dot(minus(self.vertices()[w as usize], origin), normal).abs() <= tolerance;
            let mut group = vec![seed];
            let mut seen: HashSet<usize> = HashSet::new();
            seen.insert(seed);
            let mut at = 0;
            while at < group.len() {
                let f = group[at];
                at += 1;
                let v = self.face(f);
                for (k, &a) in v.iter().enumerate() {
                    let b = v[(k + 1) % 3];
                    let Some(list) = across.get(&(a.min(b), a.max(b))) else {
                        continue;
                    };
                    for &g in list {
                        if claimed[g] || !seen.insert(g) {
                            continue;
                        }
                        if self.face(g).iter().all(|&w| near(w)) {
                            group.push(g);
                        }
                    }
                }
            }
            if group.len() < 2 {
                continue;
            }
            for &f in &group {
                claimed[f] = true;
            }
            match self.boundary_loop(&group) {
                Some(corners) => {
                    for &f in &group {
                        absorbed[f] = true;
                    }
                    let first = group.iter().copied().min().unwrap_or(seed);
                    polygon_at.insert(first, corners);
                }
                None if self
                    .triangle_boundary(&group)
                    .is_some_and(|loops| loops.len() > 1) =>
                {
                    rings.push(group);
                }
                None => {}
            }
        }
        let merged =
            absorbed.iter().filter(|&&a| a).count() + rings.iter().map(Vec::len).sum::<usize>();
        let ngons = polygon_at.len() + rings.len();
        (self.made_from(&absorbed, polygon_at, rings), merged, ngons)
    }

    /// The mesh made from the faces `with_ngons` keeps: each polygon of `polygon_at`, and each face
    /// not `absorbed`, with each of `rings` made into an n-gon group.
    fn made_from(
        &self,
        absorbed: &[bool],
        mut polygon_at: HashMap<usize, Vec<NewCorner>>,
        rings: Vec<Vec<usize>>,
    ) -> Self {
        let mut faces: Vec<Vec<NewCorner>> = Vec::with_capacity(absorbed.len());
        let mut made_at = vec![usize::MAX; absorbed.len()];
        for (f, &is_absorbed) in absorbed.iter().enumerate() {
            if let Some(corners) = polygon_at.remove(&f) {
                faces.push(corners);
            } else if !is_absorbed {
                made_at[f] = faces.len();
                faces.push(
                    self.face_range(f)
                        .map(|c| NewCorner {
                            vertex: self.corners()[c],
                            from: c,
                            flip: false,
                        })
                        .collect(),
                );
            }
        }
        let made = self.rebuilt(&self.all_vertices(), &faces);
        let groups: Vec<NgonGroup> = rings
            .into_iter()
            .filter_map(|ring| ring_group(&made, ring.iter().map(|&f| made_at[f]).collect()))
            .collect();
        made.with_ngon_groups_unchecked(groups)
    }

    /// The unit normal of a triangle, or `None` when it is not a triangle or has no area.
    fn triangle_normal(&self, f: usize) -> Option<Point> {
        let v = self.face(f);
        if v.len() != 3 {
            return None;
        }
        let p = self.vertices();
        let n = cross(
            minus(p[v[1] as usize], p[v[0] as usize]),
            minus(p[v[2] as usize], p[v[0] as usize]),
        );
        let length = dot(n, n).sqrt();
        if !length.is_finite() || length <= 0.0 {
            return None;
        }
        Some([n[0] / length, n[1] / length, n[2] / length])
    }

    /// The boundary of a group of triangles as one loop of corners in the triangles' direction, or
    /// `None` when the boundary is more than one loop (a ring) or pinched at a corner.
    fn boundary_loop(&self, group: &[usize]) -> Option<Vec<NewCorner>> {
        let corners = self.corners();
        let mut edges: Vec<(u32, u32, usize)> = Vec::with_capacity(3 * group.len());
        for &f in group {
            let start = self.face_range(f).start;
            for k in 0..3 {
                edges.push((corners[start + k], corners[start + (k + 1) % 3], start + k));
            }
        }
        let directed: HashSet<(u32, u32)> = edges.iter().map(|&(a, b, _)| (a, b)).collect();
        let boundary: Vec<(u32, u32, usize)> = edges
            .into_iter()
            .filter(|&(a, b, _)| !directed.contains(&(b, a)))
            .collect();
        let mut next: HashMap<u32, (u32, usize)> = HashMap::with_capacity(boundary.len());
        for &(a, b, c) in &boundary {
            if next.insert(a, (b, c)).is_some() {
                return None;
            }
        }
        let start = boundary.first()?.0;
        let mut loop_corners = Vec::with_capacity(boundary.len());
        let mut v = start;
        loop {
            let &(to, from) = next.get(&v)?;
            loop_corners.push(NewCorner {
                vertex: v,
                from,
                flip: false,
            });
            v = to;
            if v == start || loop_corners.len() > boundary.len() {
                break;
            }
        }
        (v == start && loop_corners.len() == boundary.len()).then_some(loop_corners)
    }
}

/// The triangles `faces` of `mesh` as an n-gon group, its outer loop (the one of largest area)
/// first. `None` unless they bound more than one loop, or a face is out of range.
fn ring_group(mesh: &Mesh, faces: Vec<usize>) -> Option<NgonGroup> {
    if faces.iter().any(|&f| f >= mesh.face_count()) {
        return None;
    }
    let mut loops = mesh.triangle_boundary(&faces)?;
    if loops.len() < 2 {
        return None;
    }
    let area = |lp: &[u32]| loop_area(mesh.vertices(), lp);
    let outer = (0..loops.len()).max_by(|&a, &b| area(&loops[a]).total_cmp(&area(&loops[b])))?;
    loops.swap(0, outer);
    Some(NgonGroup::new(faces, loops))
}

/// Twice the area of a loop of points, as the length of Newell's vector (enough to compare loops).
fn loop_area(points: &[Point], lp: &[u32]) -> f64 {
    let mut sum = [0.0_f64; 3];
    for (k, &a) in lp.iter().enumerate() {
        let p = points[a as usize];
        let q = points[lp[(k + 1) % lp.len()] as usize];
        sum[0] += p[1] * q[2] - p[2] * q[1];
        sum[1] += p[2] * q[0] - p[0] * q[2];
        sum[2] += p[0] * q[1] - p[1] * q[0];
    }
    dot(sum, sum).sqrt()
}

#[cfg(test)]
mod tests {
    use crate::{Mesh, Point};

    /// The document's absolute tolerance in Rhino 8, measured.
    const TOLERANCE: f64 = 0.001;

    /// Triangles (0, 1, 2) on z = 0 and (0, 2, 3), with corner 3 lifted `lift` off that plane.
    fn pair(size: f64, lift: f64) -> Mesh {
        Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [size, 0.0, 0.0],
                [size, size, 0.0],
                [0.0, size, lift],
            ],
            &[vec![0u32, 1, 2], vec![0, 2, 3]][..],
        )
        .unwrap()
    }

    /// A fan of five triangles round corner 0, whose rim rises `step` per corner.
    fn fan(step: f64, reversed: bool) -> Mesh {
        let mut points: Vec<Point> = vec![[0.0, 0.0, 0.0]];
        for k in 0..6_u32 {
            let a = std::f64::consts::PI / 3.0 * f64::from(k);
            points.push([10.0 * a.cos(), 10.0 * a.sin(), f64::from(k) * step]);
        }
        let mut faces: Vec<Vec<u32>> = (0..5_u32).map(|k| vec![0, k + 1, k + 2]).collect();
        if reversed {
            faces.reverse();
        }
        Mesh::new(points, &faces[..]).unwrap()
    }

    #[test]
    fn two_coplanar_triangles_become_one_quad() {
        let m = pair(10.0, 0.0).with_ngons(TOLERANCE);
        assert_eq!(m.face_count(), 1);
        assert_eq!(m.face(0).len(), 4);
    }

    #[test]
    fn a_corner_within_the_tolerance_joins_and_beyond_it_does_not() {
        // Measured in Rhino 8 at sizes 10 and 1000: lifts of 0.0005 and 0.0009 merged; 0.0011 and
        // 0.0015 did not.
        for size in [10.0, 1000.0] {
            assert_eq!(pair(size, 0.0005).with_ngons(TOLERANCE).face_count(), 1);
            assert_eq!(pair(size, 0.0009).with_ngons(TOLERANCE).face_count(), 1);
            assert_eq!(pair(size, 0.0011).with_ngons(TOLERANCE).face_count(), 2);
            assert_eq!(pair(size, 0.0015).with_ngons(TOLERANCE).face_count(), 2);
        }
    }

    #[test]
    fn the_angle_between_the_triangles_does_not_count() {
        // Measured in Rhino 8: a 90 degree fold 0.0007 off the first triangle's plane merged.
        let fold = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [0.001, 0.0, 0.0],
                [0.001, 0.001, 0.0],
                [0.0005, 0.0005, 0.000_707],
            ],
            &[vec![0u32, 1, 2], vec![0, 2, 3]][..],
        )
        .unwrap();
        assert_eq!(fold.with_ngons(TOLERANCE).face_count(), 1);
    }

    #[test]
    fn a_fan_of_five_joins_from_the_first_seed_in_face_order() {
        // Measured in Rhino 8 with the rim rising 0.0004 per corner: forward order merged faces 0
        // and 1; reversed, faces 2 and 3.
        let forward = fan(0.0004, false).with_ngons(TOLERANCE);
        assert_eq!(forward.face_count(), 4);
        let mut corners = forward.face(0).to_vec();
        corners.sort_unstable();
        assert_eq!(corners, vec![0, 1, 2, 3]);

        let reversed = fan(0.0004, true).with_ngons(TOLERANCE);
        assert_eq!(reversed.face_count(), 4);
        assert_eq!(reversed.face(0).len(), 3);
        assert_eq!(reversed.face(1).len(), 3);
        let mut corners = reversed.face(2).to_vec();
        corners.sort_unstable();
        assert_eq!(corners, vec![0, 2, 3, 4]);
        assert_eq!(reversed.face(3).len(), 3);
    }

    #[test]
    fn a_coplanar_pair_joins_and_a_folded_triangle_beside_it_stays() {
        // Measured in Rhino 8: the pair became one n-gon of 4 corners; the folded triangle stayed.
        let m = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [0.0, 10.0, 0.0],
                [-10.0, 5.0, 10.0],
            ],
            &[vec![0u32, 1, 2], vec![0, 2, 3], vec![0, 3, 4]][..],
        )
        .unwrap();
        assert_eq!(m.with_ngons(TOLERANCE).face_count(), 2);
    }

    #[test]
    fn triangles_touching_at_a_corner_or_standing_alone_are_not_joined() {
        let touching = Mesh::new(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, 0.0],
                [20.0, 10.0, 0.0],
                [20.0, 20.0, 0.0],
            ],
            &[vec![0u32, 1, 2], vec![2, 3, 4]][..],
        )
        .unwrap();
        assert_eq!(touching.with_ngons(TOLERANCE).face_count(), 2);
        let single = Mesh::new(
            vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]],
            &[vec![0u32, 1, 2]][..],
        )
        .unwrap();
        assert_eq!(single.with_ngons(TOLERANCE).face_count(), 1);
    }

    #[test]
    fn a_ring_round_a_hole_stays_as_triangles_grouped_with_its_loops() {
        // Rhino 8 makes one n-gon over the outer 4 corners. A face cannot have a hole, so the eight
        // triangles stay, and the group keeps the outer loop and the hole's loop.
        let outer = [
            [0.0, 0.0, 0.0],
            [30.0, 0.0, 0.0],
            [30.0, 30.0, 0.0],
            [0.0, 30.0, 0.0],
        ];
        let inner = [
            [10.0, 10.0, 0.0],
            [20.0, 10.0, 0.0],
            [20.0, 20.0, 0.0],
            [10.0, 20.0, 0.0],
        ];
        let points: Vec<Point> = outer.into_iter().chain(inner).collect();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        for i in 0..4_u32 {
            let j = (i + 1) % 4;
            faces.push(vec![i, j, 4 + j]);
            faces.push(vec![i, 4 + j, 4 + i]);
        }
        let ring = Mesh::new(points, &faces[..]).unwrap().with_ngons(TOLERANCE);
        assert_eq!(ring.face_count(), 8);
        let groups = ring.ngon_groups();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].faces(), &(0..8).collect::<Vec<usize>>()[..]);
        assert_eq!(groups[0].loops(), &[vec![0, 1, 2, 3], vec![4, 7, 6, 5]][..]);
    }

    #[test]
    fn a_joined_pair_has_no_group() {
        assert!(
            pair(10.0, 0.0)
                .with_ngons(TOLERANCE)
                .ngon_groups()
                .is_empty()
        );
    }
}
