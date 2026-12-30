//! Picking parts of meshes and SubDs with the mouse (#333, and Rhino's Ctrl+Shift sub-object
//! picking, #485): a click takes the nearest point within reach, else the nearest edge, else the
//! face under the pointer, nearest the viewer; a window takes the parts inside it, or touching it
//! for a crossing window. A SubD is picked by its cage.

use crate::egui;
use curva_document::{MeshPart, MeshPick};
use curva_kernel::Point;

/// A mesh to pick on: its object, its points and its faces.
pub(crate) struct Pickable<'a> {
    pub(crate) id: u64,
    pub(crate) points: &'a [Point],
    pub(crate) faces: Vec<&'a [u32]>,
}

/// How far a point is on screen from `at`.
fn gap(p: [f64; 2], at: [f64; 2]) -> f64 {
    (p[0] - at[0]).hypot(p[1] - at[1])
}

/// How far `at` is on screen from the segment `a`–`b`.
fn to_segment(at: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    gap([a[0] + dx * t, a[1] + dy * t], at)
}

/// Whether `at` is inside the screen polygon `corners`.
fn inside(at: [f64; 2], corners: &[[f64; 2]]) -> bool {
    let mut within = false;
    for k in 0..corners.len() {
        let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
        if (a[1] > at[1]) != (b[1] > at[1])
            && at[0] < a[0] + (at[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            within = !within;
        }
    }
    within
}

/// The part a click at `at` takes, and how far it is: points first, then edges, within `reach`
/// on screen; otherwise the face under the pointer nearest the viewer (`depth` grows away).
/// With `only`, a step that takes one kind of part gets the nearest part of that kind, and no
/// other kind is taken, so a vertex is not picked where edges are asked (Rhino's edge steps).
pub(crate) fn part_at(
    meshes: &[Pickable<'_>],
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    depth: &dyn Fn(Point) -> f64,
    at: [f64; 2],
    reach: f64,
    only: Option<curva_commands::PartOnly>,
) -> Option<MeshPick> {
    let mut point: Option<(f64, MeshPick)> = None;
    let mut edge: Option<(f64, MeshPick)> = None;
    let mut face: Option<(f64, MeshPick)> = None;
    let better = |held: &Option<(f64, MeshPick)>, d: f64| held.is_none_or(|(h, _)| d < h);
    let wants_points = only != Some(curva_commands::PartOnly::Edges);
    let wants_edges = only != Some(curva_commands::PartOnly::Points);
    for mesh in meshes {
        let screen: Vec<Option<[f64; 2]>> = mesh.points.iter().map(|p| project(*p)).collect();
        for (k, s) in screen.iter().enumerate() {
            if let Some(s) = s.filter(|_| wants_points) {
                let d = gap(s, at);
                if d <= reach && better(&point, d) {
                    point = Some((d, (mesh.id, MeshPart::Point(k as u32))));
                }
            }
        }
        for (f, corners) in mesh.faces.iter().enumerate() {
            let on_screen: Option<Vec<[f64; 2]>> = corners
                .iter()
                .map(|c| screen.get(*c as usize).copied().flatten())
                .collect();
            let Some(on_screen) = on_screen else {
                continue;
            };
            for k in 0..corners.len() {
                let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
                let d = to_segment(at, on_screen[k], on_screen[(k + 1) % corners.len()]);
                if wants_edges && d <= reach && better(&edge, d) {
                    edge = Some((d, (mesh.id, MeshPart::edge(a, b))));
                }
            }
            if only.is_none() && inside(at, &on_screen) {
                let middle: Point = std::array::from_fn(|i| {
                    corners
                        .iter()
                        .map(|c| mesh.points[*c as usize][i])
                        .sum::<f64>()
                        / corners.len() as f64
                });
                let d = depth(middle);
                if better(&face, d) {
                    face = Some((d, (mesh.id, MeshPart::Face(f as u32))));
                }
            }
        }
    }
    point.or(edge).or(face).map(|(_, pick)| pick)
}

/// The parts inside the screen box from `lo` to `hi`: points inside it; edges and faces with all
/// their points inside, or, for a `crossing` window, any of them.
pub(crate) fn parts_in_box(
    meshes: &[Pickable<'_>],
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    (lo, hi): ([f64; 2], [f64; 2]),
    crossing: bool,
) -> Vec<MeshPick> {
    let within = |s: [f64; 2]| (lo[0]..=hi[0]).contains(&s[0]) && (lo[1]..=hi[1]).contains(&s[1]);
    let mut picked = Vec::new();
    for mesh in meshes {
        let taken: Vec<bool> = mesh
            .points
            .iter()
            .map(|p| project(*p).is_some_and(within))
            .collect();
        for (k, yes) in taken.iter().enumerate() {
            if *yes {
                picked.push((mesh.id, MeshPart::Point(k as u32)));
            }
        }
        let counts = |list: &[u32]| {
            let hit = list.iter().filter(|c| taken[**c as usize]).count();
            if crossing { hit > 0 } else { hit == list.len() }
        };
        for (f, corners) in mesh.faces.iter().enumerate() {
            for k in 0..corners.len() {
                let pair = [corners[k], corners[(k + 1) % corners.len()]];
                let edge = (mesh.id, MeshPart::edge(pair[0], pair[1]));
                if counts(&pair) && !picked.contains(&edge) {
                    picked.push(edge);
                }
            }
            if counts(corners) {
                picked.push((mesh.id, MeshPart::Face(f as u32)));
            }
        }
    }
    picked
}

/// The faces a click or a window from `a` to `b` takes, as Rhino's "Select mesh faces" (#819):
/// a click takes the face under the pointer, even by a point or an edge, and a window the faces
/// inside it (or touching it, from right to left); points and edges are passed over.
fn faces_under(
    meshes: &[Pickable<'_>],
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    depth: &dyn Fn(Point) -> f64,
    (a, b): ([f64; 2], [f64; 2]),
    click: bool,
) -> Vec<MeshPick> {
    let mut parts: Vec<MeshPick> = if click {
        // No reach, so no point or edge is ever near enough to come before the face.
        part_at(meshes, project, depth, a, -1.0, None)
            .into_iter()
            .collect()
    } else {
        let lo = [a[0].min(b[0]), a[1].min(b[1])];
        let hi = [a[0].max(b[0]), a[1].max(b[1])];
        parts_in_box(meshes, project, (lo, hi), b[0] < a[0])
    };
    parts.retain(|(_, part)| matches!(part, MeshPart::Face(_)));
    parts
}

/// `list` with `items` added; a single item clicked that is already there is taken out instead,
/// so a second Ctrl+Shift click lets a part go.
fn toggled<T: PartialEq + Clone>(mut list: Vec<T>, items: Vec<T>, click: bool) -> Vec<T> {
    if click && items.len() == 1 && list.contains(&items[0]) {
        list.retain(|held| *held != items[0]);
        return list;
    }
    for item in items {
        if !list.contains(&item) {
            list.push(item);
        }
    }
    list
}

/// The parts picked once a Ctrl+Shift double-click on the edge `clicked` of object `id` has
/// found the loop `found` through it, as Rhino 8 does (#333, measured 7 December 2026). When the
/// double-click's first click took the edge in, each way of the loop is added up to the first
/// edge already picked, which stays, so a loop runs between two picked edges; when that click
/// took the edge out, the whole loop goes. Where a mesh is unwelded, both edges lying at a step
/// count.
fn with_loop(
    mut parts: Vec<MeshPick>,
    id: u64,
    found: &curva_mesh::EdgeLoop,
    clicked: [u32; 2],
) -> Vec<MeshPick> {
    let pick = |e: &[u32; 2]| (id, MeshPart::edge(e[0], e[1]));
    if !parts.contains(&pick(&clicked)) {
        let all: Vec<MeshPick> = found.edges().iter().map(pick).collect();
        parts.retain(|held| !all.contains(held));
        return parts;
    }
    let mut taken: Vec<MeshPick> = found.start.iter().map(pick).collect();
    for way in &found.ways {
        for step in way {
            taken.extend(step.iter().map(pick));
            if step.iter().any(|e| parts.contains(&pick(e))) {
                break;
            }
        }
    }
    for item in taken {
        if !parts.contains(&item) {
            parts.push(item);
        }
    }
    parts
}

/// What a pick takes: parts of meshes and SubDs, edges of bodies, faces of bodies.
#[derive(Default)]
struct Picked {
    parts: Vec<MeshPick>,
    edges: Vec<curva_document::EdgePick>,
    faces: Vec<curva_document::FacePick>,
    corners: Vec<curva_document::CornerPick>,
}

/// Whether a step that takes one kind of part (or any kind, for `None`) takes `part`.
fn kind_kept(only: Option<curva_commands::PartOnly>, part: &MeshPart) -> bool {
    match only {
        Some(curva_commands::PartOnly::Edges) => matches!(part, MeshPart::Edge(..)),
        Some(curva_commands::PartOnly::Points) => matches!(part, MeshPart::Point(_)),
        None => true,
    }
}

/// The meshes and SubDs' cages a pick can take: their points and faces.
fn pickable_meshes(doc: &curva_document::Document) -> Vec<Pickable<'_>> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| {
            let mesh = match &o.shape {
                curva_document::Shape::Mesh(mesh) => mesh,
                curva_document::Shape::SubD(subd) => subd.cage(),
                _ => return None,
            };
            Some(Pickable {
                id: o.id,
                points: mesh.vertices(),
                faces: mesh.faces().collect(),
            })
        })
        .collect()
}

impl crate::Curva {
    /// Ctrl+Shift with a click or a window, or any pick while a command asks for parts of
    /// meshes: parts of objects, as Rhino picks sub-objects (#485, #333). A click takes the
    /// nearest point or edge, else the face under the pointer; a window from left to right takes
    /// the parts inside it, from right to left those it touches. The second click of a `double`
    /// click on the same edge of a mesh or SubD, with Ctrl+Shift, takes its loop instead.
    pub(crate) fn pick_parts(
        &mut self,
        p: &crate::mouse::Picking,
        from: egui::Pos2,
        to: egui::Pos2,
        double: bool,
    ) {
        let click = !crate::mouse::is_box_drag(from, to);
        let picked = self.parts_under(p, from, to, click);
        let hit = picked.parts.first().copied().filter(|_| click);
        let before = std::mem::replace(&mut self.mouse.last_part_click, hit);
        if double && p.parts && hit == before && hit.is_some_and(|hit| self.pick_loop(hit)) {
            return;
        }
        let parts = toggled(self.doc.mesh_part_selection(), picked.parts, click);
        let edges = toggled(self.doc.edge_selection(), picked.edges, click);
        let faces = toggled(self.doc.face_selection(), picked.faces, click);
        let corners = toggled(self.doc.corner_selection(), picked.corners, click);
        self.doc.select_mesh_parts(&parts);
        self.doc.select_edges(&edges);
        self.doc.select_faces(&faces);
        self.doc.select_corners(&corners);
        self.remember_parts_picked();
    }

    /// Picks the loop through `hit` (see [`with_loop`]) when it is an edge of a mesh or a SubD,
    /// returning whether it was.
    fn pick_loop(&mut self, (id, part): MeshPick) -> bool {
        let MeshPart::Edge(a, b) = part else {
            return false;
        };
        let object = self.doc.state().objects.iter().find(|o| o.id == id);
        let found = object.and_then(|o| match &o.shape {
            curva_document::Shape::Mesh(mesh) => mesh.edge_loop(a, b),
            curva_document::Shape::SubD(subd) => subd.edge_loop(a, b),
            _ => None,
        });
        let Some(found) = found else {
            return false;
        };
        let parts = with_loop(self.doc.mesh_part_selection(), id, &found, [a, b]);
        self.doc.select_mesh_parts(&parts);
        self.remember_parts_picked();
        true
    }

    /// A plain click at `at` near a point of a SubD whose cage is on show because parts of it
    /// are picked takes that point instead, as the cage's points are there to be picked (owner,
    /// 25 November 2026); Shift adds it, Ctrl takes it away. Returns whether a point was taken.
    pub(crate) fn pick_cage_point(&mut self, p: &crate::mouse::Picking, at: egui::Pos2) -> bool {
        let edited: Vec<u64> = self
            .doc
            .mesh_part_selection()
            .iter()
            .map(|(id, _)| *id)
            .collect();
        let cages: Vec<Pickable<'_>> = self
            .doc
            .state()
            .objects
            .iter()
            .filter(|o| edited.contains(&o.id) && !o.hidden)
            .filter_map(|o| {
                let cage = o.shape.subd()?.cage();
                Some(Pickable {
                    id: o.id,
                    points: cage.vertices(),
                    faces: Vec::new(),
                })
            })
            .collect();
        if cages.is_empty() {
            return false;
        }
        let (camera, size) = (p.camera, p.size);
        let project = |q: Point| camera.project(q, size);
        let Some(hit) = part_at(
            &cages,
            &project,
            &|_| 0.0,
            p.local(at),
            crate::PICK_REACH,
            None,
        ) else {
            return false;
        };
        let mut parts = if p.shift || p.remove {
            self.doc.mesh_part_selection()
        } else {
            Vec::new()
        };
        parts.retain(|held| *held != hit);
        if !p.remove {
            parts.push(hit);
        }
        self.doc.select_mesh_parts(&parts);
        self.remember_parts_picked();
        true
    }

    /// Every corner of the surfaces and solids on show, with where it is.
    fn body_corners(&self) -> Vec<(curva_document::CornerPick, Point)> {
        let mut corners = Vec::new();
        let state = self.doc.state();
        for object in state.objects.iter().filter(|o| state.is_shown(o)) {
            if let Some(points) = object.shape.body().and_then(|b| b.corner_points().ok()) {
                corners.extend(
                    points
                        .into_iter()
                        .enumerate()
                        .map(|(k, at)| ((object.id, k), at)),
                );
            }
        }
        corners
    }

    /// Whether the command asks for faces of meshes only (#819).
    fn faces_only_asked(&self) -> bool {
        self.processor
            .current_request()
            .is_some_and(|r| r.kind == curva_commands::Kind::MeshParts && r.faces_only)
    }

    /// The one kind of mesh part the step takes, if it takes only one.
    fn parts_only_asked(&self) -> Option<curva_commands::PartOnly> {
        self.processor
            .current_request()
            .filter(|r| r.kind == curva_commands::Kind::MeshParts)
            .and_then(|r| r.parts_only)
    }

    fn parts_under(
        &self,
        p: &crate::mouse::Picking,
        from: egui::Pos2,
        to: egui::Pos2,
        click: bool,
    ) -> Picked {
        let meshes = pickable_meshes(&self.doc);
        let (camera, size) = (p.camera, p.size);
        let project = |q: Point| camera.project(q, size);
        let forward = camera.forward();
        let depth = |q: Point| (0..3).map(|i| q[i] * forward[i]).sum::<f64>();
        let (a, b) = (p.local(from), p.local(to));
        let mut picked = Picked::default();
        if self.faces_only_asked() {
            picked.parts = faces_under(&meshes, &project, &depth, (a, b), click);
            return picked;
        }
        if !click {
            let lo = [a[0].min(b[0]), a[1].min(b[1])];
            let hi = [a[0].max(b[0]), a[1].max(b[1])];
            picked.parts = parts_in_box(&meshes, &project, (lo, hi), b[0] < a[0]);
            let only = self.parts_only_asked();
            picked.parts.retain(|(_, part)| kind_kept(only, part));
            picked.edges = self.outlines.edges_in_box(&camera, a, b, size);
            picked.faces = self.outlines.faces_in_box(&camera, a, b, size);
            if only.is_some() {
                picked.faces.clear();
            }
            picked.corners = self
                .body_corners()
                .into_iter()
                .filter(|(_, at)| {
                    project(*at).is_some_and(|s| {
                        (lo[0]..=hi[0]).contains(&s[0]) && (lo[1]..=hi[1]).contains(&s[1])
                    })
                })
                .map(|(pick, _)| pick)
                .collect();
            return picked;
        }
        // A corner of a surface or solid within reach comes first, as Rhino picks a vertex
        // before the edges meeting at it.
        let corner = self
            .body_corners()
            .into_iter()
            .filter_map(|(pick, at)| Some((pick, gap(project(at)?, a))))
            .filter(|(_, d)| *d <= crate::PICK_REACH)
            .min_by(|x, y| x.1.total_cmp(&y.1));
        // A step that takes one kind of part takes the nearest of that kind, and nothing else.
        if let Some(only) = self.parts_only_asked() {
            if let Some(part) = part_at(&meshes, &project, &depth, a, crate::PICK_REACH, Some(only))
            {
                picked.parts.push(part);
            } else if only == curva_commands::PartOnly::Edges
                && let Some(edge) = self.outlines.pick_edge(&camera, a, size, crate::PICK_REACH)
            {
                picked.edges.push(edge);
            }
            return picked;
        }
        let part = part_at(&meshes, &project, &depth, a, crate::PICK_REACH, None);
        let edge = self.outlines.pick_edge(&camera, a, size, crate::PICK_REACH);
        let mesh_point = part.is_some_and(|(_, p)| matches!(p, MeshPart::Point(_)));
        if let Some((pick, _)) = corner.filter(|_| !mesh_point) {
            picked.corners.push(pick);
            return picked;
        }
        match (part, edge) {
            (Some(part), _) if !matches!(part.1, MeshPart::Face(_)) => picked.parts.push(part),
            (_, Some(edge)) => picked.edges.push(edge),
            (Some(face), None) => picked.parts.push(face),
            (None, None) => picked
                .faces
                .extend(self.outlines.pick_face(&camera, a, size)),
        }
        picked
    }

    /// Notes which body each picked edge and face belongs to (see
    /// [`crate::mouse::MouseState::parts_on`]).
    pub(crate) fn remember_parts_picked(&mut self) {
        let ids: Vec<u64> = self
            .doc
            .edge_selection()
            .iter()
            .chain(self.doc.face_selection().iter())
            .map(|(id, _)| *id)
            .collect();
        self.mouse.parts_on = self
            .doc
            .state()
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .filter_map(|o| o.shape.body().map(|b| (o.id, b.clone())))
            .collect();
    }

    /// Whether an object whose edges or faces are picked has changed since (or is gone), so the
    /// numbers picked may now name other edges and faces.
    pub(crate) fn picked_parts_stale(&self) -> bool {
        changed_since(&self.mouse.parts_on, &self.doc.state().objects)
    }
}

/// Whether any object in `picked_on` (its id and the body its parts were picked on) is gone
/// or holds another body since, so its numbered edges and faces may name others.
pub(crate) fn changed_since(
    picked_on: &[(u64, curva_kernel::Body)],
    objects: &[std::sync::Arc<curva_document::Object>],
) -> bool {
    // The body held here keeps its faces in memory, so another body cannot take their place.
    picked_on.iter().any(|(id, body)| {
        objects
            .iter()
            .find(|o| o.id == *id)
            .and_then(|o| o.shape.body())
            .is_none_or(|now| now.faces_key() != body.faces_key())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit square face seen from above, one model unit to ten pixels.
    fn square() -> (Vec<Point>, Vec<u32>) {
        let points = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        (points, vec![0, 1, 2, 3])
    }

    fn project(p: Point) -> Option<[f64; 2]> {
        Some([p[0] * 10.0, p[1] * 10.0])
    }

    fn depth(p: Point) -> f64 {
        -p[2]
    }

    #[test]
    fn a_second_click_lets_a_part_go_and_a_window_adds() {
        assert_eq!(toggled(vec![1, 2], vec![2], true), vec![1]);
        assert_eq!(toggled(vec![1], vec![2], true), vec![1, 2]);
        assert_eq!(toggled(vec![1], vec![1, 3], false), vec![1, 3]);
    }

    /// The loop along the row of points 0 to 6, as found from its edge `at`–`at + 1`.
    fn row(at: u32) -> curva_mesh::EdgeLoop {
        curva_mesh::EdgeLoop {
            start: vec![[at, at + 1]],
            ways: [
                (at + 1..6).map(|k| vec![[k, k + 1]]).collect(),
                (0..at).rev().map(|k| vec![[k, k + 1]]).collect(),
            ],
            closed: false,
        }
    }

    fn edge(a: u32, b: u32) -> MeshPick {
        (7, MeshPart::edge(a, b))
    }

    #[test]
    fn a_double_click_takes_the_loop_up_to_the_edges_already_picked() {
        // Rhino 8 (#333, measured): with 1-2 and 4-5 picked, a double-click on 2-3 takes the row
        // from 1-2 to 4-5 and no further.
        let got = with_loop(vec![edge(1, 2), edge(4, 5), edge(2, 3)], 7, &row(2), [2, 3]);
        assert_eq!(got.len(), 4, "{got:?}");
        for held in [edge(1, 2), edge(2, 3), edge(3, 4), edge(4, 5)] {
            assert!(got.contains(&held), "{held:?}");
        }
        // With nothing else picked, the whole row; other picks stay.
        let others = vec![(8, MeshPart::edge(0, 1)), (7, MeshPart::Face(0))];
        let mut picked = others.clone();
        picked.push(edge(2, 3));
        let got = with_loop(picked, 7, &row(2), [2, 3]);
        assert_eq!(got.len(), 8, "{got:?}");
        assert!(others.iter().all(|held| got.contains(held)));
        assert!((0..6).all(|k| got.contains(&edge(k, k + 1))));
    }

    #[test]
    fn a_double_click_whose_first_click_let_the_edge_go_lets_the_loop_go() {
        // Rhino 8 (#333, measured): with the row picked, a double-click on one of its edges, whose
        // first click lets that edge go, lets the whole row go; other picks stay, even of edges
        // with the same numbers on another object.
        let mut picked: Vec<MeshPick> =
            (0..6).filter(|&k| k != 4).map(|k| edge(k, k + 1)).collect();
        picked.push((7, MeshPart::Face(0)));
        picked.push((8, MeshPart::edge(0, 1)));
        let got = with_loop(picked, 7, &row(4), [4, 5]);
        assert_eq!(got, [(7, MeshPart::Face(0)), (8, MeshPart::edge(0, 1))]);
    }

    #[test]
    fn a_loop_across_an_unwelded_edge_takes_the_edges_on_both_sides() {
        // At an unwelded edge a step of the loop is two edges, one of each face; both are taken,
        // and a way stops at a step one of whose edges is already picked.
        let found = curva_mesh::EdgeLoop {
            start: vec![[0, 1]],
            ways: [vec![vec![[1, 2], [5, 6]], vec![[6, 7]]], Vec::new()],
            closed: false,
        };
        let got = with_loop(vec![edge(0, 1)], 7, &found, [0, 1]);
        assert_eq!(got, [edge(0, 1), edge(1, 2), edge(5, 6), edge(6, 7)]);
        let got = with_loop(vec![edge(5, 6), edge(0, 1)], 7, &found, [0, 1]);
        assert_eq!(got, [edge(5, 6), edge(0, 1), edge(1, 2)]);
    }

    #[test]
    fn a_click_takes_a_point_then_an_edge_then_the_face() {
        let (points, face) = square();
        let meshes = [Pickable {
            id: 7,
            points: &points,
            faces: vec![&face],
        }];
        let at = |x: f64, y: f64| part_at(&meshes, &project, &depth, [x, y], 2.0, None);
        assert_eq!(at(0.5, 0.5), Some((7, MeshPart::Point(0))));
        assert_eq!(at(5.0, 0.5), Some((7, MeshPart::Edge(0, 1))));
        assert_eq!(at(5.0, 5.0), Some((7, MeshPart::Face(0))));
        assert_eq!(at(30.0, 30.0), None);
    }

    #[test]
    fn an_edge_step_takes_the_edge_even_where_a_vertex_is_as_near() {
        // Bevel asks for edges (#Rhino): a click a pixel from the corner and an edge takes the
        // edge, where a plain click takes the vertex.
        let (points, face) = square();
        let meshes = [Pickable {
            id: 7,
            points: &points,
            faces: vec![&face],
        }];
        let at = |x: f64, y: f64, only| part_at(&meshes, &project, &depth, [x, y], 2.0, only);
        assert_eq!(at(0.1, 0.1, None), Some((7, MeshPart::Point(0))));
        let edges = Some(curva_commands::PartOnly::Edges);
        assert_eq!(at(0.1, 0.1, edges), Some((7, MeshPart::edge(0, 1))));
        assert_eq!(at(5.0, 0.5, edges), Some((7, MeshPart::Edge(0, 1))));
        // An edge step takes no face, even one the click is inside.
        assert_eq!(at(5.0, 5.0, edges), None);
    }

    #[test]
    fn a_vertex_step_takes_no_edge_and_no_face() {
        let (points, face) = square();
        let meshes = [Pickable {
            id: 7,
            points: &points,
            faces: vec![&face],
        }];
        let at = |x: f64, y: f64| {
            part_at(
                &meshes,
                &project,
                &depth,
                [x, y],
                2.0,
                Some(curva_commands::PartOnly::Points),
            )
        };
        assert_eq!(at(0.1, 0.1), Some((7, MeshPart::Point(0))));
        assert_eq!(at(5.0, 0.5), None);
        assert_eq!(at(5.0, 5.0), None);
    }

    #[test]
    fn a_faces_only_pick_takes_the_face_even_by_an_edge_as_select_mesh_faces_does() {
        // Rhino's "Select mesh faces" (#819): a click by a point or an edge takes the face.
        let (points, face) = square();
        let meshes = [Pickable {
            id: 7,
            points: &points,
            faces: vec![&face],
        }];
        let at = |x: f64, y: f64| faces_under(&meshes, &project, &depth, ([x, y], [x, y]), true);
        assert_eq!(at(0.5, 0.5), vec![(7, MeshPart::Face(0))]);
        assert_eq!(at(5.0, 0.5), vec![(7, MeshPart::Face(0))]);
        assert!(at(30.0, 30.0).is_empty());
        // A window round the whole square takes its face alone, not its points and edges.
        let window = faces_under(
            &meshes,
            &project,
            &depth,
            ([-1.0, -1.0], [11.0, 11.0]),
            false,
        );
        assert_eq!(window, vec![(7, MeshPart::Face(0))]);
    }

    #[test]
    fn a_window_takes_what_is_inside_or_crossing() {
        let (points, face) = square();
        let meshes = [Pickable {
            id: 7,
            points: &points,
            faces: vec![&face],
        }];
        // Around the bottom edge only: its two points and the edge; not the face.
        let inside = parts_in_box(&meshes, &project, ([-1.0, -1.0], [11.0, 1.0]), false);
        assert!(
            inside.contains(&(7, MeshPart::Point(0))) && inside.contains(&(7, MeshPart::Point(1)))
        );
        assert!(inside.contains(&(7, MeshPart::Edge(0, 1))));
        assert!(!inside.contains(&(7, MeshPart::Face(0))));
        // A crossing window touching it takes the face and the edges reaching in.
        let crossing = parts_in_box(&meshes, &project, ([-1.0, -1.0], [11.0, 1.0]), true);
        assert!(crossing.contains(&(7, MeshPart::Face(0))));
        assert!(crossing.contains(&(7, MeshPart::Edge(1, 2))));
    }

    #[test]
    fn picked_parts_hold_until_their_object_changes() {
        // Ctrl+Shift picks on a solid stay picked; they go only once the solid itself changes,
        // as its numbered faces may then be others.
        let mut doc = curva_document::Document::default();
        let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1.0; 3]).unwrap());
        let body = |doc: &curva_document::Document| {
            let o = doc.state().objects.iter().find(|o| o.id == id).unwrap();
            o.shape.body().unwrap().clone()
        };
        let picked_on = vec![(id, body(&doc))];
        assert!(!changed_since(&picked_on, &doc.state().objects));
        doc.select(&[id]);
        assert!(
            !changed_since(&picked_on, &doc.state().objects),
            "selecting is no change"
        );
        let moved = curva_kernel::Body::cuboid([2.0; 3], [1.0; 3]).unwrap();
        doc.replace_shape(id, curva_document::Shape::Body(moved));
        assert!(changed_since(&picked_on, &doc.state().objects));
        let held = picked_on[0].1.clone();
        doc.remove(&[id]);
        assert!(changed_since(&[(id, held)], &doc.state().objects), "gone");
    }
}
