//! The two families of a network of curves: the curves that run across each other, each in order
//! along the other family's direction. A network surface is made from them, and a network record
//! remakes from the same split.

use curva_kernel::{Curve, Point, dot, sub, unit};

/// The curves split into two families running across each other, each in order along the other.
pub fn network_families(curves: &[Curve]) -> Option<(Vec<Curve>, Vec<Curve>)> {
    let chord = |c: &Curve| -> Option<(Point, Point)> {
        let points = c.sample().ok()?;
        let (a, b) = (*points.first()?, *points.last()?);
        Some((unit(sub(b, a))?, points[points.len() / 2]))
    };
    let first = chord(curves.first()?)?.0;
    let mut us: Vec<(Curve, Point)> = Vec::new();
    let mut vs: Vec<(Curve, Point)> = Vec::new();
    for curve in curves {
        let (direction, middle) = chord(curve)?;
        if dot(direction, first).abs() > 0.7 {
            us.push((curve.clone(), middle));
        } else {
            vs.push((curve.clone(), middle));
        }
    }
    if us.len() < 2 || vs.len() < 2 {
        return None;
    }
    // Each family in order along the other family's direction.
    let along_v = chord(&vs[0].0)?.0;
    let along_u = first;
    us.sort_by(|a, b| dot(a.1, along_v).total_cmp(&dot(b.1, along_v)));
    vs.sort_by(|a, b| dot(a.1, along_u).total_cmp(&dot(b.1, along_u)));
    Some((
        us.into_iter().map(|(c, _)| c).collect(),
        vs.into_iter().map(|(c, _)| c).collect(),
    ))
}
