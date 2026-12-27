//! solidcore operations Curva uses as they are: surfaces from curves (boundary, network, patch,
//! ruled), extending, untrimming and splitting surfaces, sections, intersections, projection,
//! moving faces, curve blends, extensions and curvature combs, control nets. None of these is
//! custom (spec `docs/specs/engine-gaps.md` §1): the engine does the work.

use crate::body::{Body, failed};
use crate::record_io::{from_record_curve, to_record_curve, to_record_spline};
use crate::{Curve, KernelError, Point, gap};
use solidcore_record::brep::Curve as RecordCurve;

fn records(curves: &[Curve]) -> Result<Vec<RecordCurve>, KernelError> {
    curves.iter().map(to_record_curve).collect()
}

/// How far a map may be from a similarity, relative to its scale: the images of x, y and z must
/// be equal in length and at right angles to this much. A segment that shrinks to this fraction
/// of its length or less has collapsed to nothing.
const SIMILAR: f64 = 1e-9;

/// A point under an affine map: the rows are the images of x, y and z, then the move.
fn affine_point(map: [[f64; 4]; 4], p: Point) -> Point {
    std::array::from_fn(|j| p[0] * map[0][j] + p[1] * map[1][j] + p[2] * map[2][j] + map[3][j])
}

/// A direction under the linear part of an affine map (no move).
fn affine_direction(map: [[f64; 4]; 4], v: Point) -> Point {
    std::array::from_fn(|j| v[0] * map[0][j] + v[1] * map[1][j] + v[2] * map[2][j])
}

/// The scale of a map that is a similarity (a move, a turn, a mirror or a uniform scale) within
/// `SIMILAR`; None for any other map.
fn similarity_scale(map: [[f64; 4]; 4]) -> Option<f64> {
    let rows: [Point; 3] = std::array::from_fn(|i| [map[i][0], map[i][1], map[i][2]]);
    let length = |v: Point| gap(v, [0.0; 3]);
    let dot = |a: Point, b: Point| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let s = length(rows[0]);
    let equal = |a: f64| (a - s).abs() <= SIMILAR * s;
    let level = |a: f64| a.abs() <= SIMILAR * s * s;
    (s > 0.0
        && equal(length(rows[1]))
        && equal(length(rows[2]))
        && level(dot(rows[0], rows[1]))
        && level(dot(rows[0], rows[2]))
        && level(dot(rows[1], rows[2])))
    .then_some(s)
}

/// Whether a segment that was `before` long is now `after` long or less: flattened to nothing.
fn collapses(before: f64, after: f64) -> bool {
    before > 0.0 && after <= SIMILAR * before
}

/// A curve in the engine's sweep form (lines, arcs, NURBS) as a Curva curve, over `interval`
/// of its own parameter.
fn from_sweep_curve(
    curve: &solidcore_ops::sweep::Curve,
    interval: [f64; 2],
) -> Result<Curve, KernelError> {
    use solidcore_ops::sweep::Curve as S;
    match curve {
        S::Line { start, end } => from_record_curve(
            &RecordCurve::Line {
                start: *start,
                end: *end,
            },
            Some(interval),
        ),
        S::Arc {
            center,
            axis,
            reference,
            radius,
            ..
        } => {
            let x = crate::unit(*reference).unwrap_or([1.0, 0.0, 0.0]);
            let y = crate::cross(crate::unit(*axis).unwrap_or([0.0, 0.0, 1.0]), x);
            from_record_curve(
                &RecordCurve::Circle {
                    frame: solidcore_record::brep::Frame {
                        origin: *center,
                        x_axis: x,
                        y_axis: y,
                    },
                    radius: *radius,
                },
                Some(interval),
            )
        }
        // The engine gives each control point as it is, with its weight beside it
        // (`[x, y, z, w]`); the record's rational spline wants it multiplied by the weight
        // (`[x·w, y·w, z·w, w]`). Taken as they came, weighted points (every cut through a
        // cylinder, cone or sphere) moved out by one over their weight.
        S::Nurbs { points, knots, .. } => from_record_curve(
            &RecordCurve::RationalSpline {
                knots: knots.clone(),
                homogeneous: points
                    .iter()
                    .map(|&[x, y, z, w]| [x * w, y * w, z * w, w])
                    .collect(),
            },
            Some(interval),
        ),
    }
}

fn from_sweep(
    pieces: Vec<(solidcore_ops::sweep::Curve, [f64; 2])>,
) -> Result<Vec<Curve>, KernelError> {
    pieces
        .iter()
        .map(|(curve, interval)| from_sweep_curve(curve, *interval))
        .collect()
}

fn sweep_records(curves: &[Curve]) -> Result<Vec<solidcore_ops::sweep::Curve>, KernelError> {
    let mut out = Vec::new();
    for curve in curves {
        out.extend(crate::extrude::sweep_pieces(curve)?);
    }
    Ok(out)
}
/// How a surface or curve carries on past its edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carry {
    /// The surface or curve itself, continued.
    Natural,
    /// Tangent continuous.
    Tangent,
    /// Curvature continuous.
    Curvature,
}

/// How a blend meets a curve's end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    /// In position.
    Position,
    /// Along the tangent.
    Tangency,
    /// In curvature.
    Curvature,
}

impl Body {
    /// A surface bounded by three or four curves meeting end to end (Rhino's EdgeSrf), or more
    /// through an n-sided fill.
    pub fn from_edges(curves: &[Curve]) -> Result<Self, KernelError> {
        let made = solidcore_ops::surface::boundary(&records(curves)?)
            .map_err(|e| failed("making a surface from edges", e))?;
        Self::from_record(&made)
    }

    /// A surface through two crossing families of curves (Rhino's NetworkSrf, a Gordon
    /// surface), and how far it strays from them.
    pub fn from_network(us: &[Curve], vs: &[Curve]) -> Result<(Self, f64), KernelError> {
        let (made, off) = solidcore_ops::network::gordon(&records(us)?, &records(vs)?)
            .map_err(|e| failed("making a network surface", e))?;
        Ok((Self::from_record(&made)?, off))
    }

    /// A surface filling a closed chain of curves (Rhino's Patch), and how far it strays.
    pub fn patched(curves: &[Curve]) -> Result<(Self, f64), KernelError> {
        let (made, off) = solidcore_ops::surface::n_sided(&records(curves)?)
            .map_err(|e| failed("patching", e))?;
        Ok((Self::from_record(&made)?, off))
    }

    /// The ruled surface between two curves, straight lines joining the same fraction of each.
    pub fn ruled(a: &Curve, b: &Curve, reversed: bool) -> Result<Self, KernelError> {
        let made =
            solidcore_ops::surface::ruled(&to_record_curve(a)?, &to_record_curve(b)?, reversed)
                .map_err(|e| failed("making a ruled surface", e))?;
        Self::from_record(&made)
    }

    /// The surface extended past its edge `edge` by `distance` (Rhino's ExtendSrf).
    pub fn extended_at(&self, edge: usize, distance: f64, how: Carry) -> Result<Self, KernelError> {
        use solidcore_ops::extend::Continuation;
        // Smooth, on a plain one-face surface: Rhino's own continuation (#751).
        if how == Carry::Natural
            && let Some(longer) = self.smoothly_extended(edge, distance)?
        {
            return Ok(longer);
        }
        let (body, order) = self.engine_with_order()?;
        let how = match how {
            Carry::Natural => Continuation::Natural,
            Carry::Tangent => Continuation::Tangent,
            Carry::Curvature => Continuation::Curvature,
        };
        let made = solidcore_ops::extend::extend_sheet(&body, &order, edge, distance, how)
            .map_err(|e| failed("extending the surface", e))?;
        Self::made(&made)
    }

    /// The faces the edge `edge` borders.
    pub fn faces_of_edge(&self, edge: usize) -> Result<Vec<usize>, KernelError> {
        let record = self.record()?;
        let edge = record
            .edges
            .get(edge)
            .ok_or_else(|| KernelError(format!("the body has no edge {edge}")))?;
        Ok(edge.uses.iter().map(|used| used.face as usize).collect())
    }

    /// The trim the edge `edge` lies on taken away (Rhino's Untrim): a hole filled, or, for an
    /// edge of a face's outer boundary, the face back to its whole surface.
    pub fn untrimmed_at(&self, edge: usize) -> Result<Self, KernelError> {
        use solidcore_ops::untrim::{Holes, untrim_face};
        let record = self.record()?;
        let used = record
            .edges
            .get(edge)
            .and_then(|e| e.uses.first().copied())
            .ok_or_else(|| KernelError(format!("the body has no edge {edge}")))?;
        let outer = used.r#loop == 0;
        // A plane with no holes goes back to its own rectangle, as Rhino's planes (NURBS) do:
        // a disc split out of a 10 × 10 plane untrims to the whole plane (#734). The engine puts
        // an analytic surface back on its outer loop's box instead.
        let face = &record.faces[used.face as usize];
        if outer
            && face.nurbs.is_none()
            && face.loops.len() == 1
            && matches!(face.surface, solidcore_record::brep::Surface::Plane { .. })
        {
            return crate::NurbsSurface::of_face(&record, used.face as usize)?.to_body();
        }
        let (body, order) = self.engine_with_order()?;
        let along = [edge];
        let holes = if outer {
            Holes::Along(&[])
        } else {
            Holes::Along(&along)
        };
        let made = untrim_face(&body, &order, used.face as usize, holes, outer, false)
            .map_err(|e| failed("untrimming", e))?;
        Self::made(&made)
    }
    /// The face `face` with its holes filled and, with `outer`, its outer trim dropped back to
    /// its surface's own edges (Rhino's Untrim).
    pub fn untrimmed(&self, face: usize, outer: bool) -> Result<Self, KernelError> {
        use solidcore_ops::untrim::{Holes, untrim_face};
        let (body, order) = self.engine_with_order()?;
        let made = untrim_face(&body, &order, face, Holes::All, outer, false)
            .map_err(|e| failed("untrimming", e))?;
        Self::made(&made)
    }

    /// The face `face` cut by curves lying on it (Rhino's Split with curves).
    pub fn split_by_curves(&self, face: usize, curves: &[Curve]) -> Result<Self, KernelError> {
        let (body, order) = self.engine_with_order()?;
        let (made, _) = solidcore_ops::trim::split_face_by_curves(
            &body,
            &order,
            face,
            &sweep_records(curves)?,
            crate::SEW_TOLERANCE,
        )
        .map_err(|e| failed("splitting the surface", e))?;
        Self::made(&made)
    }

    /// The faces numbered `faces` taken away.
    pub fn without_faces(&self, faces: &[usize]) -> Result<Self, KernelError> {
        let (body, order) = self.engine_with_order()?;
        let made = solidcore_ops::trim::remove_faces(&body, &order, faces)
            .map_err(|e| failed("removing faces", e))?;
        Self::made(&made)
    }

    /// Where the plane through `at` with normal `normal` cuts the body, as curves (Rhino's
    /// Section and Contour).
    pub fn section(&self, at: Point, normal: Point) -> Result<Vec<Curve>, KernelError> {
        if self.wholly_beside(at, normal)? {
            return Ok(Vec::new());
        }
        // Flat solids are cut face by face here, which the engine does slowly on big models.
        if let Some(pieces) = self.section_flat(at, normal)? {
            return crate::join_all(&pieces);
        }
        self.section_by_engine(at, normal)
    }

    /// The section made by the engine face by face, for any solid. Used by [`Body::section`]
    /// when the solid is not flat-sided, and by the comparison tests.
    #[doc(hidden)]
    pub fn section_by_engine(&self, at: Point, normal: Point) -> Result<Vec<Curve>, KernelError> {
        let (body, order) = self.engine_with_order()?;
        let mut pieces = Vec::new();
        for face in 0..order.faces.len() {
            match solidcore_ops::sweep::face_section(
                &body,
                &order,
                face,
                at,
                normal,
                crate::SEW_TOLERANCE,
            ) {
                Ok(found) => pieces.extend(from_sweep(found)?),
                Err(solidcore_ops::Error::Empty) => {}
                Err(e) => return Err(failed("sectioning", e)),
            }
        }
        crate::join_all(&pieces)
    }

    /// Whether the body's box lies wholly on one side of the plane through `at` square to
    /// `normal`, clear of it by more than the sewing tolerance, so the plane cannot meet the body
    /// and asking the engine can be skipped (#317).
    pub fn wholly_beside(&self, at: Point, normal: Point) -> Result<bool, KernelError> {
        Ok(self.side_of_plane(at, normal)?.is_some())
    }

    /// Which side of the plane through `at` square to `normal` the body's box lies wholly on,
    /// clear of it by more than the sewing tolerance: `Some(true)` the side `normal` points to,
    /// `Some(false)` the other, `None` when the box reaches the plane.
    pub fn side_of_plane(&self, at: Point, normal: Point) -> Result<Option<bool>, KernelError> {
        let (low, high) = self.bounds()?;
        let length = (0..3).map(|i| normal[i] * normal[i]).sum::<f64>().sqrt();
        if length.is_nan()
            || length <= 0.0
            || !(0..3).all(|i| low[i].is_finite() && high[i].is_finite())
        {
            return Ok(None);
        }
        let mut lowest = f64::INFINITY;
        let mut highest = f64::NEG_INFINITY;
        for corner in 0..8 {
            let p: Point = std::array::from_fn(|i| {
                if corner >> i & 1 == 0 {
                    low[i]
                } else {
                    high[i]
                }
            });
            let along = (0..3).map(|i| normal[i] * (p[i] - at[i])).sum::<f64>() / length;
            lowest = lowest.min(along);
            highest = highest.max(along);
        }
        let clear = crate::SEW_TOLERANCE;
        Ok(if lowest > clear {
            Some(true)
        } else if highest < -clear {
            Some(false)
        } else {
            None
        })
    }

    /// Curves projected along `direction` onto the body's faces (Rhino's Project).
    pub fn projected(&self, curves: &[Curve], direction: Point) -> Result<Vec<Curve>, KernelError> {
        let (body, order) = self.engine_with_order()?;
        let curves = sweep_records(curves)?;
        let mut out = Vec::new();
        for face in 0..order.faces.len() {
            match solidcore_ops::sweep::project_curves(
                &body,
                &order,
                face,
                &curves,
                direction,
                crate::SEW_TOLERANCE,
            ) {
                Ok(found) => out.extend(from_sweep(found)?),
                Err(solidcore_ops::Error::Empty) => {}
                Err(e) => return Err(failed("projecting", e)),
            }
        }
        crate::join_all(&out)
    }

    /// Where two bodies meet, as curves (Rhino's Intersect): the edges imprinting one on the
    /// other adds.
    pub fn intersections(&self, other: &Body) -> Result<Vec<Curve>, KernelError> {
        let found = self.new_edges_after(other, true)?;
        if !found.is_empty() {
            return crate::join_all(&found);
        }
        crate::join_all(&self.new_edges_after(other, false)?)
    }

    /// The edges this body gains where `other` cuts it: by imprinting, or (for open sheets) by
    /// splitting its faces with the other's surfaces, planes widened past their edges.
    pub(crate) fn new_edges_after(
        &self,
        other: &Body,
        imprint: bool,
    ) -> Result<Vec<Curve>, KernelError> {
        let old: Vec<Curve> = (0..self.record()?.edges.len())
            .map(|edge| self.edge_curve(edge))
            .collect::<Result<_, _>>()?;
        let imprinted = if imprint {
            solidcore_ops::boolean::imprint(self.engine_body()?, other.engine_body()?)
                .ok()
                .filter(|(_, changed)| *changed)
                .map(|(body, _)| body)
        } else {
            None
        };
        if imprint && imprinted.is_none() {
            return Ok(Vec::new());
        }
        let after = match imprinted {
            Some(body) => Self::made(&body)?,
            // Open sheets: split this body's faces with the other's surfaces instead.
            None => {
                let (body, order) = self.engine_with_order()?;
                let other_record = other.record()?;
                let tools: Vec<solidcore_ops::split::Tool> = other_record
                    .faces
                    .iter()
                    .enumerate()
                    .map(|(index, face)| {
                        // A spline surface carried on past its sides, so a cut reaching its edge
                        // is decided.
                        if !matches!(face.surface, solidcore_record::brep::Surface::Plane { .. })
                            && let Ok(surface) = crate::NurbsSurface::of_face(&other_record, index)
                        {
                            let [[u0, u1], [v0, v1]] = surface.domain();
                            let grown = surface.extended(0.5 * (u1 - u0).max(v1 - v0));
                            return solidcore_ops::split::Tool {
                                surface: grown.as_record(),
                                domain: grown.domain(),
                            };
                        }
                        let mut domain = face.domain;
                        if matches!(face.surface, solidcore_record::brep::Surface::Plane { .. }) {
                            let reach = 10.0
                                * (domain[0][1] - domain[0][0])
                                    .abs()
                                    .max((domain[1][1] - domain[1][0]).abs())
                                    .max(1.0);
                            domain = [
                                [domain[0][0] - reach, domain[0][1] + reach],
                                [domain[1][0] - reach, domain[1][1] + reach],
                            ];
                        }
                        solidcore_ops::split::Tool {
                            surface: face.surface.clone(),
                            domain,
                        }
                    })
                    .collect();
                let faces: Vec<usize> = (0..order.faces.len()).collect();
                match solidcore_ops::split::split_faces(&body, &order, &faces, &tools)
                    .map_err(|e| failed("intersecting", e))?
                {
                    Some((split, _)) => Self::made(&split)?,
                    None => return Ok(Vec::new()),
                }
            }
        };
        // The new edges: those of the imprinted body not lying on one of its old edges.
        let record = after.record()?;
        let mut found = Vec::new();
        for index in 0..record.edges.len() {
            let curve = after.edge_curve(index)?;
            let mid = crate::Spline::of(&curve).ok().map(|s| {
                let (a, b) = s.domain();
                s.point((a + b) / 2.0)
            });
            let on_old = |p: Point| {
                old.iter()
                    .any(|edge| edge.closest_point(p).is_ok_and(|q| crate::gap(p, q) < 1e-6))
            };
            if let Some(mid) = mid
                && !on_old(mid)
            {
                found.push(curve);
            }
        }
        Ok(found)
    }

    /// The surface turned over, each face's normal the other way (Rhino's Flip on surfaces,
    /// #768). A closed solid can't be: turned over it would be inside out.
    pub fn turned_over(&self) -> Result<Self, KernelError> {
        let (record, _) = solidcore_ops::surface::reverse_sheet(&self.record()?)
            .map_err(|e| failed("turning the surface over", e))?;
        Self::from_record(&record)
    }

    /// The faces numbered `faces` moved along their normals by `distance`, the solid around
    /// them following (Rhino's MoveFace and PushPull, for faces pushed straight).
    pub fn faces_offset(&self, faces: &[usize], distance: f64) -> Result<Self, KernelError> {
        let (body, order) = self.engine_with_order()?;
        solidcore_ops::offset_faces(&body, &order, faces, distance)
            .map_err(|e| failed("moving faces", e))?;
        Self::made(&body)
    }

    /// The body under any affine map: rows are the images of x, y and z, then the move
    /// (Rhino's Shear and the like). A map that only moves, turns, scales evenly or mirrors, as
    /// most block instances do, gives a copy sharing the faces as made, with nothing remade.
    pub fn transformed(&self, map: [[f64; 4]; 4]) -> Result<Self, KernelError> {
        if !map.iter().flatten().all(|v| v.is_finite()) {
            return Err(KernelError(
                "the transform has a value that is not a finite number".to_owned(),
            ));
        }
        if let Some(copy) = self.placed_by(&map) {
            return Ok(copy);
        }
        let body = self.engine_body()?;
        body.transform(&map)
            .map_err(|e| failed("transforming", e))?;
        Self::made(&body)
    }

    /// The control net of a one-face, untrimmed surface: rows along u, columns along v.
    pub fn control_net(&self) -> Result<(usize, usize, Vec<Point>), KernelError> {
        let net = solidcore_ops::surface_cvs::control_net(&self.record()?)
            .map_err(|e| failed("reading the control net", e))?;
        Ok((net.rows, net.cols, net.points))
    }

    /// The surface with control points moved: `(row, column)` to a new place.
    pub fn with_net_moved(&self, moves: &[((usize, usize), Point)]) -> Result<Self, KernelError> {
        let made = solidcore_ops::surface_cvs::move_cvs(&self.record()?, moves)
            .map_err(|e| failed("moving control points", e))?;
        Self::from_record(&made)
    }
}

impl Curve {
    /// The blend between an end of this curve and an end of `other` (Rhino's BlendCrv), each met
    /// as asked; `shape` is how far the blend's first inner points sit along each end's tangent,
    /// as a share of the chord.
    pub fn blended_with(
        &self,
        at_end: bool,
        contact: Contact,
        other: &Curve,
        other_at_end: bool,
        other_contact: Contact,
        shape: f64,
    ) -> Result<Curve, KernelError> {
        use solidcore_ops::curve::{Contact as C, End, blend_curve};
        let contact_of = |c: Contact| match c {
            Contact::Position => C::G0,
            Contact::Tangency => C::G1,
            Contact::Curvature => C::G2,
        };
        let end_of = |e: bool| if e { End::End } else { End::Start };
        let made = blend_curve(
            &to_record_spline(self)?,
            end_of(at_end),
            contact_of(contact),
            shape,
            &to_record_spline(other)?,
            end_of(other_at_end),
            contact_of(other_contact),
            shape,
        )
        .map_err(|e| failed("blending", e))?;
        from_record_curve(&made, None)
    }

    /// The curve under any affine map: rows are the images of x, y and z, then the move. Exact,
    /// on its NURBS control points.
    pub fn mapped_affine(&self, map: [[f64; 4]; 4]) -> Result<Curve, KernelError> {
        if !map.iter().flatten().all(|v| v.is_finite()) {
            return Err(KernelError(
                "the transform has a value that is not a finite number".to_owned(),
            ));
        }
        let apply = |p: Point| -> Point {
            std::array::from_fn(|j| {
                p[0] * map[0][j] + p[1] * map[1][j] + p[2] * map[2][j] + map[3][j]
            })
        };
        if let Curve::Point { at } = self {
            return Ok(Curve::Point { at: apply(*at) });
        }
        let mut spline = crate::Spline::of(self)?;
        for q in &mut spline.points {
            let w = q[3];
            let p = apply([q[0] / w, q[1] / w, q[2] / w]);
            *q = [p[0] * w, p[1] * w, p[2] * w, w];
        }
        spline.to_curve()
    }
    /// The curve under an affine map, keeping its kind as Rhino does (`curva3d/curva#1188`): lines
    /// and polylines under any affine map, circles and arcs under a similarity (a move, a turn, a
    /// mirror or a uniform scale), and a joined curve part by part. Anything else gives what
    /// `mapped_affine` gives, and so does a line, a polyline segment or a radius that the map
    /// would collapse to nothing.
    pub fn mapped_affine_keeping_kind(&self, map: [[f64; 4]; 4]) -> Result<Curve, KernelError> {
        if !map.iter().flatten().all(|v| v.is_finite()) {
            return self.mapped_affine(map); // which reports the bad number
        }
        if let Self::Compound { segments } = self {
            let segments = segments
                .iter()
                .map(|part| part.mapped_affine_keeping_kind(map))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Self::Compound { segments });
        }
        let kept = match self {
            Self::Line { start, end } => {
                let (a, b) = (affine_point(map, *start), affine_point(map, *end));
                (!collapses(gap(*start, *end), gap(a, b)))
                    .then_some(Self::Line { start: a, end: b })
            }
            Self::Polyline { points, closed } => {
                let mapped: Vec<Point> = points.iter().map(|p| affine_point(map, *p)).collect();
                let n = points.len();
                let mut joins: Vec<(usize, usize)> = (1..n).map(|i| (i - 1, i)).collect();
                if *closed && n > 1 {
                    joins.push((n - 1, 0));
                }
                let intact = joins.iter().all(|&(i, j)| {
                    !collapses(gap(points[i], points[j]), gap(mapped[i], mapped[j]))
                });
                intact.then_some(Self::Polyline {
                    points: mapped,
                    closed: *closed,
                })
            }
            Self::Circle {
                centre,
                radius,
                x,
                y,
            } => similarity_scale(map).map(|s| Self::Circle {
                centre: affine_point(map, *centre),
                radius: radius * s,
                x: affine_direction(map, *x).map(|c| c / s),
                y: affine_direction(map, *y).map(|c| c / s),
            }),
            Self::Arc {
                centre,
                radius,
                x,
                y,
                sweep,
            } => similarity_scale(map).map(|s| Self::Arc {
                centre: affine_point(map, *centre),
                radius: radius * s,
                x: affine_direction(map, *x).map(|c| c / s),
                y: affine_direction(map, *y).map(|c| c / s),
                sweep: *sweep,
            }),
            _ => None,
        };
        match kept {
            Some(curve) => Ok(curve),
            None => self.mapped_affine(map),
        }
    }

    /// The curve at degree `degree` through the engine: raised exactly, or lowered when it stays
    /// within `tolerance` (then with how far it moved).
    pub fn with_degree(
        &self,
        degree: usize,
        tolerance: f64,
    ) -> Result<(Curve, Option<f64>), KernelError> {
        let (made, off) =
            solidcore_ops::curve_knots::set_degree(&to_record_spline(self)?, degree, tolerance)
                .map_err(|e| failed("changing the degree", e))?;
        Ok((from_record_curve(&made, None)?, off))
    }
    /// The curve carried on by `length` at its start or end (Rhino's Extend, by length): as its
    /// own shape (`Natural`) or straight along its end tangent (`Tangent`).
    pub fn extended_by(
        &self,
        at_start: bool,
        length: f64,
        how: Carry,
    ) -> Result<Curve, KernelError> {
        use solidcore_ops::curve::{CurveEndAt, CurveExtension, extend_curve};
        let at = if at_start {
            CurveEndAt::Start
        } else {
            CurveEndAt::End
        };
        let how = match how {
            Carry::Natural | Carry::Curvature => CurveExtension::Natural,
            Carry::Tangent => CurveExtension::Linear,
        };
        let made = extend_curve(&to_record_spline(self)?, at, length, how)
            .map_err(|e| failed("extending the curve", e))?;
        from_record_curve(&made, None)
    }

    /// The curvature comb: at `teeth` even steps, each point and its curvature vector (towards
    /// the centre of curvature, as long as the curvature).
    pub fn curvature_comb(&self, teeth: usize) -> Result<Vec<(Point, Point)>, KernelError> {
        let record = to_record_spline(self)?;
        let (a, b) = crate::Spline::of(self)?.domain();
        let interval = [a, b];
        let teeth = teeth.clamp(2, 2000);
        let comb = solidcore_ops::curve::curve_comb(&record, interval, teeth)
            .map_err(|e| failed("finding the curvature", e))?;
        Ok(comb.into_iter().map(|t| (t.at, t.curvature)).collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Body, Carry, Contact, Curve, gap};

    fn line(a: [f64; 3], b: [f64; 3]) -> Curve {
        Curve::line(a, b).unwrap()
    }

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1.0)
    }

    fn square_edges(size: f64) -> Vec<Curve> {
        vec![
            line([0.0; 3], [size, 0.0, 0.0]),
            line([size, 0.0, 0.0], [size, size, 0.0]),
            line([size, size, 0.0], [0.0, size, 0.0]),
            line([0.0, size, 0.0], [0.0; 3]),
        ]
    }

    #[test]
    fn surfaces_from_edges_network_patch_and_ruled() {
        let edge = Body::from_edges(&square_edges(3.0)).unwrap();
        assert!(
            close(edge.area().unwrap(), 9.0, 1e-6),
            "{}",
            edge.area().unwrap()
        );
        let ruled = Body::ruled(
            &line([0.0; 3], [4.0, 0.0, 0.0]),
            &line([0.0, 2.0, 0.0], [4.0, 2.0, 0.0]),
            false,
        )
        .unwrap();
        assert!(close(ruled.area().unwrap(), 8.0, 1e-6));
        let (patch, _) = Body::patched(&square_edges(2.0)).unwrap();
        assert!(
            close(patch.area().unwrap(), 4.0, 1e-3),
            "{}",
            patch.area().unwrap()
        );
        let wave = |y: f64| {
            Curve::control_point(vec![[0.0, y, 0.0], [2.0, y, 1.0], [4.0, y, 0.0]], 2, false)
                .unwrap()
        };
        let straight = |x: f64| {
            let z = if (x - 2.0).abs() < 1e-9 { 0.5 } else { 0.0 };
            Curve::control_point(vec![[x, 0.0, z], [x, 1.5, z], [x, 3.0, z]], 2, false).unwrap()
        };
        let (network, off) = Body::from_network(
            &[wave(0.0), wave(3.0)],
            &[straight(0.0), straight(2.0), straight(4.0)],
        )
        .unwrap();
        assert!(off < 1e-3, "{off}");
        assert!(network.area().unwrap() > 12.0);
    }

    #[test]
    fn extend_untrim_and_split_a_surface() {
        let plane = Body::from_edges(&square_edges(4.0)).unwrap();
        let mesh = plane.mesh().unwrap();
        let longer = plane
            .extended_at(mesh.edge_ids[0], 2.0, Carry::Natural)
            .unwrap();
        assert!(
            close(longer.area().unwrap(), 24.0, 1e-6),
            "{}",
            longer.area().unwrap()
        );
        let holed = Body::planar(&[
            Curve::polyline(
                vec![[0.0; 3], [4.0, 0.0, 0.0], [4.0, 4.0, 0.0], [0.0, 4.0, 0.0]],
                true,
            )
            .unwrap(),
            Curve::circle([2.0, 2.0, 0.0], 1.0).unwrap(),
        ])
        .unwrap();
        assert!(holed.area().unwrap() < 16.0 - 3.0);
        let filled = holed.untrimmed(0, false).unwrap();
        assert!(
            close(filled.area().unwrap(), 16.0, 1e-6),
            "{}",
            filled.area().unwrap()
        );
        let halves = plane
            .split_by_curves(0, &[line([2.0, -1.0, 0.0], [2.0, 5.0, 0.0])])
            .unwrap();
        assert_eq!(halves.face_count().unwrap(), 2);
    }

    #[test]
    fn sections_projections_and_intersections() {
        let cube = Body::cuboid([0.0; 3], [2.0, 3.0, 4.0]).unwrap();
        let cut = cube.section([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]).unwrap();
        assert_eq!(cut.len(), 1);
        assert!(
            close(cut[0].length().unwrap(), 10.0, 1e-6),
            "{}",
            cut[0].length().unwrap()
        );
        let floor = Body::from_edges(&square_edges(5.0)).unwrap();
        let shadow = floor
            .projected(&[line([1.0, 1.0, 3.0], [4.0, 1.0, 3.0])], [0.0, 0.0, -1.0])
            .unwrap();
        assert!(close(shadow[0].length().unwrap(), 3.0, 1e-6));
        let other = Body::cuboid([1.0, 1.0, 1.0], [2.0, 3.0, 4.0]).unwrap();
        let meet = cube.intersections(&other).unwrap();
        assert!(!meet.is_empty());
    }

    #[test]
    fn faces_move_and_shear_keeps_volume() {
        let cube = Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let top = (0..6)
            .find(|face| {
                cube.mesh()
                    .unwrap()
                    .triangle_faces
                    .iter()
                    .zip(cube.mesh().unwrap().triangles.iter())
                    .any(|(f, t)| {
                        *f == *face
                            && t.iter().all(|i| {
                                (cube.mesh().unwrap().positions[*i as usize][2] - 1.0).abs() < 1e-9
                            })
                    })
            })
            .unwrap();
        let taller = cube.faces_offset(&[top], 0.5).unwrap();
        assert!(
            close(taller.volume().unwrap(), 1.5, 1e-6),
            "{}",
            taller.volume().unwrap()
        );
        let sheared = cube
            .transformed([
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.7, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ])
            .unwrap();
        assert!(close(sheared.volume().unwrap(), 1.0, 1e-6));
    }

    #[test]
    fn curve_blends_extensions_and_combs() {
        let a = line([0.0; 3], [5.0, 0.0, 0.0]);
        let b = line([10.0, 3.0, 0.0], [15.0, 3.0, 0.0]);
        let blend = a
            .blended_with(true, Contact::Curvature, &b, false, Contact::Curvature, 0.3)
            .unwrap();
        let points = blend.sample().unwrap();
        assert!(
            gap(points[0], [5.0, 0.0, 0.0]) < 1e-9
                && gap(*points.last().unwrap(), [10.0, 3.0, 0.0]) < 1e-9
        );
        let wave = Curve::control_point(vec![[0.0; 3], [2.0, 2.0, 0.0], [4.0, 0.0, 0.0]], 2, false)
            .unwrap();
        let longer = wave.extended_by(false, 1.0, Carry::Tangent).unwrap();
        assert!(longer.length().unwrap() > wave.length().unwrap() + 0.99);
        let circle = Curve::circle([0.0; 3], 5.0).unwrap();
        for (_, k) in circle.curvature_comb(12).unwrap() {
            assert!(close(
                (k[0] * k[0] + k[1] * k[1] + k[2] * k[2]).sqrt(),
                0.2,
                1e-6
            ));
        }
    }

    #[test]
    fn a_plane_clear_of_a_solid_meets_it_nowhere() {
        let cube = Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap();
        let up = [0.0, 0.0, 1.0];
        // Above, below, and touching the top: only the last reaches it.
        assert_eq!(
            cube.side_of_plane([0.0, 0.0, 12.0], up).unwrap(),
            Some(false)
        );
        assert_eq!(
            cube.side_of_plane([0.0, 0.0, -2.0], up).unwrap(),
            Some(true)
        );
        assert_eq!(cube.side_of_plane([0.0, 0.0, 10.0], up).unwrap(), None);
        // A tilted plane past one corner, and one through the box.
        let tilted = [1.0, 1.0, 1.0];
        assert_eq!(
            cube.side_of_plane([11.0, 11.0, 11.0], tilted).unwrap(),
            Some(false)
        );
        assert_eq!(cube.side_of_plane([5.0, 5.0, 5.0], tilted).unwrap(), None);
        // A section by a plane clear of it is empty, by one through it is not.
        assert!(cube.section([0.0, 0.0, 12.0], up).unwrap().is_empty());
        assert!(!cube.section([0.0, 0.0, 5.0], up).unwrap().is_empty());
    }

    /// #193: a cylinder of radius 180 and height 3000, cut at z = 1200. Made at the origin it must
    /// cut to its circle; moved by (-1800, -1800, -300) it must still do so, about its moved axis.
    /// Engine: the solidcore pinned on `main`. It must be run again on the engine of #1432
    /// (solidcore a087a7da2) once that lands, since the cut depends on the engine.
    #[test]
    fn a_cut_of_a_moved_cylinder_of_radius_180_lies_on_its_moved_circle_193() {
        let base = crate::Curve::circle([0.0; 3], 180.0).unwrap();
        let made =
            Body::extruded(std::slice::from_ref(&base), [0.0, 0.0, 1.0], 3000.0, true).unwrap();
        let at_origin = made.section([0.0, 0.0, 1200.0], [0.0, 0.0, 1.0]).unwrap();
        assert_eq!(at_origin.len(), 1);
        for p in at_origin[0].sample().unwrap() {
            let off = (p[0] * p[0] + p[1] * p[1]).sqrt();
            assert!(
                (off - 180.0).abs() < 1e-3,
                "at origin: {p:?} is {off} from the axis"
            );
        }
        let moved = made.translated([-1800.0, -1800.0, -300.0]);
        let cut = moved.section([0.0, 0.0, 1200.0], [0.0, 0.0, 1.0]).unwrap();
        assert_eq!(cut.len(), 1);
        for p in cut[0].sample().unwrap() {
            let off = ((p[0] + 1800.0).powi(2) + (p[1] + 1800.0).powi(2)).sqrt();
            assert!(
                (off - 180.0).abs() < 1e-3,
                "moved: {p:?} is {off} from the axis"
            );
        }
    }

    #[test]
    fn a_cut_through_a_cylinder_lies_on_its_circle_near_and_far_from_the_origin() {
        for centre in [
            [0.0, 0.0, 0.0],
            [-5136.0, -4000.0, 0.0],
            [5.0e8, 5.0e8, 0.0],
        ] {
            // Made at the origin and moved, as far models are.
            let base = crate::Curve::circle([0.0; 3], 5.0).unwrap();
            let cylinder = Body::extruded(&[base], [0.0, 0.0, 1.0], 12.0, true)
                .unwrap()
                .translated(centre);
            let cut = cylinder.section([0.0, 0.0, 3.0], [0.0, 0.0, 1.0]).unwrap();
            assert_eq!(cut.len(), 1);
            for p in cut[0].sample().unwrap() {
                let off = ((p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2)).sqrt();
                assert!(
                    (off - 5.0).abs() < 1e-6,
                    "{centre:?}: {p:?} is {off} from the axis"
                );
                assert!((p[2] - 3.0).abs() < 1e-9);
            }
        }
    }
}
