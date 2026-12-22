//! `Join` for surfaces and polysurfaces, as in Rhino (#850): those whose open edges meet within
//! tolerance become one polysurface, a solid when it closes. Each set that meets is joined on its
//! own, so surfaces far apart stay apart.

use crate::Message;
use crate::commands::bodies_of;
use crate::recipe::{Context, Derived, Made};
use curva_document::Shape;
use curva_kernel::{Body, Point, SEW_TOLERANCE, gap};

/// Two or more surfaces or polysurfaces among `chosen` whose open edges meet, joined, each set
/// on the first one's layer; others are left to the rest of `Join`.
pub(super) fn join_bodies(
    cx: &Context<'_>,
    chosen: &[u64],
    result: &mut Made,
) -> Result<(), Message> {
    let bodies = bodies_of(cx.doc, chosen);
    if bodies.len() < 2 {
        return Ok(());
    }
    let borders: Vec<Vec<[Point; 3]>> = bodies
        .iter()
        .map(|(_, b)| open_edges(b))
        .collect::<Result<_, _>>()?;
    let mut set: Vec<usize> = (0..bodies.len()).collect();
    for i in 0..bodies.len() {
        for j in i + 1..bodies.len() {
            if meet(&borders[i], &borders[j]) {
                let (a, b) = (root(&mut set, i), root(&mut set, j));
                set[b] = a;
            }
        }
    }
    for first in 0..bodies.len() {
        let members: Vec<usize> = (0..bodies.len())
            .filter(|&k| root(&mut set, k) == first)
            .collect();
        if members.len() < 2 {
            continue;
        }
        let parts: Vec<Body> = members.iter().map(|&k| bodies[k].1.clone()).collect();
        let joined = Body::assembled(&parts)
            .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
        result.derived.push(Derived {
            shape: Shape::Body(joined),
            from: bodies[first].0,
            history: None,
        });
        result.remove.extend(members.iter().map(|&k| bodies[k].0));
    }
    Ok(())
}

/// The set `i` belongs to, named by its first member.
fn root(set: &mut [usize], mut i: usize) -> usize {
    while set[i] != i {
        set[i] = set[set[i]];
        i = set[i];
    }
    i
}

/// The start, middle and end of each edge only one face uses.
fn open_edges(body: &Body) -> Result<Vec<[Point; 3]>, Message> {
    // An engine failure is passed on, not read as "no open edges".
    let edges = body
        .exact_edges()
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    Ok(edges
        .into_iter()
        .filter(|(_, faces)| faces.len() == 1)
        .filter_map(|(curve, _)| {
            let p = curve.divided(2).ok()?;
            (p.len() == 3).then(|| [p[0], p[1], p[2]])
        })
        .collect())
}

/// Whether an open edge of one lies on an open edge of the other, either way round.
fn meet(a: &[[Point; 3]], b: &[[Point; 3]]) -> bool {
    let near = |p: Point, q: Point| gap(p, q) <= SEW_TOLERANCE;
    a.iter().any(|e| {
        b.iter().any(|f| {
            near(e[1], f[1])
                && ((near(e[0], f[0]) && near(e[2], f[2]))
                    || (near(e[0], f[2]) && near(e[2], f[0])))
        })
    })
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    fn plane(x: f64) -> Body {
        let corners = vec![
            [x, 0.0, 0.0],
            [x + 10.0, 0.0, 0.0],
            [x + 10.0, 10.0, 0.0],
            [x, 10.0, 0.0],
        ];
        Body::planar(&[Curve::polyline(corners, true).unwrap()]).unwrap()
    }

    #[test]
    fn two_planes_sharing_an_edge_join_into_one_open_polysurface() {
        // As Rhino 8's Join (#850): one open polysurface of 2 faces, area 200.
        let mut doc = Document::default();
        let a = doc.add_shape(curva_document::Shape::Body(plane(0.0)));
        let b = doc.add_shape(curva_document::Shape::Body(plane(10.0)));
        doc.select(&[a, b]);
        run(&mut doc, &["join"]);
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 1);
        let body = objects[0].shape.body().unwrap();
        assert_eq!(body.face_count().unwrap(), 2);
        assert!(!body.is_solid());
        assert!((body.area().unwrap() - 200.0).abs() < 1e-6);
    }

    #[test]
    fn planes_far_apart_stay_apart() {
        let mut doc = Document::default();
        let a = doc.add_shape(curva_document::Shape::Body(plane(0.0)));
        let b = doc.add_shape(curva_document::Shape::Body(plane(30.0)));
        doc.select(&[a, b]);
        run(&mut doc, &["join"]);
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn an_exploded_box_joins_back_into_the_solid() {
        // Rhino 8: Explode gives 6 surfaces; joined again they close into volume 1000.
        let mut doc = Document::default();
        let id = doc.add_shape(curva_document::Shape::Body(
            Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap(),
        ));
        doc.select(&[id]);
        run(&mut doc, &["explode"]);
        assert_eq!(doc.state().objects.len(), 6);
        let all: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.select(&all);
        run(&mut doc, &["join"]);
        let objects = &doc.state().objects;
        assert_eq!(objects.len(), 1);
        let body = objects[0].shape.body().unwrap();
        assert!(body.is_solid());
        assert!((body.volume().unwrap() - 1000.0).abs() < 1e-6);
    }
}
