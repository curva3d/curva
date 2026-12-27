//! Sectioning a solid whose faces are all planes and edges all straight. Each face is cut by the
//! plane at its two crossing edges, which gives one straight segment per face. The engine's
//! per-face section costs grow with the model (a 1,000-face prism took over a minute), so flat
//! solids are cut here instead; anything else returns `None` and the engine does the work.

use crate::{Curve, KernelError, Point};
use solidcore_record::brep::{Brep, Curve as RecordCurve, Face, Loop, Shell, Surface};

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Within this distance of the plane, a vertex counts as on it.
const ON: f64 = 1e-9;

/// The segments where the plane through `at` with `normal` cuts the faces of `record`, or `None`
/// when a face is not a plane, an edge is not a line, or a face is cut into more than one piece
/// (a concave face, which the engine handles). A vertex on the plane is a cut point itself, and
/// an edge lying in the plane is one segment, however many faces use it.
pub(crate) fn flat_section(record: &Brep, at: Point, normal: Point) -> Option<Vec<[Point; 2]>> {
    if record
        .faces
        .iter()
        .any(|f| f.nurbs.is_some() || !matches!(f.surface, Surface::Plane { .. }))
    {
        return None;
    }
    if record
        .edges
        .iter()
        .any(|e| e.nurbs.is_some() || !matches!(e.curve, RecordCurve::Line { .. }))
    {
        return None;
    }
    // Signed distance of each vertex from the plane, zero for a vertex on it.
    let side: Vec<f64> = record
        .vertices
        .iter()
        .map(|v| {
            let d = dot(sub(v.point, at), normal);
            if d.abs() < ON { 0.0 } else { d }
        })
        .collect();
    let crossing = edge_crossings(record, &side);
    let mut segments = Vec::new();
    for face in &record.faces {
        match face_cut_points(record, face, &side, &crossing).as_slice() {
            [] | [_] => {}
            [(_, a), (_, b)] => {
                // An edge lying in the plane is cut by both faces that use it: keep one copy.
                let seen = segments
                    .iter()
                    .any(|s: &[Point; 2]| (s[0] == *a && s[1] == *b) || (s[0] == *b && s[1] == *a));
                if !seen {
                    segments.push([*a, *b]);
                }
            }
            _ => return None,
        }
    }
    Some(segments)
}

/// The crossing point of each edge the plane cuts strictly, computed from its vertices in one
/// order so that both faces sharing the edge agree on it.
fn edge_crossings(record: &Brep, side: &[f64]) -> Vec<Option<Point>> {
    record
        .edges
        .iter()
        .map(|edge| {
            let (a, b) = (edge.vertices[0] as usize, edge.vertices[1] as usize);
            let (da, db) = (side[a], side[b]);
            (da * db < 0.0).then(|| {
                let (pa, pb) = (record.vertices[a].point, record.vertices[b].point);
                let t = da / (da - db);
                [
                    pa[0] + (pb[0] - pa[0]) * t,
                    pa[1] + (pb[1] - pa[1]) * t,
                    pa[2] + (pb[2] - pa[2]) * t,
                ]
            })
        })
        .collect()
}

/// Cut points of one face, each once: a vertex keeps its own index, a crossing the index of its
/// edge, offset past the vertices.
fn face_cut_points(
    record: &Brep,
    face: &Face,
    side: &[f64],
    crossing: &[Option<Point>],
) -> Vec<(usize, Point)> {
    let mut points: Vec<(usize, Point)> = Vec::with_capacity(2);
    let mut add = |key: usize, p: Point| {
        if !points.iter().any(|(k, _)| *k == key) {
            points.push((key, p));
        }
    };
    for loop_ in &face.loops {
        let Loop::Edges { edges } = loop_ else {
            continue;
        };
        for oriented in edges {
            let e = oriented.edge as usize;
            let (a, b) = (
                record.edges[e].vertices[0] as usize,
                record.edges[e].vertices[1] as usize,
            );
            for v in [a, b] {
                if side[v] == 0.0 {
                    add(v, record.vertices[v].point);
                }
            }
            if let Some(p) = crossing[e] {
                add(record.vertices.len() + e, p);
            }
        }
    }
    points
}

impl crate::Body {
    /// The section of a flat solid by the plane through `at` with `normal`, worked out face by
    /// face; `None` when the solid is not flat-sided (see [`flat_section`]).
    pub(crate) fn section_flat(
        &self,
        at: Point,
        normal: Point,
    ) -> Result<Option<Vec<Curve>>, KernelError> {
        let engine = self.engine_body()?;
        let (record, _) = engine
            .to_record()
            .map_err(|e| KernelError(format!("reading faces failed: {e:?}")))?;
        let [Shell::Faces { .. }] = record.shells.as_slice() else {
            return Ok(None);
        };
        let Some(segments) = flat_section(&record, at, normal) else {
            return Ok(None);
        };
        let curves = segments
            .into_iter()
            .map(|[a, b]| Curve::line(a, b))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(curves))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Body, Curve};

    fn total(curves: &[Curve]) -> f64 {
        curves.iter().map(|c| c.length().unwrap()).sum()
    }

    /// The flat section and the engine's, for one plane: the same total length of cut.
    fn compare(body: &Body, at: [f64; 3], normal: [f64; 3]) -> (f64, f64) {
        let flat = body
            .section_flat(at, normal)
            .unwrap()
            .expect("a flat solid is cut face by face");
        let engine = body.section_by_engine(at, normal).unwrap();
        (total(&flat), total(&engine))
    }

    fn prism(sides: usize) -> Body {
        let pts: Vec<[f64; 3]> = (0..sides)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / sides as f64;
                [10.0 * a.cos(), 10.0 * a.sin(), 0.0]
            })
            .collect();
        Body::extruded(
            &[Curve::polyline(pts, true).unwrap()],
            [0.0, 0.0, 1.0],
            5.0,
            true,
        )
        .unwrap()
    }

    #[test]
    fn a_prism_is_cut_as_the_engine_cuts_it() {
        let body = prism(24);
        for (at, normal) in [
            ([0.3, 0.0, 0.0], [1.0, 0.2, 0.0]),
            ([0.0, 0.0, 2.0], [0.0, 0.0, 1.0]),
            ([1.0, -2.0, 1.0], [0.3, 1.0, 0.1]),
        ] {
            let (ours, theirs) = compare(&body, at, normal);
            assert!(
                (ours - theirs).abs() < 1e-6 * theirs.max(1.0),
                "{ours} vs {theirs}"
            );
        }
    }

    #[test]
    fn a_box_and_an_l_shape_are_cut_as_the_engine_cuts_them() {
        let boxed = Body::cuboid([0.0; 3], [10.0, 6.0, 4.0]).unwrap();
        let (ours, theirs) = compare(&boxed, [3.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(
            (ours - theirs).abs() < 1e-6 * theirs.max(1.0),
            "{ours} vs {theirs}"
        );

        let pts = vec![
            [0.0, 0.0, 0.0],
            [20.0, 0.0, 0.0],
            [20.0, 8.0, 0.0],
            [8.0, 8.0, 0.0],
            [8.0, 20.0, 0.0],
            [0.0, 20.0, 0.0],
        ];
        let l = Body::extruded(
            &[Curve::polyline(pts, true).unwrap()],
            [0.0, 0.0, 1.0],
            6.0,
            true,
        )
        .unwrap();
        let (ours, theirs) = compare(&l, [0.0, 12.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(
            (ours - theirs).abs() < 1e-6 * theirs.max(1.0),
            "{ours} vs {theirs}"
        );
    }

    #[test]
    fn a_plane_through_corners_is_cut_as_the_engine_cuts_it() {
        let body = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        // Through two opposite corners: the diagonal of the cut.
        let (ours, theirs) = compare(&body, [0.0; 3], [1.0, -1.0, 0.0]);
        assert!(
            (ours - theirs).abs() < 1e-6 * theirs.max(1.0),
            "{ours} vs {theirs}"
        );
        // Through a whole edge of the box and no more: one segment, not one per face using it.
        let (ours, theirs) = compare(&body, [0.0; 3], [1.0, 1.0, 0.0]);
        assert!(
            (ours - theirs).abs() < 1e-6 * theirs.max(1.0),
            "{ours} vs {theirs}"
        );
        // A plane that holds a whole face is left to the engine.
        assert!(
            body.section_flat([0.0; 3], [0.0, 1.0, 0.0])
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn a_prism_with_vertices_on_the_cut_is_cut_as_the_engine_cuts_it() {
        let body = prism(24);
        // The plane y = 0 passes through the vertices at angle 0 and pi, and along the edges there.
        let (ours, theirs) = compare(&body, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(
            (ours - theirs).abs() < 1e-6 * theirs.max(1.0),
            "{ours} vs {theirs}"
        );
    }
}
