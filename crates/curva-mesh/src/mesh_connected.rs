//! Rhino 8's ExtractConnectedMeshFaces (#847): the faces reached from picked faces across edges
//! where the faces turn by less, or more, than an angle, taken out into a mesh of their own, or
//! their border copied as runs of points.
//!
//! Measured in Rhino 8 on 6 December 2026, on strips and grids bent at known angles, rows of faces
//! apart, grids with holes, two faces touching at one point, and meshes numbered backwards:
//! - From the picked face the faces spread edge by edge across every edge whose two faces'
//!   normals are less than the angle apart (`LessThan`), or more (`GreaterThan`), so a gentle bend
//!   carries on past faces far from the picked one. An angle of 0 takes every connected face
//!   either way. Edges join faces by where their ends are, so faces apart along an edge are
//!   connected; faces touching at one point are not.
//! - The faces taken keep their order and their points are numbered as those faces first use
//!   them; the rest keep their order and points, unused points dropped. Normals go with their
//!   points, as measured; texture coordinates and colours go the same way (not measured).
//! - The border's loops follow the faces' direction, each from its point furthest along x, then
//!   y, then z, in the order the faces reach them. Rhino joins the border's edges into curves,
//!   and on meshes numbered backwards its loops run the other way, which this does not follow.

use crate::convert::angle_between;
use crate::mesh::{NewCorner, index};
use crate::triangulate::newell_normal;
use crate::{Mesh, Point};
use std::cmp::Ordering;
use std::collections::HashMap;

impl Mesh {
    /// The faces reached from `seeds`, as Rhino 8's ExtractConnectedMeshFaces chooses them: across
    /// each edge whose two faces' normals are less than `degrees` apart, or more when `greater`,
    /// and across every edge when `degrees` is 0 or less. Sorted.
    // CUSTOM MESH OPERATION: connected-faces
    #[must_use]
    pub fn connected_faces(&self, seeds: &[usize], degrees: f64, greater: bool) -> Vec<usize> {
        let places = self.places();
        let normals: Vec<Point> = (0..self.face_count())
            .map(|f| self.face_normal(f))
            .collect();
        let mut on_edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
        for f in 0..self.face_count() {
            for (a, b) in self.place_sides(f, &places) {
                on_edge.entry((a.min(b), a.max(b))).or_default().push(f);
            }
        }
        let limit = degrees.to_radians();
        let crosses = |f: usize, g: usize| {
            let angle = angle_between(normals[f], normals[g]);
            degrees <= 0.0 || (greater && angle > limit) || (!greater && angle < limit)
        };
        let mut reached = vec![false; self.face_count()];
        let mut stack = Vec::new();
        for &seed in seeds {
            if seed < reached.len() && !reached[seed] {
                reached[seed] = true;
                stack.push(seed);
            }
        }
        while let Some(f) = stack.pop() {
            for (a, b) in self.place_sides(f, &places) {
                for &g in &on_edge[&(a.min(b), a.max(b))] {
                    if !reached[g] && crosses(f, g) {
                        reached[g] = true;
                        stack.push(g);
                    }
                }
            }
        }
        (0..reached.len()).filter(|&f| reached[f]).collect()
    }

    /// The faces numbered `faces` as a mesh of their own, in their order, with their points
    /// numbered as those faces first use them, and the rest with their unused points dropped, as
    /// Rhino 8's ExtractConnectedMeshFaces parts a mesh.
    #[must_use]
    pub fn split_off_connected(&self, faces: &[usize]) -> (Self, Self) {
        let chosen = self.chosen(faces);
        let mut new = vec![u32::MAX; self.vertex_count()];
        let mut kept = Vec::new();
        let mut taken = Vec::new();
        for f in (0..self.face_count()).filter(|&f| chosen[f]) {
            let corners = self
                .face_range(f)
                .map(|c| {
                    let v = self.corners()[c] as usize;
                    if new[v] == u32::MAX {
                        new[v] = index(kept.len());
                        kept.push(index(v));
                    }
                    NewCorner {
                        vertex: new[v],
                        from: c,
                        flip: false,
                    }
                })
                .collect();
            taken.push(corners);
        }
        let (rest, _) = self.keeping_faces(|f| !chosen[f]);
        (
            self.rebuilt(&kept, &taken),
            rest.without_unused_vertices().0,
        )
    }

    /// The border of the faces numbered `faces`: each edge only one of them has, joined end to
    /// end in the faces' direction into runs of points, each with whether it closes. A loop
    /// starts at its point furthest along x, then y, then z, and loops come in the order the
    /// faces reach them, as Rhino 8's ExtractConnectedMeshFaces copies them with BorderOnly.
    // CUSTOM MESH OPERATION: face-set-border
    #[must_use]
    pub fn face_set_border(&self, faces: &[usize]) -> Vec<(Vec<Point>, bool)> {
        let places = self.places();
        let chosen = self.chosen(faces);
        let mut uses: HashMap<(u32, u32), u32> = HashMap::new();
        for f in (0..self.face_count()).filter(|&f| chosen[f]) {
            for (a, b) in self.place_sides(f, &places) {
                *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let sides: Vec<(u32, u32)> = (0..self.face_count())
            .filter(|&f| chosen[f])
            .flat_map(|f| self.place_sides(f, &places).collect::<Vec<_>>())
            .filter(|&(a, b)| uses[&(a.min(b), a.max(b))] == 1)
            .collect();
        let mut chain = Chain::new(&sides);
        let mut runs = Vec::new();
        for first in 0..sides.len() {
            let Some(run) = chain.run_from(first) else {
                continue;
            };
            let closed = run.len() > 2 && run.first() == run.last();
            let mut points: Vec<Point> = run[..run.len() - usize::from(closed)]
                .iter()
                .map(|&p| self.vertices()[p as usize])
                .collect();
            if closed {
                let top = (0..points.len())
                    .max_by(|&i, &j| further(points[i], points[j]))
                    .unwrap_or(0);
                points.rotate_left(top);
            }
            runs.push((points, closed));
        }
        runs
    }

    /// The way face `f` faces, its length twice the face's area.
    fn face_normal(&self, f: usize) -> Point {
        let points: Vec<Point> = self
            .face(f)
            .iter()
            .map(|&v| self.vertices()[v as usize])
            .collect();
        newell_normal(&points)
    }

    /// A face's sides from place to place in its direction, sides folded to a point left out.
    fn place_sides<'a>(
        &'a self,
        f: usize,
        places: &'a [u32],
    ) -> impl Iterator<Item = (u32, u32)> + 'a {
        let face = self.face(f);
        (0..face.len()).filter_map(move |k| {
            let a = places[face[k] as usize];
            let b = places[face[(k + 1) % face.len()] as usize];
            (a != b).then_some((a, b))
        })
    }

    fn chosen(&self, faces: &[usize]) -> Vec<bool> {
        let mut chosen = vec![false; self.face_count()];
        for &f in faces {
            if let Some(c) = chosen.get_mut(f) {
                *c = true;
            }
        }
        chosen
    }
}

/// Which of two points is further along x, then y, then z.
fn further(a: Point, b: Point) -> Ordering {
    a[0].total_cmp(&b[0])
        .then(a[1].total_cmp(&b[1]))
        .then(a[2].total_cmp(&b[2]))
}

/// Border sides being joined end to end: each side once, in the faces' direction where it can,
/// walked backwards only where the faces disagree about which way the border runs.
struct Chain<'a> {
    sides: &'a [(u32, u32)],
    used: Vec<bool>,
    from: HashMap<u32, Vec<usize>>,
    to: HashMap<u32, Vec<usize>>,
}

impl<'a> Chain<'a> {
    fn new(sides: &'a [(u32, u32)]) -> Self {
        let mut from: HashMap<u32, Vec<usize>> = HashMap::new();
        let mut to: HashMap<u32, Vec<usize>> = HashMap::new();
        for (k, &(a, b)) in sides.iter().enumerate() {
            from.entry(a).or_default().push(k);
            to.entry(b).or_default().push(k);
        }
        Self {
            sides,
            used: vec![false; sides.len()],
            from,
            to,
        }
    }

    /// The places along the run through side `first`, if it is not in a run already: a loop ends
    /// where it starts; an open run is carried back from its start as well.
    fn run_from(&mut self, first: usize) -> Option<Vec<u32>> {
        if self.used[first] {
            return None;
        }
        self.used[first] = true;
        let (start, end) = self.sides[first];
        let mut run = vec![start, end];
        run.extend(self.walk(end, start, true));
        if run.last() != Some(&start) {
            let mut back = self.walk(start, start, false);
            back.reverse();
            back.extend(run);
            run = back;
        }
        Some(run)
    }

    /// The places after `at`, side after side, until `stop` comes round or no side is left.
    /// Going `ahead`, a side leaving each place in the faces' direction comes first; going back,
    /// one arriving there.
    fn walk(&mut self, mut at: u32, stop: u32, ahead: bool) -> Vec<u32> {
        let mut places = Vec::new();
        while let Some((k, next)) = self.next_side(at, ahead) {
            self.used[k] = true;
            at = next;
            places.push(at);
            if at == stop {
                break;
            }
        }
        places
    }

    /// A side not yet in a run that leaves `at` or arrives there, as `walk` prefers them, and the
    /// place at its other end.
    fn next_side(&self, at: u32, ahead: bool) -> Option<(usize, u32)> {
        let free = |ends: &HashMap<u32, Vec<usize>>| {
            ends.get(&at)?.iter().copied().find(|&k| !self.used[k])
        };
        let leaving = || free(&self.from).map(|k| (k, self.sides[k].1));
        let arriving = || free(&self.to).map(|k| (k, self.sides[k].0));
        if ahead {
            leaving().or_else(arriving)
        } else {
            arriving().or_else(leaving)
        }
    }
}

#[cfg(test)]
#[path = "mesh_connected_tests.rs"]
mod tests;
