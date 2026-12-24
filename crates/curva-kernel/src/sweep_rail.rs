//! Sweeping along one rail as Rhino's Sweep1 does (#665, #666, measured by the testing stream):
//! one surface along the whole rail through every cross section, blending from one to the next,
//! and a rail with corners swept piece by piece, the pieces meeting in mitres.

use crate::{Body, Curve, KernelError, Point, Similarity, Spline, cross, dot, gap, sub, unit};

fn bad(why: &str) -> KernelError {
    KernelError(why.to_owned())
}

fn plus(p: Point, d: Point, by: f64) -> Point {
    std::array::from_fn(|i| p[i] + d[i] * by)
}

/// How many places along the rail a blended sweep is skinned through, besides the sections.
const STATIONS: usize = 24;

/// How many places along the rail its turning frames are worked out at.
const FRAMES: usize = 256;

/// A place along the rail and the frame there: the tangent and two directions across it.
#[derive(Clone, Copy)]
struct Frame {
    at: Point,
    axes: [Point; 3],
}

/// How the shape passes from one cross section to the next along the rail.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Blending {
    /// Slow by each section and quickest halfway (3s² − 2s³): Rhino's Sweep1 at its default
    /// (and Sweep2, measured #667).
    Smooth,
    /// Straight from one section to the next, as Rhino's Sweep1 with `GlobalShapeBlending=Yes`.
    Global,
}

/// How the frames that carry a cross section along the rail are turned, as Rhino's `FrameStyle`
/// offers them (`docs.mcneel.com/rhino/8/help/en-us/commands/sweep1.htm`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FrameStyle {
    /// The cross section rotates to keep its angle to the rail: frames that turn as little as
    /// they can (rotation-minimising). Rhino's default.
    Freeform,
    /// Frames built from a fixed direction, so the cross section keeps its angle to that
    /// direction rather than to the rail. `None` takes Rhino's default direction: the plane's
    /// normal when the rail is flat, else world Z.
    Roadlike(Option<Point>),
}

/// Frames along `rail` in `style`, at `FRAMES + 1` even steps of its parameter, with those
/// parameters.
fn frames(rail: &Spline, style: FrameStyle) -> Result<Vec<(f64, Frame)>, KernelError> {
    match style {
        FrameStyle::Freeform => freeform_frames(rail),
        FrameStyle::Roadlike(axis) => roadlike_frames(rail, axis),
    }
}

/// Frames along `rail` that turn as little as they can (rotation-minimising, by double
/// reflection).
fn freeform_frames(rail: &Spline) -> Result<Vec<(f64, Frame)>, KernelError> {
    let (start, end) = rail.domain();
    let tangent = |u: f64| unit(rail.derivative(u)).ok_or_else(|| bad("the rail stops turning"));
    let t0 = tangent(start)?;
    let pick = if t0[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let n0 = unit(cross(t0, pick)).ok_or_else(|| bad("the rail has no direction"))?;
    let mut out = vec![(
        start,
        Frame {
            at: rail.point(start),
            axes: [t0, n0, cross(t0, n0)],
        },
    )];
    for k in 1..=FRAMES {
        let u = start + (end - start) * k as f64 / FRAMES as f64;
        let (_, previous) = out[k - 1];
        let (x0, [t0, n0, _]) = (previous.at, previous.axes);
        let (x1, t1) = (rail.point(u), tangent(u)?);
        // Reflect across the plane halfway between the two places, then across the plane
        // halfway between the reflected tangent and the new one.
        let v1 = sub(x1, x0);
        let c1 = dot(v1, v1);
        let (n_l, t_l) = if c1 > 1e-24 {
            (
                plus(n0, v1, -2.0 * dot(v1, n0) / c1),
                plus(t0, v1, -2.0 * dot(v1, t0) / c1),
            )
        } else {
            (n0, t0)
        };
        let v2 = sub(t1, t_l);
        let c2 = dot(v2, v2);
        let n1 = if c2 > 1e-24 {
            plus(n_l, v2, -2.0 * dot(v2, n_l) / c2)
        } else {
            n_l
        };
        let n1 = unit(sub(n1, t1.map(|v| v * dot(n1, t1)))).unwrap_or(n_l);
        out.push((
            u,
            Frame {
                at: x1,
                axes: [t1, n1, cross(t1, n1)],
            },
        ));
    }
    Ok(out)
}

/// Frames along `rail` built from a fixed direction, `axis`: frame x across the rail is square
/// to the tangent and to `axis`, so the cross section keeps its angle to `axis` as it travels
/// (Rhino's Roadlike). Where the rail runs along `axis`, the frame keeps the direction across
/// it that it had before, since there is no other.
fn roadlike_frames(rail: &Spline, axis: Option<Point>) -> Result<Vec<(f64, Frame)>, KernelError> {
    let fixed = match axis {
        Some(axis) => unit(axis).ok_or_else(|| bad("the roadlike axis has no length"))?,
        None => default_roadlike_axis(rail),
    };
    let (start, end) = rail.domain();
    let tangent = |u: f64| unit(rail.derivative(u)).ok_or_else(|| bad("the rail stops turning"));
    let mut out: Vec<(f64, Frame)> = Vec::with_capacity(FRAMES + 1);
    for k in 0..=FRAMES {
        let u = start + (end - start) * k as f64 / FRAMES as f64;
        let at = rail.point(u);
        let t = tangent(u)?;
        let across = unit(cross(t, fixed))
            .or_else(|| out.last().map(|(_, f)| f.axes[1]))
            .or_else(|| {
                let pick = if t[0].abs() < 0.9 {
                    [1.0, 0.0, 0.0]
                } else {
                    [0.0, 1.0, 0.0]
                };
                unit(cross(t, pick))
            })
            .ok_or_else(|| bad("the rail has no direction"))?;
        let across = unit(sub(across, t.map(|v| v * dot(across, t)))).unwrap_or(across);
        out.push((
            u,
            Frame {
                at,
                axes: [t, across, cross(t, across)],
            },
        ));
    }
    Ok(out)
}

/// Rhino's default axis for `Roadlike`: square to a flat rail's plane, else world Z.
fn default_roadlike_axis(rail: &Spline) -> Point {
    let (start, end) = rail.domain();
    let points: Vec<Point> = (0..=16)
        .map(|k| rail.point(start + (end - start) * k as f64 / 16.0))
        .collect();
    let origin = points[0];
    let far = |points: &[Point]| -> Option<Point> {
        points
            .iter()
            .map(|p| sub(*p, origin))
            .max_by(|a, b| dot(*a, *a).total_cmp(&dot(*b, *b)))
            .filter(|d| dot(*d, *d) > 1e-24)
    };
    let Some(a) = far(&points) else {
        return [0.0, 0.0, 1.0];
    };
    // The point whose line from the origin leaves `a`'s the farthest.
    let Some(across) = points
        .iter()
        .map(|p| sub(*p, origin))
        .max_by(|u, v| {
            let su = dot(cross(a, *u), cross(a, *u));
            let sv = dot(cross(a, *v), cross(a, *v));
            su.total_cmp(&sv)
        })
        .and_then(|b| unit(cross(a, b)))
    else {
        return [0.0, 0.0, 1.0];
    };
    let size = dot(a, a).sqrt();
    let flat = points
        .iter()
        .all(|p| dot(sub(*p, origin), across).abs() <= 1e-6 * size);
    if flat { across } else { [0.0, 0.0, 1.0] }
}

/// The frame at parameter `u`, from the nearest worked out.
fn frame_at(frames: &[(f64, Frame)], u: f64) -> Frame {
    frames
        .iter()
        .min_by(|a, b| (a.0 - u).abs().total_cmp(&(b.0 - u).abs()))
        .map_or(frames[0].1, |(_, f)| *f)
}

/// `p` in frame `f`'s own coordinates, and back.
fn local(f: &Frame, p: Point) -> Point {
    let d = sub(p, f.at);
    f.axes.map(|axis| dot(d, axis))
}

fn world(f: &Frame, l: Point) -> Point {
    let mut p = f.at;
    for (axis, amount) in f.axes.iter().zip(l) {
        p = plus(p, *axis, amount);
    }
    p
}

/// Where along the rail a section sits: the rail's point nearest the middle of its points.
fn station(rail: &Spline, section: &Curve) -> Result<f64, KernelError> {
    let points = section.divided(32)?;
    let count = points.len() as f64;
    let middle: Point = std::array::from_fn(|i| points.iter().map(|p| p[i]).sum::<f64>() / count);
    Ok(rail.closest(middle))
}

/// Whether the rail is made of straight pieces with corners between them.
fn corners(rail: &Curve) -> Option<Vec<Point>> {
    match rail {
        Curve::Polyline {
            points,
            closed: false,
        } if points.len() >= 3 => Some(points.clone()),
        Curve::Polyline { .. } => None,
        // A degree-1 curve is a polyline through its control points, as Rhino treats it (an
        // imported L, or one rebuilt at degree 1, #666).
        _ => {
            let spline = Spline::of(rail).ok()?;
            let points = spline.control_points();
            let (a, b) = (points.first()?, points.last()?);
            (spline.degree == 1 && points.len() >= 3 && crate::gap(*a, *b) > 1e-9).then_some(points)
        }
    }
}

impl Body {
    /// The sections swept along `rail` as Rhino's Sweep1 makes it: one surface along the whole
    /// rail through every section, each held where it lies and the shape blending from one to
    /// the next; a rail of straight pieces swept piece by piece, meeting in mitres.
    pub fn swept_along(sections: &[Curve], rail: &Curve) -> Result<Self, KernelError> {
        Self::swept_along_styled(sections, rail, false, false, FrameStyle::Freeform)
    }

    /// The sections swept along `rail` as Rhino's Sweep1 with `GlobalShapeBlending=Yes`: the
    /// shape goes straight from one cross section to the next, so two cross sections make an
    /// even taper from the first to the second.
    pub fn swept_along_globally(sections: &[Curve], rail: &Curve) -> Result<Self, KernelError> {
        Self::swept_along_styled(sections, rail, false, true, FrameStyle::Freeform)
    }

    /// The sections swept along `rail` as Rhino's closed Sweep1: the shape continues past the
    /// last section round to the first one's shape at the rail's end, so the surface closes
    /// when the first section lies at the rail's start.
    pub fn swept_along_closed(sections: &[Curve], rail: &Curve) -> Result<Self, KernelError> {
        Self::swept_along_styled(sections, rail, true, false, FrameStyle::Freeform)
    }

    /// Sweep1 with Rhino's `Closed` and `GlobalShapeBlending` options, either or both.
    pub fn swept_along_options(
        sections: &[Curve],
        rail: &Curve,
        closed: bool,
        globally: bool,
    ) -> Result<Self, KernelError> {
        Self::swept_along_styled(sections, rail, closed, globally, FrameStyle::Freeform)
    }

    /// Sweep1 with Rhino's `Closed`, `GlobalShapeBlending` and `FrameStyle` options: `frames`
    /// says how the cross sections are turned as they travel along the rail.
    pub fn swept_along_styled(
        sections: &[Curve],
        rail: &Curve,
        closed: bool,
        globally: bool,
        frames: FrameStyle,
    ) -> Result<Self, KernelError> {
        let blending = if globally {
            Blending::Global
        } else {
            Blending::Smooth
        };
        Self::swept_along_blended(sections, rail, closed, blending, frames)
    }

    /// The sections swept along `rail`, closed or not, the shape between two cross sections
    /// changing by `blending`, the frames turned by `style`.
    fn swept_along_blended(
        sections: &[Curve],
        rail: &Curve,
        closed: bool,
        blending: Blending,
        style: FrameStyle,
    ) -> Result<Self, KernelError> {
        if sections.is_empty() {
            return Err(bad("there is no cross section to sweep"));
        }
        if closed && sections.len() < 2 {
            return Err(bad("a closed sweep needs two cross sections"));
        }
        if let (Some(points), [section]) = (corners(rail), sections) {
            if closed {
                return Err(bad("a closed sweep cannot follow a rail with corners"));
            }
            return mitred(section, &points);
        }
        let spline = Spline::of(rail)?.clamped()?;
        let turned = frames(&spline, style)?;
        let (start, end) = spline.domain();
        let mut placed: Vec<(f64, &Curve)> = sections
            .iter()
            .map(|s| Ok((station(&spline, s)?, s)))
            .collect::<Result<_, KernelError>>()?;
        placed.sort_by(|a, b| a.0.total_cmp(&b.0));
        // With Closed, the shape of the first section is carried along the rail's frames to the
        // rail's end, after the last section.
        let closing = if closed {
            if let Some(&(at, _)) = placed.last()
                && end - at <= 1e-6 * (end - start)
            {
                return Err(bad("a closed sweep needs room past the last cross section"));
            }
            let first_at = station(&spline, &sections[0])?;
            let from = frame_at(&turned, first_at);
            let to = frame_at(&turned, end);
            Some(moved_between(&sections[0], &from, &to)?)
        } else {
            None
        };
        if let Some(closing) = &closing {
            placed.push((end, closing));
        }
        if let [(at, section)] = placed[..] {
            if style != FrameStyle::Freeform {
                // Roadlike: the one section is held where it lies and carried by the roadlike
                // frames, along the whole rail, or only from its start to a section part way
                // along it, as Rhino sweeps one section only that far (#665).
                if at - start > 1e-6 * (end - start)
                    && end - at > 1e-6 * (end - start)
                    && let Some((before, _)) = spline.split(at)
                {
                    let part = [(station(&before, section)?, section)];
                    let part_frames = frames(&before, style)?;
                    return blended(&part, &before, &part_frames, blending);
                }
                return blended(&placed, &spline, &turned, blending);
            }
            // One section part way along: Rhino sweeps it only from the rail's start to where it
            // lies (#665), so the rail is cut there and swept from the section back.
            if at - start > 1e-6 * (end - start)
                && end - at > 1e-6 * (end - start)
                && let Some((before, _)) = spline.split(at)
            {
                let back = before.reversed().to_curve()?;
                return Self::swept(std::slice::from_ref(section), &back, false);
            }
            // At either end: carried to the rail's start along the turning frames, then swept
            // exactly along the whole rail.
            let (from, to) = (frame_at(&turned, at), frame_at(&turned, start));
            let moved = moved_between(section, &from, &to)?;
            return Self::swept(&[moved], rail, false);
        }
        blended(&placed, &spline, &turned, blending)
    }
}

impl Body {
    /// The sections swept along two rails as Rhino's Sweep2 makes it (#667): any number of
    /// sections, anywhere along the rails, each held where it lies and scaled to the gap between
    /// the rails, the shape blending from one to the next.
    pub fn swept_along_rails(
        a: &Curve,
        b: &Curve,
        sections: &[Curve],
    ) -> Result<Self, KernelError> {
        let first = sections
            .first()
            .ok_or_else(|| bad("there is no cross section to sweep"))?;
        let rails = Rails {
            a: Spline::of(a)?.clamped()?,
            b: Spline::of(b)?.clamped()?,
        };
        // A single section at the rails' start is swept by the engine, exactly.
        let (start, end) = ends(first)?;
        if sections.len() == 1 && rails.along(start).min(rails.along(end)) < 1e-6 {
            return Self::swept_two_rails(a, b, first);
        }
        let mut placed = sections
            .iter()
            .map(|s| rails.placed(s))
            .collect::<Result<Vec<_>, _>>()?;
        placed.sort_by(|x, y| x.0.total_cmp(&y.0));
        let splines =
            Spline::compatible(&placed.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>())?;
        // Each section's control points in the rails' frame where it lies, as shares of the gap.
        let shapes = placed
            .iter()
            .zip(&splines)
            .map(|((t, _), s)| {
                let (o, axes, size) = rails.frame(*t)?;
                Ok(s.points
                    .iter()
                    .map(|h| {
                        let d = sub([h[0] / h[3], h[1] / h[3], h[2] / h[3]], o);
                        (axes.map(|axis| dot(d, axis) / size), h[3])
                    })
                    .collect::<Vec<_>>())
            })
            .collect::<Result<Vec<_>, KernelError>>()?;
        let params: Vec<f64> = placed.iter().map(|(t, _)| *t).collect();
        let at = stations((0.0, 1.0), &params);
        let mut rows = Vec::with_capacity(at.len());
        for &t in &at {
            let (before, next, w) = between(&params, t, Blending::Smooth);
            let (o, axes, size) = rails.frame(t)?;
            let row = shapes[before]
                .iter()
                .zip(&shapes[next])
                .map(|((pa, wa), (pb, wb))| {
                    let mut p = o;
                    for (axis, k) in axes.iter().zip(0..3) {
                        p = plus(p, *axis, size * (pa[k] * (1.0 - w) + pb[k] * w));
                    }
                    let weight = wa * (1.0 - w) + wb * w;
                    [p[0] * weight, p[1] * weight, p[2] * weight, weight]
                });
            rows.push(row.collect());
        }
        skinned(&splines[0], &at, &rows)
    }
}

/// A curve's two ends.
fn ends(curve: &Curve) -> Result<(Point, Point), KernelError> {
    let points = curve.divided(1)?;
    Ok((points[0], points[points.len() - 1]))
}

/// The places along the rail a blended sweep is skinned through: even steps over `domain` and
/// every section's own place, `params`.
fn stations(domain: (f64, f64), params: &[f64]) -> Vec<f64> {
    let (start, end) = domain;
    let mut at: Vec<f64> = (0..=STATIONS)
        .map(|k| start + (end - start) * k as f64 / STATIONS as f64)
        .chain(params.iter().copied())
        .collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < 1e-9 * (end - start).max(1.0));
    at
}

/// For a place `t` along the rail, the sections either side (by their sorted places `params`)
/// and how far the shape has gone from one to the other; before the first and after the last,
/// that section alone. Blended smoothly, the shape changes along an S, slow by each section and
/// quickest halfway (3s² − 2s³), as Rhino's Sweep2 does (measured, #667); blended globally it
/// goes straight (`s`), as Rhino's `GlobalShapeBlending=Yes`.
fn between(params: &[f64], t: f64, blending: Blending) -> (usize, usize, f64) {
    let next = params
        .iter()
        .position(|s| *s >= t)
        .unwrap_or(params.len() - 1);
    let before = next.saturating_sub(1);
    let (a, b) = (params[before], params[next]);
    let s = if b - a > 1e-12 {
        ((t - a) / (b - a)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let weight = match blending {
        Blending::Smooth => s * s * (3.0 - 2.0 * s),
        Blending::Global => s,
    };
    (before, next, weight)
}

/// Two rails, taken at the same share of their parameter.
struct Rails {
    a: Spline,
    b: Spline,
}

impl Rails {
    /// How far along the first rail its point nearest `p` is, from 0 to 1.
    fn along(&self, p: Point) -> f64 {
        let (s, e) = self.a.domain();
        (self.a.closest(p) - s) / (e - s).max(1e-12)
    }

    /// A section as a spline running from the first rail to the second, and its place.
    fn placed(&self, section: &Curve) -> Result<(f64, Spline), KernelError> {
        let (start, end) = ends(section)?;
        let near_a = |p: Point| gap(p, self.a.point(self.a.closest(p)));
        let mut spline = Spline::of(section)?.clamped()?;
        let begin = if near_a(end) < near_a(start) {
            spline = spline.reversed();
            end
        } else {
            start
        };
        Ok((self.along(begin), spline))
    }

    /// At share `t` along the rails: the first rail's point, the frame (across to the second
    /// rail, up, along) and the gap between the rails.
    fn frame(&self, t: f64) -> Result<(Point, [Point; 3], f64), KernelError> {
        let u = |r: &Spline| {
            let (s, e) = r.domain();
            s + (e - s) * t
        };
        let (pa, pb) = (self.a.point(u(&self.a)), self.b.point(u(&self.b)));
        let across = sub(pb, pa);
        let size = dot(across, across).sqrt();
        let ex = unit(across).ok_or_else(|| bad("the rails meet"))?;
        let tangent = plus(
            self.a.derivative(u(&self.a)),
            self.b.derivative(u(&self.b)),
            1.0,
        );
        let ez = unit(plus(tangent, ex, -dot(tangent, ex))).ok_or_else(|| bad("the rails meet"))?;
        Ok((pa, [ex, cross(ez, ex), ez], size))
    }
}

/// `section` carried rigidly from frame `from` to frame `to`.
fn moved_between(section: &Curve, from: &Frame, to: &Frame) -> Result<Curve, KernelError> {
    let points = |f: &Frame| [f.at, plus(f.at, f.axes[0], 1.0), plus(f.at, f.axes[1], 1.0)];
    let turn = Similarity::between_frames(from.at, points(from), points(to))
        .ok_or_else(|| bad("the rail's frames are not usable"))?;
    Ok(section.mapped(&turn).translated(sub(to.at, from.at)))
}

/// Several sections, each held where it lies: the shape between two is their blend, carried by
/// the rail's frames, skinned through stations along the whole rail.
fn blended(
    placed: &[(f64, &Curve)],
    rail: &Spline,
    frames: &[(f64, Frame)],
    blending: Blending,
) -> Result<Body, KernelError> {
    let splines = placed
        .iter()
        .map(|(_, s)| Spline::of(s).and_then(Spline::clamped))
        .collect::<Result<Vec<_>, _>>()?;
    let splines = Spline::compatible(&splines)?;
    // Each section's control points in the frame where it lies, with their weights.
    let shapes: Vec<Vec<(Point, f64)>> = placed
        .iter()
        .zip(&splines)
        .map(|((at, _), s)| {
            let f = frame_at(frames, *at);
            s.points
                .iter()
                .map(|h| (local(&f, [h[0] / h[3], h[1] / h[3], h[2] / h[3]]), h[3]))
                .collect()
        })
        .collect();
    let params: Vec<f64> = placed.iter().map(|(u, _)| *u).collect();
    let at = stations(rail.domain(), &params);
    let mut rows: Vec<Vec<[f64; 4]>> = Vec::with_capacity(at.len());
    for &u in &at {
        let (before, next, w) = between(&params, u, blending);
        let f = frame_at(frames, u);
        let points = shapes[before]
            .iter()
            .zip(&shapes[next])
            .map(|((pa, wa), (pb, wb))| {
                let l: Point = std::array::from_fn(|i| pa[i] * (1.0 - w) + pb[i] * w);
                let weight = wa * (1.0 - w) + wb * w;
                let p = world(&f, l);
                [p[0] * weight, p[1] * weight, p[2] * weight, weight]
            })
            .collect();
        rows.push(points);
    }
    skinned(&splines[0], &at, &rows)
}

/// The surface through the stations' control points `rows` (one row per station, at rail parameters
/// `at`): along each section as `like` (degree and knots), and across them a cubic through every
/// station, so it passes exactly through each.
fn skinned(like: &Spline, at: &[f64], rows: &[Vec<[f64; 4]>]) -> Result<Body, KernelError> {
    let n = rows.len();
    let degree = 3.min(n - 1);
    let (first, last) = (at[0], at[n - 1]);
    let t: Vec<f64> = at
        .iter()
        .map(|u| (u - first) / (last - first).max(1e-12))
        .collect();
    // Knots by averaging the stations' parameters, so the system is well placed.
    let mut knots = vec![0.0; degree + 1];
    for j in 1..n - degree {
        knots.push(t[j..j + degree].iter().sum::<f64>() / degree as f64);
    }
    knots.extend(vec![1.0; degree + 1]);
    let basis: Vec<Vec<f64>> = t
        .iter()
        .map(|tk| {
            (0..n)
                .map(|i| crate::interp::basis(&knots, i, degree, *tk))
                .collect()
        })
        .collect();
    let columns = rows[0].len();
    let mut net = vec![vec![[0.0; 3]; n]; columns];
    let mut weights = vec![vec![1.0; n]; columns];
    for i in 0..columns {
        let solved = solve4(basis.clone(), rows.iter().map(|row| row[i]).collect())?;
        for (k, h) in solved.into_iter().enumerate() {
            net[i][k] = [h[0] / h[3], h[1] / h[3], h[2] / h[3]];
            weights[i][k] = h[3];
        }
    }
    crate::NurbsSurface::new(
        [like.degree, degree],
        like.knots.clone(),
        knots,
        &net,
        Some(&weights),
    )?
    .to_body()
}

/// Solves `a · x = b` for four columns at once, by elimination with pivoting.
fn solve4(mut a: Vec<Vec<f64>>, mut b: Vec<[f64; 4]>) -> Result<Vec<[f64; 4]>, KernelError> {
    let n = a.len();
    for column in 0..n {
        let pivot = (column..n)
            .max_by(|x, y| a[*x][column].abs().total_cmp(&a[*y][column].abs()))
            .ok_or_else(|| bad("no stations"))?;
        if a[pivot][column].abs() < 1e-300 {
            return Err(bad("the stations cannot be passed through"));
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        let (lead, lead_b) = (a[column].clone(), b[column]);
        for row in (0..n).filter(|row| *row != column) {
            let factor = a[row][column] / lead[column];
            if factor == 0.0 {
                continue;
            }
            for (value, from) in a[row].iter_mut().zip(&lead).skip(column) {
                *value -= factor * from;
            }
            for (value, from) in b[row].iter_mut().zip(lead_b) {
                *value -= factor * from;
            }
        }
    }
    Ok((0..n).map(|row| b[row].map(|v| v / a[row][row])).collect())
}

/// `section` swept along the straight pieces between `points`, each piece the ruled surface
/// between the section where the mitres at its two ends cut it, the section turning at each
/// corner as the rail does.
fn mitred(section: &Curve, points: &[Point]) -> Result<Body, KernelError> {
    let directions = points
        .windows(2)
        .map(|w| unit(sub(w[1], w[0])).ok_or_else(|| bad("two corners of the rail are the same")))
        .collect::<Result<Vec<_>, _>>()?;
    let n = directions.len();
    // The plane at each corner: square to the rail at its ends, halfway at a corner.
    let mitre = |k: usize| -> Point {
        if k == 0 {
            directions[0]
        } else if k == n {
            directions[n - 1]
        } else {
            unit(plus(directions[k - 1], directions[k], 1.0)).unwrap_or(directions[k])
        }
    };
    // Where the section's points land in the plane through `origin` facing `normal`, slid along
    // `along`: an affine map, exact on the curve.
    let onto = |curve: &Curve, origin: Point, normal: Point, along: Point| {
        let dn = dot(along, normal);
        let row = |j: usize| -> [f64; 4] {
            let e: Point = std::array::from_fn(|i| f64::from(u8::from(i == j)));
            let p = plus(e, along, -normal[j] / dn);
            [p[0], p[1], p[2], 0.0]
        };
        let shift = along.map(|v| v * dot(origin, normal) / dn);
        curve.mapped_affine([row(0), row(1), row(2), [shift[0], shift[1], shift[2], 1.0]])
    };
    let mut carried = section.clone();
    let mut pieces = Vec::with_capacity(n);
    for k in 0..n {
        if k > 0 {
            // Turn with the rail at the corner, then slide to it.
            let (a, b) = (directions[k - 1], directions[k]);
            let axis = cross(a, b);
            let angle = dot(axis, axis).sqrt().atan2(dot(a, b));
            if let Some(axis) = unit(axis) {
                carried = carried.mapped(&Similarity::rotation(points[k], axis, angle));
            }
        }
        let near = onto(&carried, points[k], mitre(k), directions[k])?;
        let far = onto(&carried, points[k + 1], mitre(k + 1), directions[k])?;
        pieces.push(Body::ruled(&near, &far, false)?);
        if gap(points[k], points[k + 1]) <= 0.0 {
            return Err(bad("two corners of the rail are the same"));
        }
    }
    Body::assembled(&pieces)
}

#[cfg(test)]
mod tests {
    use crate::{Body, Curve};

    #[test]
    fn a_closed_sweep_round_a_closed_rail_returns_to_its_first_section() {
        let rail = Curve::circle([0.0; 3], 5.0).unwrap();
        let a = Curve::circle([5.0, 0.0, 0.0], 1.0).unwrap();
        let b = Curve::circle([0.0, 5.0, 0.0], 0.5).unwrap();
        let swept = Body::swept_along_closed(&[a, b], &rail).unwrap();
        let (low, high) = swept.bounds().unwrap();
        // Back to the first section's circle at the rail's end: the size it reaches at (5, 0).
        assert!(
            (high[0] - 6.0).abs() < 1e-3 && (high[1] - 5.5).abs() < 1e-3,
            "{low:?} {high:?}"
        );
        assert!(swept.area().unwrap() > 0.0);
    }

    #[test]
    fn a_closed_sweep_returns_to_the_first_section_at_the_rails_end() {
        let rail = Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap();
        let circle = Curve::circle([0.0; 3], 1.0).unwrap();
        let square = Curve::polyline(
            vec![
                [-2.0, -2.0, 5.0],
                [2.0, -2.0, 5.0],
                [2.0, 2.0, 5.0],
                [-2.0, 2.0, 5.0],
            ],
            true,
        )
        .unwrap();
        let closed = Body::swept_along_closed(&[circle.clone(), square.clone()], &rail).unwrap();
        let (low, high) = closed.bounds().unwrap();
        assert!(
            low[2].abs() < 1e-6 && (high[2] - 10.0).abs() < 1e-6,
            "{low:?} {high:?}"
        );
        // At the rail's end the shape is the first circle again, radius 1, where the open sweep
        // stays the square, half-size 2.
        let mesh = closed.mesh().unwrap();
        let widest = mesh
            .positions
            .iter()
            .filter(|p| p[2] > 9.5)
            .map(|p| p[0].abs().max(p[1].abs()))
            .fold(0.0, f64::max);
        assert!((widest - 1.0).abs() < 0.05, "{widest}");
        let open = Body::swept_along(&[circle, square], &rail).unwrap();
        let mesh = open.mesh().unwrap();
        let widest = mesh
            .positions
            .iter()
            .filter(|p| p[2] > 9.5)
            .map(|p| p[0].abs().max(p[1].abs()))
            .fold(0.0, f64::max);
        assert!((widest - 2.0).abs() < 0.05, "{widest}");
    }

    #[test]
    fn a_closed_sweep_needs_two_sections_and_room_past_the_last() {
        let rail = Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap();
        let a = Curve::circle([0.0; 3], 1.0).unwrap();
        let b = Curve::circle([0.0, 0.0, 10.0], 1.0).unwrap();
        assert!(Body::swept_along_closed(std::slice::from_ref(&a), &rail).is_err());
        assert!(Body::swept_along_closed(&[a, b], &rail).is_err());
    }

    #[test]
    fn a_section_away_from_the_rails_start_stays_on_the_rail() {
        let rail = Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap();
        let circle = Curve::circle([0.0, 0.0, 5.0], 1.0).unwrap();
        let swept = Body::swept_along(&[circle], &rail).unwrap();
        // Rhino 8 (#665, measured by the testing stream): a section part way along sweeps only
        // from the rail's start to it, here the first half.
        let (low, high) = swept.bounds().unwrap();
        assert!(
            low[2].abs() < 1e-6 && (high[2] - 5.0).abs() < 1e-6,
            "{low:?} {high:?}"
        );
        let area = swept.area().unwrap();
        assert!((area - std::f64::consts::TAU * 5.0).abs() < 1e-3, "{area}");
    }

    #[test]
    fn two_sections_make_one_surface_from_one_to_the_other() {
        let rail = Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap();
        let circle = Curve::circle([0.0; 3], 1.0).unwrap();
        let square = Curve::polyline(
            vec![
                [-1.0, -1.0, 10.0],
                [1.0, -1.0, 10.0],
                [1.0, 1.0, 10.0],
                [-1.0, 1.0, 10.0],
            ],
            true,
        )
        .unwrap();
        let swept = Body::swept_along(&[circle, square], &rail).unwrap();
        let (low, high) = swept.bounds().unwrap();
        assert!(
            low[2].abs() < 1e-6 && (high[2] - 10.0).abs() < 1e-6,
            "{low:?} {high:?}"
        );
    }

    #[test]
    fn a_rail_with_a_corner_is_swept_in_mitred_pieces_as_in_rhino() {
        let corners = vec![[0.0; 3], [10.0, 0.0, 0.0], [10.0, 8.0, 0.0]];
        // The same L as a polyline and as a degree-1 NURBS curve, which Rhino sweeps alike (#666).
        let polyline = Curve::polyline(corners.clone(), false).unwrap();
        let nurbs = Curve::nurbs(1, vec![0.0, 0.0, 1.0, 2.0, 2.0], corners, Vec::new()).unwrap();
        for rail in [polyline, nurbs] {
            swept_round_the_corner(&rail);
        }
    }

    fn swept_round_the_corner(rail: &Curve) {
        let section = Curve::polyline(
            vec![
                [0.0, -0.5, 0.0],
                [0.0, 0.5, 0.0],
                [0.0, 0.5, 2.0],
                [0.0, -0.5, 2.0],
            ],
            true,
        )
        .unwrap();
        let swept = Body::swept_along(&[section], rail).unwrap();
        // Rhino: area 108 (perimeter 6 along 18), box (0, -0.5, 0) to (10.5, 8, 2).
        assert!(
            (swept.area().unwrap() - 108.0).abs() < 1e-4,
            "{}",
            swept.area().unwrap()
        );
        let (low, high) = swept.bounds().unwrap();
        assert!(
            (high[0] - 10.5).abs() < 1e-6 && (low[1] + 0.5).abs() < 1e-6,
            "{low:?} {high:?}"
        );
    }

    /// The largest distance from the Z axis of the body's mesh points with z in `low..high`.
    fn radius_between(body: &Body, low: f64, high: f64) -> f64 {
        body.mesh()
            .unwrap()
            .positions
            .iter()
            .filter(|p| p[2] > low && p[2] < high)
            .map(|p| p[0].hypot(p[1]))
            .fold(0.0, f64::max)
    }

    #[test]
    fn global_shape_blending_tapers_straight_from_one_section_to_the_next() {
        // A straight rail with circles of radius 1 and 3 at its ends, as Rhino 8's Sweep1 with
        // `GlobalShapeBlending=Yes`: the shape goes straight from one cross section to the next,
        // so a quarter of the way along the radius is 1 + 2 × 0.25 = 1.5. By default it changes
        // along an S, slow by each section: 1 + 2 × (3 × 0.25² − 2 × 0.25³) = 1.3125.
        let rail = Curve::line([0.0; 3], [0.0, 0.0, 10.0]).unwrap();
        let small = Curve::circle([0.0; 3], 1.0).unwrap();
        let large = Curve::circle([0.0, 0.0, 10.0], 3.0).unwrap();
        let global = Body::swept_along_globally(&[small.clone(), large.clone()], &rail).unwrap();
        let smooth = Body::swept_along(&[small, large], &rail).unwrap();
        let straight = radius_between(&global, 2.45, 2.55);
        let eased = radius_between(&smooth, 2.45, 2.55);
        assert!((straight - 1.5).abs() < 0.01, "{straight}");
        assert!((eased - 1.3125).abs() < 0.01, "{eased}");
    }

    #[test]
    fn global_shape_blending_leaves_a_single_section_sweep_alone() {
        let rail = Curve::line([0.0; 3], [0.0, 6.0, 0.0]).unwrap();
        let section = Curve::circle([0.0; 3], 1.0).unwrap();
        let global = Body::swept_along_globally(std::slice::from_ref(&section), &rail).unwrap();
        let smooth = Body::swept_along(&[section], &rail).unwrap();
        assert!((global.area().unwrap() - smooth.area().unwrap()).abs() < 1e-9);
    }

    /// A rail that climbs while it turns in plan, for the frame style tests.
    fn climbing_rail() -> Curve {
        Curve::interpolated(
            vec![
                [0.0, 0.0, 0.0],
                [2.0, 0.0, 0.5],
                [3.0, 1.5, 1.5],
                [1.5, 3.0, 3.0],
                [0.0, 3.0, 4.5],
            ],
            false,
        )
        .unwrap()
    }

    /// An upright square standing on the rail's start, across it: its sides stay parallel to
    /// world Z and to the ground. Its shape would show any twist of the frames.
    fn upright_square() -> Curve {
        Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0],
                [0.0, 1.0, 1.0],
                [0.0, 1.0, 0.0],
            ],
            true,
        )
        .unwrap()
    }

    /// On a flat rail, Rhino's default Roadlike axis (the plane's normal) turns the section just
    /// as Freeform does: the frames move alike, though their axes are written another way round.
    #[test]
    fn roadlike_and_freeform_agree_on_a_flat_rail() {
        let rail = Curve::circle([0.0; 3], 5.0).unwrap();
        let section = Curve::line([5.0, 0.0, 0.0], [5.0, 0.0, 1.0]).unwrap();
        let free = Body::swept_along(std::slice::from_ref(&section), &rail).unwrap();
        let road = Body::swept_along_styled(
            &[section],
            &rail,
            false,
            false,
            crate::FrameStyle::Roadlike(None),
        )
        .unwrap();
        let (a, b) = (free.bounds().unwrap(), road.bounds().unwrap());
        for k in 0..3 {
            assert!((a.0[k] - b.0[k]).abs() < 1e-6 && (a.1[k] - b.1[k]).abs() < 1e-6);
        }
    }

    /// With Roadlike and Rhino's default axis on a rail that is not flat (world Z), the frame's
    /// across direction stays level: square to world Z at every place along the rail.
    #[test]
    fn roadlike_frames_keep_their_across_direction_square_to_the_axis() {
        let rail = climbing_rail();
        let spline = crate::Spline::of(&rail).unwrap().clamped().unwrap();
        let road = super::frames(&spline, crate::FrameStyle::Roadlike(None)).unwrap();
        for (_, f) in &road {
            assert!(
                f.axes[1][2].abs() < 1e-9,
                "the across direction left the ground: {:?}",
                f.axes[1]
            );
        }
        // A named axis gives frames square to it instead.
        let axis = [0.0, 1.0, 0.0];
        let named = super::frames(&spline, crate::FrameStyle::Roadlike(Some(axis))).unwrap();
        for (_, f) in &named {
            assert!(crate::dot(f.axes[1], axis).abs() < 1e-9);
        }
        // Freeform lets the across direction tilt with the climbing rail.
        let free = super::frames(&spline, crate::FrameStyle::Freeform).unwrap();
        assert!(
            free.iter().any(|(_, f)| f.axes[1][2].abs() > 1e-2),
            "freeform frames should tilt along a climbing rail"
        );
    }

    /// Roadlike changes the surface of a non-flat rail: an upright square swept along a climbing
    /// rail stays upright, while Freeform lets it turn with the rail.
    #[test]
    fn roadlike_and_freeform_differ_on_a_climbing_rail() {
        let rail = climbing_rail();
        let section = upright_square();
        let free = Body::swept_along(std::slice::from_ref(&section), &rail).unwrap();
        let road = Body::swept_along_styled(
            &[section],
            &rail,
            false,
            false,
            crate::FrameStyle::Roadlike(None),
        )
        .unwrap();
        assert!(road.area().unwrap() > 0.0);
        let (a, b) = (
            free.mesh().unwrap().positions,
            road.mesh().unwrap().positions,
        );
        let moved = a
            .iter()
            .zip(&b)
            .filter(|(p, q)| crate::gap(**p, **q) > 1e-3)
            .count();
        assert!(moved > 0, "the two frame styles made the same surface");
    }
}
