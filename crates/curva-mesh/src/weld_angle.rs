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
//!   first. Places are numbered by the first point there that a face uses: on meshes with points
//!   no face uses, Rhino's Weld ordered them so, though its topology counts every point. Along
//!   each edge it joins both ends.
//! - Each joining averages the two sides' normals (the sum made one unit long), texture
//!   coordinates and colours, so a point joined in turn round a fan leans to the later faces. A
//!   point's normal starts as its faces'. The copies at the last place (Rhino's last topology
//!   vertex) join without averaging and take the later face's values: on two tilted fans the
//!   outer point there kept one face's normal while every other point averaged, which looks like
//!   a loop that stops one short. Points that join nothing keep their normals.
//! - The points kept are old points, in their old order; the rest go. Which copy Rhino keeps,
//!   measured on 21 meshes made from the prism and two 2 × 2 grids with every face apart:
//!   1. A copy already kept stays kept when it joins one that was not.
//!   2. Otherwise, a face whose own point at either end of the edge is already kept keeps its
//!      copies along that edge.
//!   3. Otherwise, the face whose edge runs from the higher place to the lower keeps them.
//!
//!   That gives Rhino's choice on every measured mesh but one: the whole prism's bottom cap,
//!   where Rhino keeps the first face's copies of the middle and of the point at 0°. The sides
//!   decide it: with the side from 300° to 360° there, Rhino keeps those copies; without it, the
//!   ones Curva keeps. That side joins nothing and changes no place's number, but it closes the
//!   faces round the point at 0°, so Rhino may go round each point in turn, as CollapseMeshVertex
//!   does. So the numbering can still differ round closed fans.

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
        let (welding, joined) = self.welding(angle);
        if !joined {
            return Ok((self.clone(), 0));
        }
        welding.finish(self)
    }

    /// The points joined at `angle`, and whether any were.
    fn welding(&self, angle: f64) -> (Welding, bool) {
        let faces: Vec<&[u32]> = self.faces().collect();
        let normals = face_normals(self);
        let mut welding = Welding::new(self, &normals);
        let limit = angle.to_radians().cos() - 1e-12;
        let mut joined = false;
        // Rhino leaves its last place unaveraged.
        let place = self.used_places(&faces);
        let last = place.iter().copied().max().unwrap_or(0);
        for (&(low, high), along) in &edge_sides(&faces, &place) {
            for (i, f) in along.iter().enumerate() {
                for g in &along[i + 1..] {
                    if dot(normals[f.face], normals[g.face]) >= limit {
                        joined |= welding.edge(f, g, [low != last, high != last]);
                    }
                }
            }
        }
        (welding, joined)
    }

    /// Each point's place, numbered by the first point there that a face uses: Rhino's Weld
    /// orders places so, as measured on meshes with unused points (see the module notes).
    fn used_places(&self, faces: &[&[u32]]) -> Vec<u32> {
        let place = self.places();
        let mut first = vec![u32::MAX; place.len()];
        for &v in faces.iter().copied().flatten() {
            let p = place[v as usize] as usize;
            first[p] = first[p].min(v);
        }
        place
            .iter()
            .map(|&p| {
                if first[p as usize] == u32::MAX {
                    p
                } else {
                    first[p as usize]
                }
            })
            .collect()
    }
}

/// Each edge, by the places at its ends (lower first), with the faces along it in face order.
fn edge_sides(faces: &[&[u32]], place: &[u32]) -> BTreeMap<(u32, u32), Vec<Side>> {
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

/// A face along an edge: the points it uses at the edge's lower and higher ends, and whether it
/// goes round from the higher end to the lower.
struct Side {
    face: usize,
    low: u32,
    high: u32,
    runs_down: bool,
}

/// Points being joined: each group's kept point, and its averaged values. Weld, WeldVertices and
/// WeldEdge (`weld_picked.rs`) share it.
pub(crate) struct Welding {
    parent: Vec<u32>,
    joined: Vec<bool>,
    normal: Vec<Point>,
    texture: Option<Vec<[f64; 2]>>,
    colour: Option<Vec<[f32; 3]>>,
}

/// What a join leaves on the kept point.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mix {
    /// The two sides' normals, texture coordinates and colours averaged.
    Average,
    /// The second side's values (Weld's last place).
    Second,
    /// The kept side's own values (where WeldVertices closes a ring of faces).
    Kept,
}

/// Each face's unit normal.
pub(crate) fn face_normals(mesh: &Mesh) -> Vec<Point> {
    mesh.faces()
        .map(|f| {
            unit(newell_normal(
                &f.iter()
                    .map(|&v| mesh.vertices()[v as usize])
                    .collect::<Vec<_>>(),
            ))
        })
        .collect()
}

impl Welding {
    /// Nothing joined yet: each point's normal the sum of its faces' made one unit long, its
    /// texture coordinates and colour those at its first corner.
    pub(crate) fn new(mesh: &Mesh, face_normals: &[Point]) -> Self {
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
        let f_kept = match (self.kept_here(f), self.kept_here(g)) {
            (true, false) => true,
            (false, true) => false,
            _ => f.runs_down,
        };
        let mix = |average| if average { Mix::Average } else { Mix::Second };
        let low = self.join(f.low, g.low, f_kept, mix(average[0]));
        let high = self.join(f.high, g.high, f_kept, mix(average[1]));
        low || high
    }

    /// Whether the side's own corner at either end is already a kept point.
    fn kept_here(&self, s: &Side) -> bool {
        [s.low, s.high]
            .iter()
            .any(|&v| self.joined[v as usize] && self.parent[v as usize] == v)
    }

    /// Joins the groups of points `x` and `y`, keeping `x`'s unless only `y`'s has joined
    /// before (a kept point stays kept), and leaving `mix` on the kept point; whether they were
    /// apart.
    pub(crate) fn join(&mut self, x: u32, y: u32, x_kept: bool, mix: Mix) -> bool {
        let (rx, ry) = (self.root(x) as usize, self.root(y) as usize);
        if rx == ry {
            return false;
        }
        let x_kept = match (self.joined[rx], self.joined[ry]) {
            (true, false) => true,
            (false, true) => false,
            _ => x_kept,
        };
        let (keep, gone) = if x_kept { (rx, ry) } else { (ry, rx) };
        self.parent[gone] = crate::mesh::index(keep);
        self.joined[keep] = true;
        match mix {
            Mix::Average => self.average([rx, ry], &[keep]),
            Mix::Second => {
                self.normal[keep] = self.normal[ry];
                if let Some(t) = &mut self.texture {
                    t[keep] = t[ry];
                }
                if let Some(c) = &mut self.colour {
                    c[keep] = c[ry];
                }
            }
            Mix::Kept => {}
        }
        true
    }

    /// Points `x` and `y` both given their average, without joining them (WeldEdge).
    pub(crate) fn share(&mut self, x: u32, y: u32) {
        let (x, y) = (x as usize, y as usize);
        self.average([x, y], &[x, y]);
        self.joined[x] = true;
        self.joined[y] = true;
    }

    /// The average of points `from` set on points `to`.
    fn average(&mut self, [a, b]: [usize; 2], to: &[usize]) {
        let normal = unit([0, 1, 2].map(|i| self.normal[a][i] + self.normal[b][i]));
        let texture = self
            .texture
            .as_ref()
            .map(|t| [0, 1].map(|i| (t[a][i] + t[b][i]) / 2.0));
        let colour = self
            .colour
            .as_ref()
            .map(|c| [0, 1, 2].map(|i| (c[a][i] + c[b][i]) / 2.0));
        for &k in to {
            self.normal[k] = normal;
            if let (Some(t), Some(value)) = (&mut self.texture, texture) {
                t[k] = value;
            }
            if let (Some(c), Some(value)) = (&mut self.colour, colour) {
                c[k] = value;
            }
        }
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
    pub(crate) fn finish(mut self, mesh: &Mesh) -> Result<(Mesh, usize), MeshError> {
        let roots: Vec<u32> = mesh.corners().iter().map(|&v| self.root(v)).collect();
        self.finish_on(mesh, &roots)
    }

    /// The mesh with each corner on the old point `roots` names for it: those points kept, in
    /// their old order, a joined point with its values at every corner; and the number of
    /// points taken away.
    pub(crate) fn finish_on(&self, mesh: &Mesh, roots: &[u32]) -> Result<(Mesh, usize), MeshError> {
        let old = mesh.corners();
        let mut kept: Vec<u32> = roots.to_vec();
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
        let normals = carried(mesh.normals(), old, roots, &corners, kept.len(), |r| {
            group(&self.normal, r)
        });
        let texture = carried(mesh.texture(), old, roots, &corners, kept.len(), |r| {
            let t = self.texture.as_ref()?;
            self.joined[r as usize].then(|| t[r as usize])
        });
        let colours = carried(mesh.colours(), old, roots, &corners, kept.len(), |r| {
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

#[cfg(test)]
#[path = "weld_survivors_tests.rs"]
mod survivors_tests;
