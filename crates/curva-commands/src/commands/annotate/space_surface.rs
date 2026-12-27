//! The faces picked for a `Space` made `Surface`: each flat and level face of a solid or a surface
//! gives its outline and holes, as the slab's `FromSurface` does. The picking is copied from the slab
//! command rather than shared with it, so a space does not depend on the slab's commands; the rule
//! is the same. A face that is not flat and level is refused.

use crate::Message;
use crate::commands::architecture::slab::ring;
use crate::recipe::{Context, Value};
use curva_document::outline_join::{RegionError, face_picks, regions};
use curva_kernel::{Curve, Point};

/// The outline and holes of one picked face.
pub(crate) struct Floor {
    /// The face's outer outline, closed without a repeated corner.
    pub(crate) outline: Vec<Point>,
    /// The inner outlines of the face: the holes it keeps.
    pub(crate) holes: Vec<Vec<Point>>,
}

/// Copied from architecture/slab.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// The floors of the faces picked for a `Surface` space, the picks being the first value given.
/// Fails when a picked face is not flat and level, or its edges are not straight.
pub(crate) fn surfaces(cx: &Context<'_>) -> Result<Vec<Floor>, Message> {
    let Some(Value::Faces(picked)) = cx.values.first() else {
        return Ok(Vec::new());
    };
    let mut rings = Vec::new();
    for &(id, face) in picked {
        let body = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.body())
            .ok_or_else(|| Message::new("error.space.surface"))?;
        let lone = body
            .faces_only(&[face])
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        let curves = lone
            .edge_curves()
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        rings.extend(surface_rings(&curves)?);
    }
    Ok(floors_of(rings))
}

/// Copied from architecture/slab.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// The closed outlines and holes of one surface, from its edges, when it is flat and level and its
/// edges are straight. Curved edges wait on OPO's curves.
fn surface_rings(curves: &[Curve]) -> Result<Vec<Vec<Point>>, Message> {
    let refused = || Message::new("error.space.surface");
    let corners = straight_corners(curves).ok_or_else(refused)?;
    let z = corners.first().ok_or_else(refused)?[2];
    if corners.iter().any(|p| (p[2] - z).abs() > 1e-6) {
        return Err(refused());
    }
    let size = corners
        .iter()
        .fold(1.0_f64, |m, p| m.max(p[0].abs()).max(p[1].abs()));
    let picks = face_picks(curves, size * 1e-4);
    let plane = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    // A join that fails is refused too: the face cannot be made into a space. This differs from
    // 4eb8870cd, where Join carries the KernelError and the slab reports it as error.geometry: on
    // this branch outline_join.rs has no payload, so there is no detail to report.
    let groups = regions(curves, &picks, plane, false).map_err(|e| match e {
        RegionError::Outside | RegionError::Join => refused(),
    })?;
    let mut rings = Vec::new();
    for group in distinct(groups) {
        for curve in &group {
            rings.push(ring(curve).ok_or_else(refused)?);
        }
    }
    Ok(rings)
}

/// Copied from architecture/slab.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// The corners of a surface's straight edges, or `None` when an edge is curved.
fn straight_corners(curves: &[Curve]) -> Option<Vec<Point>> {
    let mut corners = Vec::new();
    for curve in curves {
        match curve {
            Curve::Line { start, end } => corners.extend([*start, *end]),
            Curve::Polyline { points, .. } => corners.extend(points.iter().copied()),
            _ => return None,
        }
    }
    (!corners.is_empty()).then_some(corners)
}

/// Copied from architecture/slab.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// The floors of rings: a ring lies in another when its first corner does, and the rings at an even
/// depth are outlines with those one deeper as their holes. Picked outlines do not cross.
fn floors_of(rings: Vec<Vec<Point>>) -> Vec<Floor> {
    let inside: Vec<Vec<usize>> = (0..rings.len())
        .map(|i| {
            (0..rings.len())
                .filter(|&j| j != i && contains(&rings[j], rings[i][0]))
                .collect()
        })
        .collect();
    (0..rings.len())
        // Rings at an even depth are outlines; those one deeper are their holes.
        .filter(|&i| inside[i].len().is_multiple_of(2))
        .map(|i| Floor {
            outline: rings[i].clone(),
            holes: (0..rings.len())
                .filter(|&h| inside[h].len() == inside[i].len() + 1 && inside[h].contains(&i))
                .map(|h| rings[h].clone())
                .collect(),
        })
        .collect()
}

/// Copied from architecture/slab.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// Whether `p` is inside the outline `ring`, in plan.
fn contains(ring: &[Point], p: Point) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            inside = !inside;
        }
    }
    inside
}

/// Copied from architecture/slab_cut.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// Each face once: one per region, keyed by its outer outline's box, so faces that touch at a
/// corner or have equal areas are not mistaken for one another.
fn distinct(groups: Vec<Vec<Curve>>) -> Vec<Vec<Curve>> {
    let mut seen: Vec<[i64; 4]> = Vec::new();
    let mut faces = Vec::new();
    for group in groups {
        let Some(outer) = group.iter().max_by(|a, b| {
            area(a)
                .abs()
                .partial_cmp(&area(b).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            continue;
        };
        let Ok(points) = outer.sample() else {
            continue;
        };
        let key = bounds(&points);
        if !seen.contains(&key) {
            seen.push(key);
            faces.push(group);
        }
    }
    faces
}

/// Copied from architecture/slab_cut.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// The box of points, in tenths of a millimetre, as whole numbers.
fn bounds(points: &[Point]) -> [i64; 4] {
    let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for p in points {
        b[0] = b[0].min(p[0]);
        b[1] = b[1].min(p[1]);
        b[2] = b[2].max(p[0]);
        b[3] = b[3].max(p[1]);
    }
    b.map(|v| (v * 10.0).round() as i64)
}

/// Copied from architecture/slab_cut.rs (commit 4eb8870cd): the same rule as the slab's FromSurface.
/// The signed area of a closed curve in plan, by the shoelace formula over its samples.
fn area(curve: &Curve) -> f64 {
    let Ok(points) = curve.sample() else {
        return 0.0;
    };
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::annotation::Annotation;
    use curva_document::room_spaces::ROOM_KEY;
    use curva_document::spaces::OUTLINE_KEY;
    use curva_document::{Document, Shape};

    /// The face of a box whose normal points along `z`, its sign given by `up`.
    fn box_face(body: &curva_kernel::Body, up: bool) -> usize {
        let count = body.face_count().expect("faces");
        (0..count)
            .find(|&face| {
                let normal = body
                    .face_normal_near(face, [3000.0, 2000.0, 0.0])
                    .unwrap_or([0.0, 0.0, 0.0]);
                if up {
                    normal[2] > 0.9
                } else {
                    normal[2].abs() < 0.1
                }
            })
            .expect("the box has such a face")
    }

    /// A 6 by 4 by 3 m solid box, added to the document, with its id and body.
    fn a_box(doc: &mut Document) -> (u64, curva_kernel::Body) {
        let body =
            curva_kernel::Body::cuboid([0.0, 0.0, 0.0], [6000.0, 4000.0, 3000.0]).expect("a box");
        let id = doc.add_shape(Shape::Body(body.clone()));
        (id, body)
    }

    /// The labels of the spaces made: the texts that keep an outline.
    fn space_labels(doc: &Document) -> Vec<&curva_document::Object> {
        doc.state()
            .objects
            .iter()
            .filter(|o| {
                matches!(o.shape, Shape::Annotation(Annotation::Text(_)))
                    && o.user_text.contains_key(OUTLINE_KEY)
            })
            .collect()
    }

    #[test]
    fn a_flat_top_face_makes_one_space_with_no_room_key() {
        let mut doc = Document::default();
        let (solid, body) = a_box(&mut doc);
        let top = box_face(&body, true);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "Space");
        processor.submit(&mut doc, "Surface");
        doc.select_faces(&[(solid, top)]);
        processor.submit(&mut doc, "");
        let labels = space_labels(&doc);
        assert_eq!(labels.len(), 1, "one space from the top face");
        assert!(
            !labels[0].user_text.contains_key(ROOM_KEY),
            "a surface space is not a room"
        );
        assert!(
            doc.state().objects.iter().any(|o| o.id == solid),
            "the box is kept"
        );
    }

    #[test]
    fn a_side_face_is_refused_with_an_error_and_makes_no_space() {
        let mut doc = Document::default();
        let (solid, body) = a_box(&mut doc);
        let side = box_face(&body, false);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "Space");
        processor.submit(&mut doc, "Surface");
        doc.select_faces(&[(solid, side)]);
        processor.submit(&mut doc, "");
        assert!(
            space_labels(&doc).is_empty(),
            "a side face is not flat and level"
        );
        assert!(
            processor.history().iter().any(|line| line.error),
            "the refusal is said on the command line"
        );
    }
}
