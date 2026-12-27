//! Offsetting a solid whose faces are all planes and whose edges are all straight. The planes
//! move, each corner is where its three planes meet, the edges run between the new corners and
//! the trims are worked out again on each plane. The engine's surface intersections, the slow
//! part for flat faces, are not run. Anything else returns `None` and the engine does the work,
//! as before.

use solidcore_record::brep::{Brep, Curve, Curve2, Loop, Shell, Surface};

type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// The point where three planes `n_i · x = d_i` meet, or `None` when they do not meet cleanly.
fn corner(normals: [V3; 3], offsets: [f64; 3]) -> Option<V3> {
    let [n0, n1, n2] = normals;
    let det = dot(n0, cross(n1, n2));
    if det.abs() < 1e-9 {
        return None;
    }
    let sum = add(
        add(
            scale(cross(n1, n2), offsets[0]),
            scale(cross(n2, n0), offsets[1]),
        ),
        scale(cross(n0, n1), offsets[2]),
    );
    Some(scale(sum, 1.0 / det))
}

/// A straight trim from `a` to `b` in a plane's (u, v): a degree-one spline on [0, 1].
fn straight(a: [f64; 2], b: [f64; 2]) -> Curve2 {
    Curve2::Spline {
        knots: vec![0.0, 0.0, 1.0, 1.0],
        points: vec![a, b],
    }
}

/// Signed area of a loop's corners in a plane's (u, v), counted by the shoelace rule.
fn area(corners: &[[f64; 2]]) -> f64 {
    let n = corners.len();
    (0..n)
        .map(|i| {
            let (p, q) = (corners[i], corners[(i + 1) % n]);
            p[0] * q[1] - q[0] * p[1]
        })
        .sum::<f64>()
        / 2.0
}

/// Where each plane is now: its origin, normal and (u, v) axes.
struct Planes {
    origin: Vec<V3>,
    normal: Vec<V3>,
    axes: Vec<(V3, V3)>,
}

/// Whether each face's normal points out of the material, from the shell's orientation: `1` or
/// `-1` per face. `None` unless the solid is one closed shell that uses each face once.
fn outward_signs(record: &Brep) -> Option<Vec<f64>> {
    let [Shell::Faces { faces, wires }] = record.shells.as_slice() else {
        return None;
    };
    if !wires.is_empty() || faces.len() != record.faces.len() {
        return None;
    }
    let mut outward = vec![0.0; record.faces.len()];
    for oriented in faces {
        let f = oriented.face as usize;
        if f >= outward.len() || outward[f] != 0.0 {
            return None;
        }
        outward[f] = if oriented.forward { 1.0 } else { -1.0 };
    }
    (!outward.contains(&0.0)).then_some(outward)
}

/// Every face moved `distance` along its outward normal.
fn planes(record: &Brep, distance: f64) -> Option<Planes> {
    let outward = outward_signs(record)?;
    let mut moved = Planes {
        origin: Vec::with_capacity(outward.len()),
        normal: Vec::with_capacity(outward.len()),
        axes: Vec::with_capacity(outward.len()),
    };
    for (face, sign) in record.faces.iter().zip(outward) {
        if face.nurbs.is_some() {
            return None;
        }
        let Surface::Plane {
            origin,
            u_axis,
            v_axis,
        } = face.surface
        else {
            return None;
        };
        let (uu, vv, uv) = (
            dot(u_axis, u_axis),
            dot(v_axis, v_axis),
            dot(u_axis, v_axis),
        );
        if (uu - 1.0).abs() > 1e-9 || (vv - 1.0).abs() > 1e-9 || uv.abs() > 1e-9 {
            return None;
        }
        let n = cross(u_axis, v_axis);
        moved.origin.push(add(origin, scale(n, sign * distance)));
        moved.normal.push(n);
        moved.axes.push((u_axis, v_axis));
    }
    Some(moved)
}

/// The faces at each corner, or `None` unless every edge is a straight line shared by two
/// faces and every corner has exactly three.
fn corner_faces(record: &Brep) -> Option<Vec<Vec<usize>>> {
    for edge in &record.edges {
        if edge.nurbs.is_some() || !matches!(edge.curve, Curve::Line { .. }) {
            return None;
        }
        if edge.uses.len() != 2 || edge.vertices[0] == edge.vertices[1] {
            return None;
        }
    }
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); record.vertices.len()];
    for edge in &record.edges {
        for &v in &edge.vertices {
            let slot = at.get_mut(v as usize)?;
            for u in &edge.uses {
                let f = u.face as usize;
                if !slot.contains(&f) {
                    slot.push(f);
                }
            }
        }
    }
    at.iter().all(|faces| faces.len() == 3).then_some(at)
}

/// Where each corner now is: where its three planes meet. `None` when an edge turns round (the
/// solid would have inverted) or the planes do not meet cleanly.
fn corners(record: &Brep, planes: &Planes) -> Option<Vec<V3>> {
    let mut point = Vec::with_capacity(record.vertices.len());
    for faces_here in corner_faces(record)? {
        let [a, b, c] = faces_here.as_slice() else {
            return None;
        };
        let normals = [planes.normal[*a], planes.normal[*b], planes.normal[*c]];
        let offsets = [
            dot(planes.normal[*a], planes.origin[*a]),
            dot(planes.normal[*b], planes.origin[*b]),
            dot(planes.normal[*c], planes.origin[*c]),
        ];
        point.push(corner(normals, offsets)?);
    }
    // An edge that turns round has inverted the solid. Two opposite faces passing through each
    // other keep every face's outline the same way round, so the faces alone do not show it.
    for edge in &record.edges {
        let (a, b) = (edge.vertices[0] as usize, edge.vertices[1] as usize);
        let before = sub(record.vertices[b].point, record.vertices[a].point);
        let after = sub(point[b], point[a]);
        if dot(before, after) <= 0.0 {
            return None;
        }
    }
    Some(point)
}

/// The record's edges, lines between the new corners.
fn moved_edges(record: &Brep, point: &[V3]) -> Vec<solidcore_record::brep::Edge> {
    record
        .edges
        .iter()
        .map(|edge| {
            let (a, b) = (edge.vertices[0] as usize, edge.vertices[1] as usize);
            let mut moved = edge.clone();
            moved.curve = Curve::Line {
                start: point[a],
                end: point[b],
            };
            moved.interval = [0.0, 1.0];
            moved
        })
        .collect()
}

/// One face after its planes moved: its trims worked out again on its own (u, v). `None` when
/// the outline would shrink to nothing or turn inside out.
fn moved_face(
    record: &Brep,
    f: usize,
    planes: &Planes,
    point: &[V3],
) -> Option<solidcore_record::brep::Face> {
    let (u_axis, v_axis) = planes.axes[f];
    let project = |p: V3, from: V3| {
        let d = sub(p, from);
        [dot(d, u_axis), dot(d, v_axis)]
    };
    let old_origin = match record.faces[f].surface {
        Surface::Plane { origin, .. } => origin,
        _ => return None,
    };
    let mut face = record.faces[f].clone();
    let (mut low, mut high) = ([f64::MAX; 2], [f64::MIN; 2]);
    for loop_ in &mut face.loops {
        let Loop::Edges { edges } = loop_ else {
            return None;
        };
        let mut before = Vec::with_capacity(edges.len());
        let mut after = Vec::with_capacity(edges.len());
        for oriented in edges.iter_mut() {
            let edge = &record.edges[oriented.edge as usize];
            let (a, b) = (edge.vertices[0] as usize, edge.vertices[1] as usize);
            let (start, end) = (
                project(point[a], planes.origin[f]),
                project(point[b], planes.origin[f]),
            );
            let at = if oriented.forward { a } else { b };
            before.push(project(record.vertices[at].point, old_origin));
            after.push(if oriented.forward { start } else { end });
            for p in [start, end] {
                for k in 0..2 {
                    low[k] = low[k].min(p[k]);
                    high[k] = high[k].max(p[k]);
                }
            }
            oriented.pcurve = straight(start, end);
        }
        let (old_area, new_area) = (area(&before), area(&after));
        if old_area * new_area <= 0.0 || new_area.abs() < 1e-9 {
            return None;
        }
    }
    let margin = 1e-6 * (1.0 + (high[0] - low[0]).abs().max((high[1] - low[1]).abs()));
    face.surface = Surface::Plane {
        origin: planes.origin[f],
        u_axis,
        v_axis,
    };
    face.domain = [
        [low[0] - margin, high[0] + margin],
        [low[1] - margin, high[1] + margin],
    ];
    Some(face)
}

/// The record with every face moved `distance` out along its outward normal (negative: in), or
/// `None` when the solid is not one closed shell of planes and straight edges, when a corner is
/// not where exactly three faces meet, or when a face would vanish or turn inside out.
pub(crate) fn offset_planar(record: &Brep, distance: f64) -> Option<Brep> {
    let planes = planes(record, distance)?;
    let point = corners(record, &planes)?;
    let mut moved = record.clone();
    moved.edges = moved_edges(record, &point);
    for (vertex, p) in moved.vertices.iter_mut().zip(&point) {
        vertex.point = *p;
    }
    for f in 0..record.faces.len() {
        moved.faces[f] = moved_face(record, f, &planes, &point)?;
    }
    Some(moved)
}

#[cfg(test)]
mod tests {
    use crate::{Body, Curve};

    /// The engine's own offset of the same solid, for comparison.
    fn by_engine(body: &Body, distance: f64) -> Body {
        let engine = body.engine_body().unwrap();
        solidcore_ops::offset_sheet(&engine, distance).unwrap();
        Body::made(&engine).unwrap()
    }

    fn planar(body: &Body, distance: f64) -> Option<Body> {
        let (record, _) = body.engine_body().unwrap().to_record().unwrap();
        super::offset_planar(&record, distance).map(|r| Body::from_record(&r).unwrap())
    }

    #[test]
    fn a_box_grows_to_the_box_it_should_be() {
        let body = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        let grown = planar(&body, 1.0).expect("a box is flat-sided");
        assert!((grown.volume().unwrap() - 12.0 * 12.0 * 12.0).abs() < 1e-6);
        let shrunk = planar(&body, -1.0).expect("a box is flat-sided");
        assert!((shrunk.volume().unwrap() - 8.0 * 8.0 * 8.0).abs() < 1e-6);
    }

    #[test]
    fn a_prism_offset_matches_the_engine() {
        let n = 150;
        let pts: Vec<[f64; 3]> = (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                [10.0 * a.cos(), 10.0 * a.sin(), 0.0]
            })
            .collect();
        let body = Body::extruded(
            &[Curve::polyline(pts, true).unwrap()],
            [0.0, 0.0, 1.0],
            5.0,
            true,
        )
        .unwrap();
        let ours = planar(&body, 0.5).expect("a prism is flat-sided");
        let theirs = by_engine(&body, 0.5);
        assert_eq!(ours.counts().unwrap(), theirs.counts().unwrap());
        let (a, b) = (ours.volume().unwrap(), theirs.volume().unwrap());
        assert!((a - b).abs() < 1e-6 * b, "{a} vs {b}");
    }

    #[test]
    fn an_l_shape_shrunk_matches_the_engine() {
        // A concave corner: the planes meet at the reflex edge as well.
        let pts = vec![
            [0.0, 0.0, 0.0],
            [20.0, 0.0, 0.0],
            [20.0, 8.0, 0.0],
            [8.0, 8.0, 0.0],
            [8.0, 20.0, 0.0],
            [0.0, 20.0, 0.0],
        ];
        let body = Body::extruded(
            &[Curve::polyline(pts, true).unwrap()],
            [0.0, 0.0, 1.0],
            6.0,
            true,
        )
        .unwrap();
        let ours = planar(&body, -1.0).expect("an L-shaped prism is flat-sided");
        let theirs = by_engine(&body, -1.0);
        assert_eq!(ours.counts().unwrap(), theirs.counts().unwrap());
        let (a, b) = (ours.volume().unwrap(), theirs.volume().unwrap());
        assert!((a - b).abs() < 1e-6 * b, "{a} vs {b}");
    }

    #[test]
    fn a_curved_solid_is_left_to_the_engine() {
        let sphere = Body::sphere([0.0; 3], 5.0).unwrap();
        assert!(planar(&sphere, 0.5).is_none());
    }

    #[test]
    fn a_face_that_would_vanish_is_left_to_the_engine() {
        let body = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        assert!(planar(&body, -6.0).is_none());
    }

    #[test]
    #[ignore = "a timing run: release with --ignored --nocapture"]
    fn planar_timing_by_face_count() {
        for n in [150usize, 1000] {
            let pts: Vec<[f64; 3]> = (0..n)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / n as f64;
                    [10.0 * a.cos(), 10.0 * a.sin(), 0.0]
                })
                .collect();
            let body = Body::extruded(
                &[Curve::polyline(pts, true).unwrap()],
                [0.0, 0.0, 1.0],
                5.0,
                true,
            )
            .unwrap();
            let start = std::time::Instant::now();
            let moved = body.offset(0.5, false).unwrap();
            println!(
                "PLANAR {n} sides: {:.3} s, faces {}",
                start.elapsed().as_secs_f64(),
                moved.counts().unwrap()[0]
            );
        }
    }
}
