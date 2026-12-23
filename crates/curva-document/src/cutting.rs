//! Cutting the model by clipping planes (spec `layouts.md` §3, `make2d.md`): the part of a solid
//! or curve that a plane keeps, and the section fills and hatches where it cuts a closed solid.
//! Make2D and the printed page both cut through here, so each shows the part the screen shows.

use crate::annotation::Hatch;
use crate::clipping::{PlaneCut, SectionFill};
use crate::outline_join::union_outline;
use crate::section::{SectionHatch, SectionStyle};
use crate::{Object, State};
use curva_kernel::{Body, Curve, KernelError, Point};

/// How far a point lies on the side a cut keeps (below zero: cut away).
#[must_use]
pub fn ahead(cut: &PlaneCut, p: Point) -> f64 {
    (0..3).map(|i| cut.keep[i] * (p[i] - cut.origin[i])).sum()
}

/// The cross product of `a` and `b`.
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A body with what a clipping plane cuts away taken off: the part on the kept side, the whole
/// body when the plane does not divide it and it lies on that side, or nothing when it lies
/// wholly cut away. Cut by a square sheet on the plane, well beyond the body, through the
/// engine's split.
///
/// # Errors
///
/// When the engine cannot measure or split the body.
pub fn clipped_body(body: &Body, cut: &PlaneCut) -> Result<Option<Body>, KernelError> {
    // Wholly on one side: kept whole or cut away, as the engine's split would leave it (#317).
    match body.side_of_plane(cut.origin, cut.keep)? {
        Some(true) => return Ok(Some(body.clone())),
        Some(false) => return Ok(None),
        None => {}
    }
    let (low, high) = body.bounds()?;
    let centre: Point = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    let size = (0..3)
        .map(|i| (high[i] - low[i]).powi(2))
        .sum::<f64>()
        .sqrt()
        .max(1.0);
    let n = cut.keep;
    let other = if n[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = {
        let c = cross(n, other);
        let l = (0..3).map(|i| c[i] * c[i]).sum::<f64>().sqrt();
        c.map(|v| v / l)
    };
    let v = cross(n, u);
    let off = ahead(cut, centre);
    let middle: Point = std::array::from_fn(|i| centre[i] - n[i] * off);
    let corner = |a: f64, b: f64| -> Point {
        std::array::from_fn(|i| middle[i] + (u[i] * a + v[i] * b) * 2.0 * size)
    };
    let square = Curve::polyline(
        vec![
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ],
        true,
    )?;
    let sheet = Body::planar(&[square])?;
    let middle_of = |b: &Body| -> Result<f64, KernelError> {
        let (lo, hi) = b.bounds()?;
        Ok(ahead(cut, std::array::from_fn(|i| (lo[i] + hi[i]) / 2.0)))
    };
    Ok(match body.split_by(&sheet)? {
        Some((behind, front)) => Some(if middle_of(&behind)? > middle_of(&front)? {
            behind
        } else {
            front
        }),
        None if off >= 0.0 => Some(body.clone()),
        None => None,
    })
}

/// The pieces of a curve on the side every cut keeps (but `skip`, the plane a section lies
/// on): cut where its samples cross a plane, the crossings found along the samples and put on
/// the curve, and the pieces whose middles are cut away dropped.
#[must_use]
pub fn clipped_curve(curve: &Curve, cuts: &[PlaneCut], skip: Option<u64>) -> Vec<Curve> {
    let mut pieces = vec![curve.clone()];
    for cut in cuts.iter().filter(|c| Some(c.frame) != skip) {
        let mut kept = Vec::new();
        for piece in pieces {
            let Ok(points) = piece.sample() else {
                continue;
            };
            let sides: Vec<f64> = points.iter().map(|p| ahead(cut, *p)).collect();
            let tolerance = 1e-9;
            if sides.iter().all(|d| *d >= -tolerance) {
                kept.push(piece);
                continue;
            }
            if sides.iter().all(|d| *d <= tolerance) {
                continue;
            }
            let crossings: Vec<Point> = points
                .windows(2)
                .zip(sides.windows(2))
                .filter(|(_, d)| (d[0] < 0.0) != (d[1] < 0.0) && (d[0] - d[1]).abs() > 0.0)
                .map(|(p, d)| {
                    let t = d[0] / (d[0] - d[1]);
                    let at: Point = std::array::from_fn(|i| p[0][i] + (p[1][i] - p[0][i]) * t);
                    piece.closest_point(at).unwrap_or(at)
                })
                .collect();
            let parts = piece
                .cut_at(&crossings)
                .unwrap_or_else(|_| vec![piece.clone()]);
            for part in parts {
                let Ok(samples) = part.sample() else {
                    continue;
                };
                // Cut at its crossings, a part lies all on one side; a line has no sample but
                // its ends, one of them on the plane, so they are weighed together.
                if samples.iter().map(|p| ahead(cut, *p)).sum::<f64>() >= 0.0 {
                    kept.push(part);
                }
            }
        }
        pieces = kept;
    }
    pieces
}

/// What a clipping plane draws across one solid: the outlines of its cut face, and what fills
/// or hatches it. All of it is in the model, so the screen and the printed page draw the same.
pub struct Section {
    /// The solid it cuts.
    pub object: u64,
    /// The outlines of the cut face, closed in the plane of the cut.
    pub loops: Vec<Curve>,
    /// The side the plane keeps, of length 1.
    pub keep: Point,
    /// The colours of the solid fills over the face, in the order they are drawn.
    pub fills: Vec<[f32; 3]>,
    /// The lines of the hatch pattern over the face, each a pair of model points.
    pub hatch: Vec<(Point, Point)>,
    /// The solid's colour, which its hatch lines take.
    pub colour: [f32; 3],
}

/// The sections where `cuts` cut the solids that `wanted` admits, each as its solid's section
/// style draws it: its own, else its layer's, else the plane's (spec `layouts.md` §3). A style
/// with no fill leaves the cut open, behind its hatch if it has one.
#[must_use]
pub fn sections(
    state: &State,
    cuts: &[PlaneCut],
    wanted: impl Fn(&Object) -> bool,
) -> Vec<Section> {
    let mut sections = Vec::new();
    for cut in cuts {
        let mut mine = Vec::new();
        for object in state
            .objects
            .iter()
            .filter(|o| o.space.is_none() && !o.hidden && wanted(o))
        {
            let Some(body) = object.shape.body().filter(|b| b.is_solid()) else {
                continue;
            };
            let style = state
                .section_style(object.id, cut.frame)
                .unwrap_or(SectionStyle {
                    fill: cut.section,
                    hatch: None,
                });
            if !style.shows() {
                continue;
            }
            let Ok(loops) = body.section(cut.origin, cut.keep) else {
                continue;
            };
            if loops.is_empty() {
                continue;
            }
            let colour = state.object_colour(object);
            let mut fills = Vec::new();
            if let SectionFill::Solid(solid) = style.fill {
                fills.push(solid);
            }
            let mut hatch = Vec::new();
            if let Some(pattern) = &style.hatch {
                match hatch_lines(state, pattern, &loops, cut) {
                    Some(pieces) => hatch = pieces,
                    None => fills.push(colour),
                }
            }
            mine.push((
                Section {
                    object: object.id,
                    loops,
                    keep: cut.keep,
                    fills,
                    hatch,
                    colour,
                },
                style,
            ));
        }
        sections.extend(join_touching(state, cut, mine));
    }
    sections
}

/// Joins the cut faces of one plane that have the same section style and touch or overlap, into
/// one outline each, so the line between them is left out. A group whose outlines cannot be
/// joined, or whose hatch cannot be laid over the joined outline, is kept as it is.
fn join_touching(
    state: &State,
    cut: &PlaneCut,
    mine: Vec<(Section, SectionStyle)>,
) -> Vec<Section> {
    let (faces, styles): (Vec<Section>, Vec<SectionStyle>) = mine.into_iter().unzip();
    let boxes: Vec<Option<[[f64; 3]; 2]>> = faces.iter().map(|s| bounds_of(&s.loops)).collect();
    let scale = boxes
        .iter()
        .flatten()
        .flatten()
        .flatten()
        .fold(1.0_f64, |m, v| m.max(v.abs()));
    let tol = 1e-6 * scale;
    // Each face in the component of the first face it touches, found by union of the boxes.
    let mut parent: Vec<usize> = (0..faces.len()).collect();
    for i in 0..faces.len() {
        for j in i + 1..faces.len() {
            let (Some(a), Some(b)) = (boxes[i], boxes[j]) else {
                continue;
            };
            if styles[i] == styles[j]
                && faces[i].colour == faces[j].colour
                && boxes_touch(a, b, tol)
            {
                let (ri, rj) = (root(&parent, i), root(&parent, j));
                parent[rj] = ri;
            }
        }
    }
    let mut kept: Vec<Option<Section>> = faces.into_iter().map(Some).collect();
    // Only a root has members: the faces that share its root, the root among them.
    for index in 0..kept.len() {
        let members: Vec<usize> = (0..kept.len())
            .filter(|&j| root(&parent, j) == index)
            .collect();
        if members.len() < 2 {
            continue;
        }
        let groups: Vec<Vec<Curve>> = members
            .iter()
            .filter_map(|&m| kept[m].as_ref().map(|s| s.loops.clone()))
            .collect();
        let [x, y] = plane_axes(cut.keep);
        let Ok(joined) = union_outline(&groups, cut.origin, [x, y]) else {
            continue;
        };
        if joined.is_empty() {
            continue;
        }
        let hatch = match &styles[index].hatch {
            Some(pattern) => match hatch_lines(state, pattern, &joined, cut) {
                Some(pieces) => pieces,
                None => continue,
            },
            None => Vec::new(),
        };
        if let Some(first) = kept[index].as_mut() {
            first.loops = joined;
            first.hatch = hatch;
        }
        for &m in &members {
            if m != index {
                kept[m] = None;
            }
        }
    }
    kept.into_iter().flatten().collect()
}

/// The union-find root of `i`.
fn root(parent: &[usize], mut i: usize) -> usize {
    while parent[i] != i {
        i = parent[i];
    }
    i
}

/// The corners of the box round a face's outline, `[min, max]`, or none when it has no points.
fn bounds_of(loops: &[Curve]) -> Option<[[f64; 3]; 2]> {
    let mut lo = [f64::MAX; 3];
    let mut hi = [f64::MIN; 3];
    let mut any = false;
    for curve in loops {
        for p in curve.sample().ok()?.iter() {
            any = true;
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    any.then_some([lo, hi])
}

/// Whether two boxes touch or overlap, within `tol`.
fn boxes_touch(a: [[f64; 3]; 2], b: [[f64; 3]; 2], tol: f64) -> bool {
    (0..3).all(|k| a[0][k] <= b[1][k] + tol && b[0][k] <= a[1][k] + tol)
}

/// Two axes across the plane whose normal is `keep`, so the outlines can be joined in it.
fn plane_axes(keep: Point) -> [Point; 2] {
    let len = (keep[0] * keep[0] + keep[1] * keep[1] + keep[2] * keep[2])
        .sqrt()
        .max(1e-12);
    let n = keep.map(|v| v / len);
    let up: Point = if n[2].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let x = cross(up, n);
    let x_len = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt().max(1e-12);
    let x = x.map(|v| v / x_len);
    [x, cross(n, x)]
}

/// Where a hatch pattern starts on a cut, and its X and Y, as measured in Rhino 8: X level and to
/// the right, and Y up the cut, seen from the side cut away (Y along the world's on a level cut);
/// from the world's origin, dropped onto the plane. They depend neither on the solid nor on how
/// the clipping plane is turned in its own plane.
#[must_use]
pub fn hatch_plane(cut: &PlaneCut) -> (Point, Point, Point) {
    let n = cut.keep;
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let up = if n[2].abs() > 0.999_999 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let along = dot(up, n);
    let y: Point = std::array::from_fn(|i| up[i] - n[i] * along);
    let length = dot(y, y).sqrt();
    let y = y.map(|v| v / length);
    let x = [
        n[1] * y[2] - n[2] * y[1],
        n[2] * y[0] - n[0] * y[2],
        n[0] * y[1] - n[1] * y[0],
    ];
    let away = dot(cut.origin, n);
    (n.map(|v| v * away), x, y)
}

/// The lines of a section's hatch pattern inside its outline `curves`; `None` for a pattern that
/// fills solid, or is no longer on offer, as a hatch draws it.
fn hatch_lines(
    state: &State,
    hatch: &SectionHatch,
    curves: &[Curve],
    cut: &PlaneCut,
) -> Option<Vec<(Point, Point)>> {
    let pattern = state
        .patterns()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(&hatch.pattern))
        .filter(|p| !p.is_solid())?;
    let (base, x, y) = hatch_plane(cut);
    let drawn = Hatch {
        loops: curves.to_vec(),
        pattern: hatch.pattern.clone(),
        scale: hatch.scale,
        rotation: hatch.rotation,
        base,
        x,
        y,
    };
    Some(drawn.pieces(&pattern, 1.0 / state.unit.millimetres()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plane x = 500, keeping the side towards +X.
    fn across_x() -> PlaneCut {
        PlaneCut {
            frame: 0,
            origin: [500.0, 0.0, 0.0],
            keep: [1.0, 0.0, 0.0],
            section: SectionFill::Solid([1.0, 0.0, 0.0]),
        }
    }

    #[test]
    fn a_line_crossing_a_plane_keeps_only_the_part_on_the_kept_side() {
        // Either way along the line.
        for (from, to) in [(100.0, 900.0), (900.0, 100.0)] {
            let line = Curve::line([from, 0.0, 0.0], [to, 0.0, 0.0]).unwrap();
            let kept = clipped_curve(&line, &[across_x()], None);
            let ends: Vec<[f64; 2]> = kept
                .iter()
                .map(|piece| {
                    let points = piece.sample().unwrap();
                    let (a, b) = (points[0][0], points[points.len() - 1][0]);
                    [a.min(b).round(), a.max(b).round()]
                })
                .collect();
            assert_eq!(ends, [[500.0, 900.0]], "from {from} to {to}");
        }
    }
}
