//! A body's edges as exact curves: one edge (`Body::edge_curve`), all of them in the mesh's
//! order for snapping, ties and printing (`Body::edge_curves`, #792), and with the faces that
//! meet at each, for drawings (`Body::exact_edges`).
//!
//! The first two are worked out once for the faces as made and kept for every copy of them,
//! each copy only placing them (#963): a model of many copies of a few shapes pays for the
//! shapes, not the copies.

use crate::body::Body;
use crate::{BodyMesh, Curve, KernelError, Point};
use solidcore_record::brep::Brep as Record;

impl Body {
    /// The edge numbered `index` (as in [`crate::BodyMesh::edge_ids`]) as an exact curve: a line, an
    /// arc, an ellipse's part or the NURBS it lies on, trimmed to the edge. Edges the engine
    /// holds only as a traced intersection come back as the polyline through their mesh points.
    pub fn edge_curve(&self, index: usize) -> Result<Curve, KernelError> {
        let mesh = self.shared_mesh()?;
        let made = match mesh.edge_ids.iter().position(|id| *id == index) {
            Some(at) => self
                .edges_as_made(exact_edges_of)?
                .get(at)
                .cloned()
                .ok_or_else(|| KernelError(format!("the body has no edge {index}")))??,
            // An edge the drawing leaves out, such as a seam, has no mesh points: made alone.
            None => exact_edge(self.unplaced_record()?, index, Vec::new())?,
        };
        Ok(self.placed_curve(&made))
    }

    /// The edges as their exact curves, one for each of the mesh's edges and in its order (curve
    /// `i` is edge [`crate::BodyMesh::edge_ids`]`[i]`), for picking, snapping, ties and printing: a
    /// circular edge is a circle, whose ends, middle and centre snap as Rhino's do (#792). An
    /// edge that can't be made exact is its meshed run of points. Drawing keeps the meshed runs.
    pub fn edge_curves(&self) -> Result<Vec<Curve>, KernelError> {
        let mesh = self.shared_mesh()?;
        let made = self.edges_as_made(exact_edges_of)?;
        Ok(made
            .iter()
            .zip(&mesh.edges)
            .map(|(exact, run)| match exact {
                Ok(curve) => self.placed_curve(curve),
                Err(_) => self.placed_curve(&meshed_run(run.clone())),
            })
            .collect())
    }
}

/// Each of the mesh's edges as an exact curve, where it can be made one: the faces' edges as
/// made, which [`Body::edges_as_made`] keeps for every copy.
fn exact_edges_of(record: &Record, mesh: &BodyMesh) -> Vec<Result<Curve, KernelError>> {
    mesh.edge_ids
        .iter()
        .zip(&mesh.edges)
        .map(|(&index, run)| exact_edge(record, index, run.clone()))
        .collect()
}

/// An edge's meshed run of points as a curve: a line for two, a polyline for more, a point for
/// one.
fn meshed_run(run: Vec<Point>) -> Curve {
    let fallback = Curve::Point {
        at: run.first().copied().unwrap_or([0.0; 3]),
    };
    match run.len() {
        0 | 1 => fallback,
        2 => Curve::line(run[0], run[1]).unwrap_or(fallback),
        _ => Curve::polyline(run, false).unwrap_or(fallback),
    }
}

/// Record edge `index` as an exact curve, trimmed to the edge where its meshed run of points,
/// `traced`, lies.
fn exact_edge(record: &Record, index: usize, traced: Vec<Point>) -> Result<Curve, KernelError> {
    use solidcore_record::brep::Curve as Kind;
    {
        let edge = record
            .edges
            .get(index)
            .ok_or_else(|| KernelError(format!("the body has no edge {index}")))?;
        let corner = |at: usize| {
            record
                .vertices
                .get(edge.vertices[at] as usize)
                .map(|v| v.point)
                .ok_or_else(|| KernelError("an edge without its vertices".to_owned()))
        };
        let (start, end) = (corner(0)?, corner(1)?);
        let spline = |knots: &[f64], points: Vec<Point>, weights: Vec<f64>| {
            let degree = knots.len().saturating_sub(points.len() + 1);
            Curve::nurbs(degree, knots.to_vec(), points, weights)
        };
        // A circle, ellipse or line as itself, so a fillet's edge comes back an arc whose centre
        // ties and prints read directly; anything else as the NURBS the engine holds it on.
        let shape = match &edge.curve {
            Kind::Circle { .. } | Kind::Ellipse { .. } | Kind::Line { .. } => &edge.curve,
            other => edge.nurbs.as_ref().unwrap_or(other),
        };
        let whole = match shape {
            Kind::Line { .. } => return Curve::line(start, end),
            Kind::Circle { frame, radius } => {
                Curve::circle_on(frame.origin, *radius, frame.x_axis, frame.y_axis)?
            }
            Kind::Ellipse { frame, radii } => Curve::ellipse(
                frame.origin,
                frame.x_axis.map(|v| v * radii[0]),
                frame.y_axis.map(|v| v * radii[1]),
            )?,
            Kind::Polyline { points } => Curve::polyline(points.clone(), false)?,
            Kind::Spline { knots, points } => spline(knots, points.clone(), Vec::new())?,
            Kind::RationalSpline { knots, homogeneous } => spline(
                knots,
                homogeneous
                    .iter()
                    .map(|h| [h[0] / h[3], h[1] / h[3], h[2] / h[3]])
                    .collect(),
                homogeneous.iter().map(|h| h[3]).collect(),
            )?,
            Kind::SurfaceIntersection { .. } => return Curve::polyline(traced, false),
        };
        trimmed_to(&whole, start, end, &traced)
    }
}

/// The piece of `whole` between an edge's ends, `start` and `end`, that runs where its meshed
/// points, `traced`, do.
fn trimmed_to(
    whole: &Curve,
    start: Point,
    end: Point,
    traced: &[Point],
) -> Result<Curve, KernelError> {
    let closed_edge = crate::gap(start, end) < 1e-9;
    let pieces = if closed_edge {
        whole.cut_at(&[start])?
    } else {
        whole.cut_at(&[start, end])?
    };
    let middle = traced.get(traced.len() / 2).copied();
    let off = |piece: &Curve| -> f64 {
        let Some(middle) = middle else { return 0.0 };
        piece
            .sample()
            .map(|points| {
                points
                    .iter()
                    .map(|p| crate::gap(*p, middle))
                    .fold(f64::INFINITY, f64::min)
            })
            .unwrap_or(f64::INFINITY)
    };
    let ends_match = |piece: &Curve| {
        piece.sample().is_ok_and(|points| {
            let (Some(a), Some(b)) = (points.first(), points.last()) else {
                return false;
            };
            let near =
                |p: Point, q: Point| crate::gap(p, q) < 1e-6 * (1.0 + crate::gap(start, end));
            closed_edge || (near(*a, start) && near(*b, end)) || (near(*a, end) && near(*b, start))
        })
    };
    pieces
        .into_iter()
        .filter(ends_match)
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .ok_or_else(|| KernelError("could not trim the edge's curve".to_owned()))
}
impl Body {
    /// The body's edges as their exact curves (lines between their vertices, circles and
    /// splines as the engine holds them), each with the faces that meet at it, by number. For
    /// drawings, which want edges exact rather than as the display draws them.
    pub fn exact_edges(&self) -> Result<Vec<(Curve, Vec<usize>)>, KernelError> {
        use solidcore_record::brep::Curve as RecordCurve;
        let record = self.record()?;
        let point = |index: u32| {
            record
                .vertices
                .get(index as usize)
                .map(|v| v.point)
                .ok_or_else(|| KernelError("an edge's vertex is missing".to_owned()))
        };
        let mut out = Vec::new();
        for edge in &record.edges {
            let curve = match &edge.curve {
                RecordCurve::Line { .. } => {
                    Curve::line(point(edge.vertices[0])?, point(edge.vertices[1])?)?
                }
                curve => crate::from_record_curve(
                    edge.nurbs.as_ref().unwrap_or(curve),
                    Some(edge.interval),
                )?,
            };
            let faces = edge.uses.iter().map(|used| used.face as usize).collect();
            out.push((curve, faces));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::{exact_edge, meshed_run};
    use crate::{Body, Curve, Similarity, gap};

    /// The edges worked out from the copy's own placed record and mesh, as before #963.
    fn afresh(body: &Body) -> Vec<Curve> {
        let record = body.record().unwrap();
        let mesh = body.mesh().unwrap();
        mesh.edge_ids
            .iter()
            .zip(mesh.edges)
            .map(|(&index, run)| {
                exact_edge(&record, index, run.clone()).unwrap_or_else(|_| meshed_run(run))
            })
            .collect()
    }

    /// How far `a`'s sampled points lie from `b`.
    fn strays(a: &Curve, b: &Curve) -> f64 {
        a.sample()
            .unwrap()
            .iter()
            .map(|p| gap(b.closest_point(*p).unwrap(), *p))
            .fold(0.0, f64::max)
    }

    /// #963: a copy's exact edges are its shape's, placed: each runs along the edge drawn for
    /// it, and moved, turned or scaled they are the curves the copy worked out alone. Asked of
    /// one copy, they are there for every copy of the shape.
    #[test]
    fn copies_place_their_shape_s_exact_edges_made_once_for_them_all() {
        // A block with a straight front and side, a round back and a smoothly bowed side:
        // lines and splines.
        let back = Curve::Arc {
            centre: [2.0, 3.0, 0.0],
            radius: 2.0,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            sweep: std::f64::consts::PI,
        };
        let outline = crate::join_all(&[
            Curve::line([0.0; 3], [4.0, 0.0, 0.0]).unwrap(),
            Curve::line([4.0, 0.0, 0.0], [4.0, 3.0, 0.0]).unwrap(),
            back,
            Curve::interpolated(vec![[0.0, 3.0, 0.0], [-1.0, 1.5, 0.0], [0.0; 3]], false).unwrap(),
        ])
        .unwrap();
        // One edge is rounded, for arcs beside the bowed side's splines.
        let shape = Body::extruded(&outline, [0.0, 0.0, 1.0], 2.0, true)
            .unwrap()
            .blended(&[3], 0.5, false)
            .unwrap();
        let alike = Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap();
        let copies = [
            shape.translated([10.0, -5.0, 2.0]),
            shape.mapped(&Similarity::rotation([1.0, 2.0, 0.0], [0.6, 0.0, 0.8], 0.9)),
            shape.mapped(&Similarity::scaling([3.0, 0.0, 1.0], 2.5)),
            shape
                .mapped(&Similarity::mirror([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]))
                .translated([0.0, 0.0, 7.0]),
        ];
        assert!(!shape.edges_are_made());
        copies[0].edge_curves().unwrap();
        assert!(shape.edges_are_made() && copies.iter().all(Body::edges_are_made));
        assert!(!alike.edges_are_made());
        for copy in &copies {
            let placed = copy.edge_curves().unwrap();
            let mesh = copy.mesh().unwrap();
            assert_eq!(placed.len(), mesh.edges.len());
            assert!(placed.iter().any(|c| matches!(c, Curve::Arc { .. })));
            assert!(placed.iter().any(|c| matches!(c, Curve::Nurbs { .. })));
            // Each curve runs along the edge drawn for it.
            for (curve, run) in placed.iter().zip(&mesh.edges) {
                for p in run {
                    let off = gap(curve.closest_point(*p).unwrap(), *p);
                    assert!(off < 1e-6, "{p:?} is {off} off {curve:?}");
                }
            }
            // One edge asked for alone is the same curve.
            for (at, id) in mesh.edge_ids.iter().enumerate() {
                assert_eq!(copy.edge_curve(*id).unwrap(), placed[at]);
            }
        }
        // Moved, turned or scaled, they are the curves each copy worked out alone. Mirrored,
        // the engine numbers the copy's edges anew, so the copy's own record gave other edges
        // than the drawn ones; placed from the shape, they are the drawn ones, as above.
        for copy in &copies[..3] {
            let placed = copy.edge_curves().unwrap();
            let alone = afresh(copy);
            assert_eq!(placed.len(), alone.len());
            for (a, b) in placed.iter().zip(&alone) {
                assert_eq!(
                    std::mem::discriminant(a),
                    std::mem::discriminant(b),
                    "{a:?} {b:?}"
                );
                assert!(strays(a, b) < 1e-6 && strays(b, a) < 1e-6, "{a:?}\n{b:?}");
            }
        }
    }
}

/// How close two edge ends must be to be one joint, in millimetres.
const JOINT: f64 = 1e-5;
/// How nearly opposite the two outward directions at a joint must be to carry on smoothly: the
/// cosine of about 0.3 degrees.
const SMOOTH: f64 = -0.999_99;

/// The two ends of an edge curve, each as its point and the direction out of the curve there.
fn ends_of(curve: &Curve) -> Result<[(Point, Point); 2], KernelError> {
    let spline = crate::Spline::of(curve)?;
    let (start, end) = spline.domain();
    let out_at_start = crate::vectors::sub([0.0; 3], spline.derivative(start));
    Ok([
        (spline.point(start), out_at_start),
        (spline.point(end), spline.derivative(end)),
    ])
}

/// Whether two edges meet at a joint where they carry on smoothly.
fn carry_on(a: &[(Point, Point); 2], b: &[(Point, Point); 2]) -> bool {
    a.iter().any(|(pa, ta)| {
        b.iter().any(|(pb, tb)| {
            crate::vectors::gap(*pa, *pb) < JOINT
                && matches!(
                    (crate::vectors::unit(*ta), crate::vectors::unit(*tb)),
                    (Some(ua), Some(ub)) if crate::vectors::dot(ua, ub) < SMOOTH
                )
        })
    })
}

impl Body {
    /// The edges in the smooth chain that edge `index` belongs to (Rhino's ChainEdges): edges
    /// meeting at a joint where their tangents carry on, followed from one to the next, the
    /// picked edge included, in the body's edge numbering. An edge with no such partner is alone.
    pub fn chained_edges(&self, index: usize) -> Result<Vec<usize>, KernelError> {
        let mesh = self.shared_mesh()?;
        let curves = self.edge_curves()?;
        let Some(first) = mesh.edge_ids.iter().position(|id| *id == index) else {
            return Ok(vec![index]);
        };
        let ends: Vec<[(Point, Point); 2]> =
            curves.iter().map(ends_of).collect::<Result<_, _>>()?;
        let mut seen = vec![false; curves.len()];
        seen[first] = true;
        let mut stack = vec![first];
        let mut chain = Vec::new();
        while let Some(at) = stack.pop() {
            chain.push(mesh.edge_ids[at]);
            for (next, done) in seen.iter_mut().enumerate() {
                if !*done && carry_on(&ends[at], &ends[next]) {
                    *done = true;
                    stack.push(next);
                }
            }
        }
        chain.sort_unstable();
        Ok(chain)
    }
}

#[cfg(test)]
mod chain_tests {
    use crate::join::join_all;
    use crate::{Body, Curve};

    /// A stadium: two lines and two half circles, each joined with its tangent carried on.
    fn stadium() -> Body {
        let bottom = Curve::line([0.0, -5.0, 0.0], [10.0, -5.0, 0.0]).unwrap();
        let right = Curve::arc(
            [10.0, 0.0, 0.0],
            [10.0, -5.0, 0.0],
            [10.0, 5.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .unwrap();
        let top = Curve::line([10.0, 5.0, 0.0], [0.0, 5.0, 0.0]).unwrap();
        let left = Curve::arc(
            [0.0; 3],
            [0.0, 5.0, 0.0],
            [0.0, -5.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        )
        .unwrap();
        let loops = join_all(&[bottom, right, top, left]).unwrap();
        assert_eq!(loops.len(), 1);
        Body::planar(&loops).unwrap()
    }

    #[test]
    fn a_smooth_loop_chains_all_its_edges() {
        let body = stadium();
        let edges = body.shared_mesh().unwrap().edge_ids.clone();
        assert_eq!(edges.len(), 4);
        for edge in edges {
            let mut chain = body.chained_edges(edge).unwrap();
            chain.sort_unstable();
            let mut all = body.shared_mesh().unwrap().edge_ids.clone();
            all.sort_unstable();
            assert_eq!(chain, all);
        }
    }

    #[test]
    fn a_corner_does_not_chain() {
        let body = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let edges = body.shared_mesh().unwrap().edge_ids.clone();
        for edge in edges {
            assert_eq!(body.chained_edges(edge).unwrap(), vec![edge]);
        }
    }
}
