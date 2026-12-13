//! Meshes in DXF and DWG, as Rhino 8 writes and reads them (measured 7 December 2026, #1049).
//!
//! **Writing** (Rhino's default scheme): a mesh is a POLYLINE polyface mesh of Rhino's points
//! ([`curva_mesh::Mesh::rhino_points`]) and faces, in their order: a quad's four corners, a
//! triangle's three with the third again as the fourth, a larger face as its triangles. Normals,
//! texture coordinates and point colours are left out. The point and face records carry the
//! polyline's layer and the face records its colour (Rhino puts the colour on its point records
//! too, which acadrust does not write). A mesh too large for one polyface (Rhino's "Large mesh is
//! being subdivided") goes out in parts of consecutive faces: a part closes before a face once its
//! points and faces together pass 32 760, and holds the points its faces use, in order. A mesh that
//! fits in one polyface keeps every point, unused ones too.
//!
//! **Reading**: a polyface mesh is one mesh of the points its faces use, in file order (a corner is
//! its index's size less one; a fourth index of 0 makes a triangle). A polygon mesh is a quad per
//! cell of its M × N grid of points, wrapping round where it is closed. Consecutive 3DFACEs of one
//! layer and colour are one mesh, each face on points of its own (three when its fourth corner is
//! its third). Rhino then unwelds the mesh at 22.5° (its Unweld: a fold of 22.5° or more comes
//! apart, edges already apart stay apart, the points numbered as Unweld numbers them) and works out
//! its normals. A file of parts comes back as that many meshes.

use crate::{EntityType, P, p3, v3};
use acadrust::entities::{PolyfaceFace, PolyfaceMesh, PolyfaceVertex, PolygonMeshEntity};
use acadrust::types::Color;
use curva_document::Shape;
use curva_mesh::Mesh;
use std::collections::HashSet;
use std::ops::Range;

/// The most point and face records Rhino lets a polyface reach before it starts another.
const MOST_RECORDS: usize = 32_760;

/// The angle Rhino unwelds a mesh it reads at, in degrees: a hair under 22.5, as Rhino parts a
/// fold of exactly 22.5°, which Curva's Unweld keeps together.
const READ_UNWELD: f64 = 22.5 - 1e-6;

/// A mesh as Rhino writes it: one polyface mesh, or a large one's parts; none for a mesh without
/// faces.
pub(crate) fn mesh_out(mesh: &Mesh) -> Vec<EntityType> {
    let rhino = mesh.rhino_points();
    let faces = faces_out(mesh, &rhino.corners);
    if faces.is_empty() {
        return Vec::new();
    }
    let point = |p: u32| mesh.vertices()[rhino.vertices[p as usize] as usize];
    if rhino.vertices.len() + faces.len() <= MOST_RECORDS {
        let all = rhino.vertices.iter().map(|&v| mesh.vertices()[v as usize]);
        return vec![polyface(
            all,
            faces.iter().map(|f| f.map(|p| record(p as usize))),
        )];
    }
    parts(&faces)
        .into_iter()
        .map(|range| {
            let part = &faces[range];
            let mut used: Vec<u32> = part.iter().flatten().copied().collect();
            used.sort_unstable();
            used.dedup();
            let number = |p: u32| record(used.binary_search(&p).unwrap_or_default());
            polyface(
                used.iter().map(|&p| point(p)),
                part.iter().map(|f| f.map(number)),
            )
        })
        .collect()
}

/// A polyface face record's number for a point: one more than its place.
fn record(place: usize) -> i16 {
    i16::try_from(place + 1).unwrap_or(i16::MAX)
}

/// Rhino's faces for a mesh, by point: a quad's four corners, a triangle's three and its third
/// again, a larger face as its triangles.
fn faces_out(mesh: &Mesh, point_of: &[u32]) -> Vec<[u32; 4]> {
    let triangles = (0..mesh.face_count())
        .any(|f| mesh.face_range(f).len() > 4)
        .then(|| mesh.triangles());
    let mut out = Vec::with_capacity(mesh.face_count());
    let mut next = 0;
    for f in 0..mesh.face_count() {
        let range = mesh.face_range(f);
        let at = |k: usize| point_of[k];
        match range.len() {
            3 => {
                let s = range.start;
                out.push([at(s), at(s + 1), at(s + 2), at(s + 2)]);
            }
            4 => out.push(std::array::from_fn(|k| at(range.start + k))),
            _ => {
                let Some(t) = &triangles else { continue };
                while t.faces.get(next).is_some_and(|&g| (g as usize) < f) {
                    next += 1;
                }
                while t.faces.get(next).is_some_and(|&g| g as usize == f) {
                    let [a, b, c] = t.corners[next].map(|k| at(k as usize));
                    out.push([a, b, c, c]);
                    next += 1;
                }
            }
        }
    }
    out
}

/// Runs of consecutive faces, each closed before a face once its points and faces together pass
/// Rhino's limit.
fn parts(faces: &[[u32; 4]]) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut used = HashSet::new();
    for (f, face) in faces.iter().enumerate() {
        if used.len() + (f - start) > MOST_RECORDS {
            parts.push(start..f);
            start = f;
            used.clear();
        }
        used.extend(face.iter().copied());
    }
    parts.push(start..faces.len());
    parts
}

fn polyface(points: impl Iterator<Item = P>, faces: impl Iterator<Item = [i16; 4]>) -> EntityType {
    let vertices = points.map(|p| PolyfaceVertex::new(v3(p))).collect();
    let faces = faces
        .map(|[a, b, c, d]| PolyfaceFace::quad(a, b, c, d))
        .collect();
    EntityType::PolyfaceMesh(PolyfaceMesh::from_data(vertices, faces))
}

/// Each polyface's point and face records on its layer and in its colour, as Rhino writes them.
pub(crate) fn records_like_polyline(made: &mut [EntityType]) {
    for entity in made {
        let EntityType::PolyfaceMesh(mesh) = entity else {
            continue;
        };
        let (layer, colour) = (mesh.common.layer.clone(), mesh.common.color);
        for point in &mut mesh.vertices {
            point.common.layer.clone_from(&layer);
            point.common.color = colour;
        }
        for face in &mut mesh.faces {
            face.common.layer.clone_from(&layer);
            face.common.color = colour;
            face.color = (colour != Color::ByLayer).then_some(colour);
        }
    }
}

/// Entities as Rhino reads them: each run of consecutive 3DFACEs of one layer and colour together,
/// every other entity alone.
pub(crate) fn runs<'a>(
    entities: impl IntoIterator<Item = &'a EntityType>,
) -> Vec<Vec<&'a EntityType>> {
    let mut out: Vec<Vec<&EntityType>> = Vec::new();
    for entity in entities {
        let joins = |last: &EntityType| match (last, entity) {
            (EntityType::Face3D(a), EntityType::Face3D(b)) => {
                a.common.layer == b.common.layer && a.common.color == b.common.color
            }
            _ => false,
        };
        match out.last_mut() {
            Some(run) if run.last().is_some_and(|last| joins(last)) => run.push(entity),
            _ => out.push(vec![entity]),
        }
    }
    out
}

/// What a mesh read becomes, reported as meshes.
pub(crate) fn found(mesh: Option<Mesh>) -> (Vec<Shape>, &'static str) {
    (mesh.map(Shape::Mesh).into_iter().collect(), "meshes")
}

/// A run of 3DFACEs as one mesh, as Rhino reads them.
pub(crate) fn faces_in(run: &[&EntityType]) -> Option<Mesh> {
    let mut points: Vec<P> = Vec::new();
    let mut rings = Vec::new();
    for entity in run {
        let EntityType::Face3D(face) = entity else {
            continue;
        };
        let mut ring: Vec<P> = Vec::with_capacity(4);
        for corner in [
            &face.first_corner,
            &face.second_corner,
            &face.third_corner,
            &face.fourth_corner,
        ] {
            let p = p3(corner);
            if !ring.contains(&p) {
                ring.push(p);
            }
        }
        if ring.len() >= 3 {
            rings.push((points.len()..points.len() + ring.len()).collect());
            points.extend(ring);
        }
    }
    read(points, &rings)
}

/// A polyface mesh as Rhino reads it.
pub(crate) fn polyface_in(mesh: &PolyfaceMesh) -> Option<Mesh> {
    let count = mesh.vertices.len();
    let rings: Vec<Vec<usize>> = mesh
        .faces
        .iter()
        .filter_map(|face| {
            let mut ring = Vec::with_capacity(4);
            let indices = [face.index1, face.index2, face.index3, face.index4];
            for (k, i) in indices.into_iter().enumerate() {
                if k == 3 && i == 0 {
                    break;
                }
                let corner = usize::from(i.unsigned_abs())
                    .checked_sub(1)
                    .filter(|&c| c < count)?;
                if !ring.contains(&corner) {
                    ring.push(corner);
                }
            }
            (ring.len() >= 3).then_some(ring)
        })
        .collect();
    read(
        mesh.vertices.iter().map(|v| p3(&v.location)).collect(),
        &rings,
    )
}

/// A polygon mesh as Rhino reads it.
pub(crate) fn polygon_mesh_in(mesh: &PolygonMeshEntity) -> Option<Mesh> {
    let m = usize::try_from(mesh.m_vertex_count).ok()?;
    let n = usize::try_from(mesh.n_vertex_count).ok()?;
    if m < 2 || n < 2 || mesh.vertices.len() < m * n {
        return None;
    }
    let points = mesh.vertices[..m * n]
        .iter()
        .map(|v| p3(&v.location))
        .collect();
    let rows = if mesh.is_closed_m() { m } else { m - 1 };
    let columns = if mesh.is_closed_n() { n } else { n - 1 };
    let rings: Vec<Vec<usize>> = (0..rows)
        .flat_map(|i| {
            (0..columns).map(move |j| {
                let (i1, j1) = ((i + 1) % m, (j + 1) % n);
                vec![i * n + j, i * n + j1, i1 * n + j1, i1 * n + j]
            })
        })
        .collect();
    read(points, &rings)
}

/// A mesh of the points its faces use, in their order, unwelded and with normals as Rhino reads
/// it; none without faces.
fn read(points: Vec<P>, rings: &[Vec<usize>]) -> Option<Mesh> {
    if rings.is_empty() {
        return None;
    }
    let mut used = vec![false; points.len()];
    for &c in rings.iter().flatten() {
        used[c] = true;
    }
    let mut number = vec![0u32; points.len()];
    let mut kept = Vec::new();
    for (p, point) in points.into_iter().enumerate() {
        if used[p] {
            number[p] = u32::try_from(kept.len()).ok()?;
            kept.push(point);
        }
    }
    let faces: Vec<Vec<u32>> = rings
        .iter()
        .map(|ring| ring.iter().map(|&c| number[c]).collect())
        .collect();
    let mesh = Mesh::new(kept, &faces).ok()?;
    let unwelded = mesh.unwelded_by_angle(READ_UNWELD, true).unwrap_or(mesh);
    Some(unwelded.with_rebuilt_normals())
}

#[cfg(test)]
#[path = "meshes_tests.rs"]
mod tests;
