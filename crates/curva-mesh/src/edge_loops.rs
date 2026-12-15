//! The edge loops and border chains Rhino 8 picks with a Ctrl+Shift double-click on an edge of a
//! mesh or a SubD (#333), as measured on 7 December 2026.
//!
//! The walk goes each way from the picked edge, point by point, and stops at the first point whose
//! rule gives no next edge:
//! - **A mesh edge on the border** (one face) walks the border. At a point with two border edges it
//!   goes on when the point has three edges, or when a face there is not a quad. So a quad grid's
//!   side stops at the grid's corners and at a hole's corners, but a triangle grid's whole border is
//!   taken, corners and all.
//! - **A mesh edge inside** goes straight on through points with four edges, to the edge two places
//!   round from the one it came along. This holds at a border point too, so a loop that meets a
//!   hole's corner goes on along the hole's side. Once on the border it goes on as a border edge
//!   would. It stops at points with three, five or six edges, triangles round them or not.
//! - **A SubD crease** (its border, or a crease inside) walks the creases through every point with
//!   exactly two creased edges, corners included, and stops where three creases meet.
//! - **A SubD smooth edge** goes straight on through points with four edges while the edge two
//!   places round is smooth. So it crosses a crease but stops on reaching one.
//!
//! A mesh's edges join by where their points are, as in Rhino, so its unwelded edges are crossed
//! (each step of the loop then names the edges on both sides). A SubD's cage joins by point number.

use crate::{Mesh, SubD};
use std::collections::{HashMap, HashSet};

/// An edge by its two ends, the lower first.
type Ends = (u32, u32);

fn ends(a: u32, b: u32) -> Ends {
    (a.min(b), a.max(b))
}

/// The loop a Ctrl+Shift double-click takes through an edge. Each step is one edge of the loop,
/// given as every edge of the faces lying there (two where a mesh is unwelded), by their two
/// points, the lower first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EdgeLoop {
    /// The picked edge's step.
    pub start: Vec<[u32; 2]>,
    /// The steps each way from the picked edge, nearest first: on from its higher-numbered end,
    /// then on from its lower one. Both ways of a closed loop go all round, up to the step before
    /// the picked edge.
    pub ways: [Vec<Vec<[u32; 2]>>; 2],
    /// Whether the loop closes on itself.
    pub closed: bool,
}

impl EdgeLoop {
    /// Every edge of the loop, each once.
    #[must_use]
    pub fn edges(&self) -> Vec<[u32; 2]> {
        let mut all: Vec<[u32; 2]> = self.start.clone();
        for step in self.ways.iter().flatten() {
            for edge in step {
                if !all.contains(edge) {
                    all.push(*edge);
                }
            }
        }
        all
    }
}

/// The faces round each edge and point of a mesh or a cage, by the points' places.
struct Net {
    /// Each face's corners, by place.
    faces: Vec<Vec<u32>>,
    /// The faces on each edge.
    on: HashMap<Ends, Vec<usize>>,
    /// The faces at each point.
    at: HashMap<u32, Vec<usize>>,
    /// The edges of the faces lying on each edge, by their own point numbers.
    named: HashMap<Ends, Vec<[u32; 2]>>,
}

impl Net {
    /// The net of `mesh`, its points joined where `place` gives them the same number.
    fn new(mesh: &Mesh, place: &[u32]) -> Self {
        let mut net = Self {
            faces: Vec::with_capacity(mesh.face_count()),
            on: HashMap::new(),
            at: HashMap::new(),
            named: HashMap::new(),
        };
        for (f, face) in mesh.faces().enumerate() {
            let ring: Vec<u32> = face.iter().map(|&p| place[p as usize]).collect();
            for k in 0..ring.len() {
                let next = (k + 1) % ring.len();
                let e = ends(ring[k], ring[next]);
                if e.0 == e.1 {
                    continue;
                }
                net.on.entry(e).or_default().push(f);
                let edge = [face[k].min(face[next]), face[k].max(face[next])];
                let named = net.named.entry(e).or_default();
                if !named.contains(&edge) {
                    named.push(edge);
                }
            }
            for &p in &ring {
                let list = net.at.entry(p).or_default();
                if !list.contains(&f) {
                    list.push(f);
                }
            }
            net.faces.push(ring);
        }
        net
    }

    /// How many faces use an edge (none when there is no such edge).
    fn uses(&self, e: Ends) -> usize {
        self.on.get(&e).map_or(0, Vec::len)
    }

    /// The other ends of a point's edges in order round it, face by face, and whether they go all
    /// round: at a border point from one border edge to the other. `None` where the faces there do
    /// not make one fan (an edge with three faces, two holes meeting at the point).
    fn fan(&self, v: u32) -> Option<(Vec<u32>, bool)> {
        let mut pairs = Vec::new();
        for &f in self.at.get(&v)? {
            let ring = &self.faces[f];
            if ring.iter().filter(|&&p| p == v).count() != 1 {
                return None;
            }
            let k = ring.iter().position(|&p| p == v)?;
            pairs.push((
                ring[(k + ring.len() - 1) % ring.len()],
                ring[(k + 1) % ring.len()],
            ));
        }
        let mut edges: Vec<u32> = pairs.iter().flat_map(|&(p, q)| [p, q]).collect();
        edges.sort_unstable();
        edges.dedup();
        if edges.iter().any(|&w| self.uses(ends(v, w)) > 2) {
            return None;
        }
        let border: Vec<u32> = edges
            .iter()
            .copied()
            .filter(|&w| self.uses(ends(v, w)) == 1)
            .collect();
        if !(border.is_empty() || border.len() == 2) {
            return None;
        }
        let first = border.first().copied().unwrap_or(*edges.first()?);
        let (mut order, mut used, mut here) = (vec![first], vec![false; pairs.len()], first);
        while let Some(i) =
            (0..pairs.len()).find(|&i| !used[i] && (pairs[i].0 == here || pairs[i].1 == here))
        {
            used[i] = true;
            here = if pairs[i].0 == here {
                pairs[i].1
            } else {
                pairs[i].0
            };
            if here == first {
                break;
            }
            order.push(here);
        }
        (used.iter().all(|&u| u) && order.len() == edges.len())
            .then_some((order, border.is_empty()))
    }

    /// The steps of a walk: the edges lying on each of its edges.
    fn steps(&self, start: Ends, ways: [Vec<Ends>; 2], closed: bool) -> EdgeLoop {
        let step = |e: &Ends| {
            let mut edges = self.named.get(e).cloned().unwrap_or_default();
            edges.sort_unstable();
            edges
        };
        EdgeLoop {
            start: step(&start),
            ways: ways.map(|way| way.iter().map(step).collect()),
            closed,
        }
    }
}

/// The edge two places round a point with four edges from the one coming from `from`.
fn two_round(fan: &[u32], closed: bool, from: u32) -> Option<u32> {
    if fan.len() != 4 {
        return None;
    }
    let k = fan.iter().position(|&w| w == from)?;
    if closed {
        return Some(fan[(k + 2) % 4]);
    }
    fan.get(k + 2)
        .or_else(|| k.checked_sub(2).and_then(|i| fan.get(i)))
        .copied()
}

/// Where a mesh's border goes on at `v`, come to along the border edge from `u`: to the other
/// border edge there, when `v` has three edges or a face that is not a quad.
fn border_on(net: &Net, v: u32, u: u32) -> Option<u32> {
    let (fan, closed) = net.fan(v)?;
    let last = *fan.last()?;
    if closed || (fan[0] != u && last != u) {
        return None;
    }
    let quads = net.at.get(&v)?.iter().all(|&f| net.faces[f].len() == 4);
    (fan.len() == 3 || !quads).then_some(if fan[0] == u { last } else { fan[0] })
}

/// Where a loop picked on a mesh edge inside goes on at `v`, come to from `u`.
fn inside_on(net: &Net, v: u32, u: u32) -> Option<u32> {
    let (fan, closed) = net.fan(v)?;
    if fan.len() == 4 {
        return two_round(&fan, closed, u);
    }
    if net.uses(ends(u, v)) == 1 {
        border_on(net, v, u)
    } else {
        None
    }
}

/// The edges each way from `start`, nearest first, as `next` (from a point and where the walk came
/// from) leads, and whether they close: then both ways go all round.
fn walk(start: Ends, next: impl Fn(u32, u32) -> Option<u32>) -> ([Vec<Ends>; 2], bool) {
    let mut ways: [Vec<Ends>; 2] = [Vec::new(), Vec::new()];
    for (w, (from, to)) in [(start.0, start.1), (start.1, start.0)]
        .into_iter()
        .enumerate()
    {
        let (mut u, mut v) = (from, to);
        let mut seen = HashSet::from([start]);
        while let Some(n) = next(v, u) {
            let e = ends(v, n);
            if e == start {
                let back: Vec<Ends> = ways[0].iter().rev().copied().collect();
                ways[1] = back;
                return (ways, true);
            }
            if !seen.insert(e) {
                break;
            }
            ways[w].push(e);
            (u, v) = (v, n);
        }
    }
    (ways, false)
}

impl Mesh {
    /// The loop Rhino 8 takes through the edge between points `a` and `b` with a Ctrl+Shift
    /// double-click (see the module notes): a border chain when the edge is on the border, an
    /// edge loop otherwise. `None` when no edge joins the two points' places.
    #[must_use]
    pub fn edge_loop(&self, a: u32, b: u32) -> Option<EdgeLoop> {
        // CUSTOM MESH OPERATION: mesh-edge-loops
        let place = self.places();
        let net = Net::new(self, &place);
        let start = ends(*place.get(a as usize)?, *place.get(b as usize)?);
        let (ways, closed) = match net.uses(start) {
            0 => return None,
            1 => walk(start, |v, u| border_on(&net, v, u)),
            2 => walk(start, |v, u| inside_on(&net, v, u)),
            _ => ([Vec::new(), Vec::new()], false),
        };
        Some(net.steps(start, ways, closed))
    }
}

impl SubD {
    /// The loop Rhino 8 takes through the cage edge between points `a` and `b` with a Ctrl+Shift
    /// double-click (see the module notes): the chain of creases through a crease, an edge loop
    /// through a smooth edge. `None` when the two points share no edge.
    #[must_use]
    pub fn edge_loop(&self, a: u32, b: u32) -> Option<EdgeLoop> {
        // CUSTOM MESH OPERATION: mesh-edge-loops
        let cage = self.cage();
        let place: Vec<u32> = (0..cage.vertices().len()).map(crate::mesh::index).collect();
        let net = Net::new(cage, &place);
        let start = ends(a, b);
        if net.uses(start) == 0 {
            return None;
        }
        let creased = |p: u32, q: u32| self.sharpness(p, q).is_crease();
        let (ways, closed) = if creased(a, b) {
            let mut around: HashMap<u32, Vec<u32>> = HashMap::new();
            for [p, q] in self.creases() {
                around.entry(p).or_default().push(q);
                around.entry(q).or_default().push(p);
            }
            walk(start, |v, u| match around.get(&v).map(Vec::as_slice) {
                Some(&[x, y]) if x == u => Some(y),
                Some(&[x, y]) if y == u => Some(x),
                _ => None,
            })
        } else {
            walk(start, |v, u| {
                let (fan, closed) = net.fan(v)?;
                let w = two_round(&fan, closed, u)?;
                (!creased(v, w)).then_some(w)
            })
        };
        Some(net.steps(start, ways, closed))
    }
}

#[cfg(test)]
#[path = "edge_loops_tests.rs"]
mod tests;
