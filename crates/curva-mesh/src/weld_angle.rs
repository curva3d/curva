//! Welding by angle, as Rhino 8's `Weld` command and `Mesh.Weld(angle)`, and SketchUp import's
//! Weld angle: points at the same place become one where the faces on either side of an edge meet
//! at no more than the angle, and stay apart along sharper edges, so a smooth surface shades
//! smoothly while its creases stay crisp.
//!
//! Measured in Rhino 8 on a hexagonal prism with every face apart (60 points): it keeps 38 points
//! up to 59° (each cap's flat triangles join; the 60° folds between the sides stay apart), 26 from
//! 61° (the sides join) and 14 from 91° (the 90° edges round the caps join). Flat neighbours join
//! even at 0°.
//!
//! Measured on 5 and 6 December 2026, with the command and with `Mesh.Weld`, which gave the same:
//! - Only points at exactly the same place join (1e-5 apart stays apart), and only along an edge:
//!   two faces touching at one point stay apart. A mesh with nothing to join is left as it was;
//!   Weld never parts points.
//! - Rhino works through the edges in its topology order: by the places at their ends, lower
//!   first, places numbered by their first point. Along each edge it joins both ends.
//! - Each joining averages the two sides' normals (the sum made one unit long), texture
//!   coordinates and colours, so a point joined in turn round a fan leans to the later faces. A
//!   point's normal starts as its faces'. The copies at the last place (Rhino's last topology
//!   vertex) join without averaging and take the later face's values: on two tilted fans the
//!   outer point there kept one face's normal while every other point averaged, which looks like
//!   a loop that stops one short. Points that join nothing keep their normals.
//! - The points kept are old points, in their old order; the rest go. Of two copies, Rhino keeps
//!   the one in the face whose edge runs from the higher place to the lower. That fits every
//!   measured pair of faces and 11 of the prism's 12 cap edges, but round a cap or a fan of three
//!   it is not always Rhino's choice, so the numbering can differ there (the rule is not known).

use crate::triangulate::newell_normal;
use crate::{Attribute, Mesh, MeshError, Point};
use std::collections::BTreeMap;

impl Mesh {
    /// The mesh with points at the same place joined where the faces meeting along an edge there
    /// turn by no more than `angle` degrees, and the number of points taken away. Normals,
    /// texture coordinates and colours are averaged where points join. A mesh with nothing to
    /// join comes back as it was, with 0.
    ///
    /// # Errors
    /// When the welded faces do not make a mesh.
    pub fn welded_by_angle(&self, angle: f64) -> Result<(Self, usize), MeshError> {
        // CUSTOM MESH OPERATION: weld-by-angle
        let faces: Vec<&[u32]> = self.faces().collect();
        let normals: Vec<Point> = faces
            .iter()
            .map(|f| {
                unit(newell_normal(
                    &f.iter()
                        .map(|&v| self.vertices()[v as usize])
                        .collect::<Vec<_>>(),
                ))
            })
            .collect();
        let mut welding = Welding::new(self, &normals);
        let limit = angle.to_radians().cos() - 1e-12;
        let mut joined = false;
        // Rhino leaves its last place unaveraged.
        let last = self.places().into_iter().max().unwrap_or(0);
        for (&(low, high), along) in &self.edge_sides(&faces) {
            for (i, f) in along.iter().enumerate() {
                for g in &along[i + 1..] {
                    if dot(normals[f.face], normals[g.face]) >= limit {
                        joined |= welding.edge(f, g, [low != last, high != last]);
                    }
                }
            }
        }
        if !joined {
            return Ok((self.clone(), 0));
        }
        welding.finish(self)
    }

    /// Each edge, by the places at its ends (lower first), with the faces along it in face order.
    fn edge_sides(&self, faces: &[&[u32]]) -> BTreeMap<(u32, u32), Vec<Side>> {
        let place = self.places();
        let mut edges: BTreeMap<(u32, u32), Vec<Side>> = BTreeMap::new();
        for (face, corners) in faces.iter().enumerate() {
            for k in 0..corners.len() {
                let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
                let (pa, pb) = (place[a as usize], place[b as usize]);
                if pa == pb {
                    continue;
                }
                let (key, low, high) = if pa < pb {
                    ((pa, pb), a, b)
                } else {
                    ((pb, pa), b, a)
                };
                edges.entry(key).or_default().push(Side {
                    face,
                    low,
                    high,
                    runs_down: pa > pb,
                });
            }
        }
        edges
    }
}

/// A face along an edge: the points it uses at the edge's lower and higher ends, and whether it
/// goes round from the higher end to the lower.
struct Side {
    face: usize,
    low: u32,
    high: u32,
    runs_down: bool,
}

/// Points being joined: each group's kept point, and its averaged values.
struct Welding {
    parent: Vec<u32>,
    joined: Vec<bool>,
    normal: Vec<Point>,
    texture: Option<Vec<[f64; 2]>>,
    colour: Option<Vec<[f32; 3]>>,
}

impl Welding {
    fn new(mesh: &Mesh, face_normals: &[Point]) -> Self {
        let count = mesh.vertex_count();
        let mut normal = vec![[0.0; 3]; count];
        let mut first_corner = vec![usize::MAX; count];
        let mut corner = 0;
        for (face, corners) in mesh.faces().enumerate() {
            for &v in corners {
                let n = &mut normal[v as usize];
                *n = [0, 1, 2].map(|i| n[i] + face_normals[face][i]);
                first_corner[v as usize] = first_corner[v as usize].min(corner);
                corner += 1;
            }
        }
        Self {
            parent: (0..crate::mesh::index(count)).collect(),
            joined: vec![false; count],
            normal: normal.into_iter().map(unit).collect(),
            texture: starting(mesh.texture(), &first_corner),
            colour: starting(mesh.colours(), &first_corner),
        }
    }

    /// Joins along an edge between faces `f` and the later `g`, averaging at the ends asked;
    /// whether anything joined.
    fn edge(&mut self, f: &Side, g: &Side, average: [bool; 2]) -> bool {
        let f_kept = f.runs_down;
        let low = self.join(f.low, g.low, f_kept, average[0]);
        let high = self.join(f.high, g.high, f_kept, average[1]);
        low || high
    }

    fn join(&mut self, x: u32, y: u32, x_kept: bool, average: bool) -> bool {
        let (rx, ry) = (self.root(x) as usize, self.root(y) as usize);
        if rx == ry {
            return false;
        }
        let (keep, gone) = if x_kept { (rx, ry) } else { (ry, rx) };
        self.parent[gone] = crate::mesh::index(keep);
        self.joined[keep] = true;
        if average {
            self.normal[keep] = unit([0, 1, 2].map(|i| self.normal[rx][i] + self.normal[ry][i]));
            if let Some(t) = &mut self.texture {
                t[keep] = [0, 1].map(|i| (t[rx][i] + t[ry][i]) / 2.0);
            }
            if let Some(c) = &mut self.colour {
                c[keep] = [0, 1, 2].map(|i| (c[rx][i] + c[ry][i]) / 2.0);
            }
        } else {
            self.normal[keep] = self.normal[ry];
            if let Some(t) = &mut self.texture {
                t[keep] = t[ry];
            }
            if let Some(c) = &mut self.colour {
                c[keep] = c[ry];
            }
        }
        true
    }

    fn root(&mut self, mut v: u32) -> u32 {
        while self.parent[v as usize] != v {
            let up = self.parent[self.parent[v as usize] as usize];
            self.parent[v as usize] = up;
            v = up;
        }
        v
    }

    /// The welded mesh: kept points in their old order, and the number taken away.
    fn finish(mut self, mesh: &Mesh) -> Result<(Mesh, usize), MeshError> {
        let old = mesh.corners();
        let roots: Vec<u32> = old.iter().map(|&v| self.root(v)).collect();
        let mut kept: Vec<u32> = roots.clone();
        kept.sort_unstable();
        kept.dedup();
        let new_index: BTreeMap<u32, u32> = kept
            .iter()
            .enumerate()
            .map(|(i, &v)| (v, crate::mesh::index(i)))
            .collect();
        let corners: Vec<u32> = roots.iter().map(|r| new_index[r]).collect();
        let mut faces: Vec<Vec<u32>> = Vec::with_capacity(mesh.face_count());
        let mut start = 0;
        for face in mesh.faces() {
            faces.push(corners[start..start + face.len()].to_vec());
            start += face.len();
        }
        let points = kept.iter().map(|&v| mesh.vertices()[v as usize]).collect();
        let group = |values: &[Point], r: u32| self.joined[r as usize].then(|| values[r as usize]);
        let normals = carried(mesh.normals(), old, &roots, &corners, kept.len(), |r| {
            group(&self.normal, r)
        });
        let texture = carried(mesh.texture(), old, &roots, &corners, kept.len(), |r| {
            let t = self.texture.as_ref()?;
            self.joined[r as usize].then(|| t[r as usize])
        });
        let colours = carried(mesh.colours(), old, &roots, &corners, kept.len(), |r| {
            let c = self.colour.as_ref()?;
            self.joined[r as usize].then(|| c[r as usize])
        });
        let welded = Mesh::new(points, &faces)?
            .with_normals(normals)?
            .with_texture(texture)?
            .with_colours(colours)?;
        Ok((welded, mesh.vertex_count() - kept.len()))
    }
}

/// Each point's value at its first corner, when the mesh has the data.
fn starting<T: Copy>(data: &Attribute<T>, first_corner: &[usize]) -> Option<Vec<T>> {
    if data.is_none() {
        return None;
    }
    first_corner
        .iter()
        .enumerate()
        .map(|(v, &c)| data.at(c, v).copied().or_else(|| data.at(0, v).copied()))
        .collect::<Option<Vec<T>>>()
        .or_else(|| match data {
            // Points no face uses have no corner; their value does not matter.
            Attribute::PerCorner(values) => values.first().map(|&x| vec![x; first_corner.len()]),
            _ => None,
        })
}

/// One kind of data on the welded mesh: a joined group's value at its corners, the old value at
/// the others; per point where every corner of each point agrees, per corner otherwise.
fn carried<T: Copy + PartialEq>(
    data: &Attribute<T>,
    old: &[u32],
    roots: &[u32],
    corners: &[u32],
    points: usize,
    group: impl Fn(u32) -> Option<T>,
) -> Attribute<T> {
    if data.is_none() {
        return Attribute::None;
    }
    let Some(per_corner) = old
        .iter()
        .zip(roots)
        .enumerate()
        .map(|(i, (&v, &r))| group(r).or_else(|| data.at(i, v as usize).copied()))
        .collect::<Option<Vec<T>>>()
    else {
        return Attribute::None;
    };
    let mut per_point: Vec<Option<T>> = vec![None; points];
    for (&p, &value) in corners.iter().zip(&per_corner) {
        match per_point[p as usize] {
            None => per_point[p as usize] = Some(value),
            Some(seen) if seen == value => {}
            Some(_) => return Attribute::PerCorner(per_corner),
        }
    }
    match per_point.into_iter().collect::<Option<Vec<T>>>() {
        Some(values) => Attribute::PerVertex(values),
        None => Attribute::PerCorner(per_corner),
    }
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(p: Point) -> Point {
    let length = dot(p, p).sqrt();
    if length > 0.0 {
        p.map(|c| c / length)
    } else {
        p
    }
}

#[cfg(test)]
#[path = "weld_angle_tests.rs"]
mod tests;
