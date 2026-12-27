//! Joints between walls on a drawing, for walls of one style and one top height.
//!
//! Two kinds of line are left out, on screen, PDF and DXF alike:
//! - a stretch that two walls both draw at the same place (a mitre, a corner's shared face, the
//!   end of a T's stem against the through wall's face): it is removed from both;
//! - a part of a wall's line that runs inside another wall where they really overlap (a crossing):
//!   the wall's outline is its own lines, so a point inside is one an odd number of them surround.
//!
//! Walls with different styles or different top heights are never joined, so a line between them is
//! a real edge and stays. Lines are in paper millimetres; `tol` is the tolerance on the paper.

use curva_document::drawing::Mark;
use curva_document::{Document, State};
use std::collections::HashMap;

/// A line's points, in paper millimetres.
type Pt = [f64; 2];

/// A wall's style and the height of its top, in millimetres.
pub type WallKind = (String, f64);

/// One wall's own segments, with its kind.
struct Wall {
    id: u64,
    style: String,
    top: f64,
    segs: Vec<(Pt, Pt)>,
}

/// The kind of a wall object: its OPO `style` and the height of its top, in millimetres. `None` for
/// an object that is not a wall. `model_mm` is the model's unit in millimetres.
#[must_use]
pub fn wall_of(doc: &Document, state: &State, id: u64, model_mm: f64) -> Option<WallKind> {
    let opo = doc.opo_object(id)?;
    // `IfcWall` is the wall type's key in curva-architecture (walls.rs, WALL_TYPE).
    if opo.opo_type != "IfcWall" {
        return None;
    }
    let style = opo
        .values
        .get("style")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_owned();
    let object = state.object(id)?;
    let instance = object.shape.as_instance()?;
    let top = state
        .instance_shapes(&instance)
        .iter()
        .filter_map(|(shape, _)| shape.bounds())
        .map(|(_, high)| high[2])
        .fold(f64::MIN, f64::max);
    (top > f64::MIN).then(|| (style, top * model_mm))
}

/// Leaves out of the walls' lines the shared stretches and the parts inside another wall. `wall_of`
/// gives a wall's kind, or `None` for a line that is not a wall's. Tops within `top_tol` millimetres
/// count as the same height.
pub fn remove_shared_joints(
    marks: &mut Vec<Mark>,
    wall_of: &dyn Fn(u64) -> Option<WallKind>,
    tol: f64,
    top_tol: f64,
) {
    let mut walls: Vec<Wall> = Vec::new();
    let mut index: HashMap<u64, usize> = HashMap::new();
    for mark in marks.iter() {
        let Mark::Line {
            points,
            source: Some(id),
            ..
        } = mark
        else {
            continue;
        };
        let Some((style, top)) = wall_of(*id) else {
            continue;
        };
        let at = match index.get(id) {
            Some(at) => *at,
            None => {
                walls.push(Wall {
                    id: *id,
                    style,
                    top,
                    segs: Vec::new(),
                });
                index.insert(*id, walls.len() - 1);
                walls.len() - 1
            }
        };
        walls[at]
            .segs
            .extend(points.windows(2).map(|pair| (pair[0], pair[1])));
    }
    if walls.len() < 2 {
        return;
    }
    let mut out = Vec::with_capacity(marks.len());
    for mark in std::mem::take(marks) {
        let Mark::Line {
            points,
            closed,
            colour,
            width,
            dashes,
            source,
            arc,
        } = mark
        else {
            out.push(mark);
            continue;
        };
        let me = source.and_then(|id| walls.iter().position(|w| w.id == id));
        let Some(me) = me else {
            out.push(Mark::Line {
                points,
                closed,
                colour,
                width,
                dashes,
                source,
                arc,
            });
            continue;
        };
        let others: Vec<&Wall> = walls
            .iter()
            .filter(|w| {
                w.id != walls[me].id
                    && w.style == walls[me].style
                    && (w.top - walls[me].top).abs() <= top_tol
            })
            .collect();
        let mut run = points.clone();
        if closed && let Some(first) = points.first().copied() {
            run.push(first);
        }
        let pieces = if others.is_empty() {
            vec![run.clone()]
        } else {
            clip_run(&run, &others, tol)
        };
        if pieces.len() == 1 && pieces[0] == run {
            out.push(Mark::Line {
                points,
                closed,
                colour,
                width,
                dashes,
                source,
                arc,
            });
            continue;
        }
        for piece in pieces.into_iter().filter(|piece| piece.len() >= 2) {
            out.push(Mark::Line {
                points: piece,
                closed: false,
                colour,
                width,
                dashes: dashes.clone(),
                source,
                arc: None,
            });
        }
    }
    *marks = out;
}

/// The pieces of a polyline that no other wall takes: each segment's kept spans, joined where they
/// meet.
fn clip_run(run: &[Pt], others: &[&Wall], tol: f64) -> Vec<Vec<Pt>> {
    let mut pieces = Vec::new();
    let mut current: Vec<Pt> = Vec::new();
    for pair in run.windows(2) {
        let (p, q) = (pair[0], pair[1]);
        for (t0, t1) in kept_spans(p, q, others, tol) {
            let start = point_at(p, q, t0);
            let end = point_at(p, q, t1);
            if current
                .last()
                .is_some_and(|last| dist(*last, start) <= 1e-9)
            {
                current.push(end);
            } else {
                if current.len() >= 2 {
                    pieces.push(std::mem::take(&mut current));
                }
                current = vec![start, end];
            }
        }
    }
    if current.len() >= 2 {
        pieces.push(current);
    }
    pieces
}

/// The spans of a segment `p` to `q` that no other wall takes, as fractions along it.
fn kept_spans(p: Pt, q: Pt, others: &[&Wall], tol: f64) -> Vec<(f64, f64)> {
    let length = dist(p, q);
    if length <= tol {
        return Vec::new();
    }
    let mut breaks = vec![0.0, 1.0];
    let mut shared: Vec<(f64, f64)> = Vec::new();
    for wall in others {
        for &(r, s) in &wall.segs {
            if let Some(span) = shared_stretch(p, q, r, s, tol) {
                shared.push(span);
                breaks.push(span.0);
                breaks.push(span.1);
            }
            if let Some(t) = crossing(p, q, r, s) {
                breaks.push(t);
            }
        }
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|a, b| (*a - *b).abs() <= 1e-12);
    let mut kept: Vec<(f64, f64)> = Vec::new();
    for pair in breaks.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b - a <= 1e-12 {
            continue;
        }
        let mid = (a + b) / 2.0;
        let removed = shared.iter().any(|&(t0, t1)| mid >= t0 && mid <= t1)
            || others
                .iter()
                .any(|wall| strictly_inside(point_at(p, q, mid), wall, tol));
        if removed {
            continue;
        }
        match kept.last_mut() {
            Some(last) if (last.1 - a).abs() <= 1e-12 => last.1 = b,
            _ => kept.push((a, b)),
        }
    }
    kept
}

/// The stretch of segment `p` to `q` that runs along segment `r` to `s` within `tol`, as fractions
/// along `p` to `q`, when it is longer than `tol`.
fn shared_stretch(p: Pt, q: Pt, r: Pt, s: Pt, tol: f64) -> Option<(f64, f64)> {
    let length = dist(p, q);
    if distance_to_line(r, p, q) > tol
        || distance_to_line(s, p, q) > tol
        || distance_to_line(p, r, s) > tol
        || distance_to_line(q, r, s) > tol
    {
        return None;
    }
    let along = |x: Pt| dot(sub(x, p), sub(q, p)) / (length * length);
    let (tr, ts) = (along(r), along(s));
    let (low, high) = (tr.min(ts).max(0.0), tr.max(ts).min(1.0));
    ((high - low) * length > tol).then_some((low, high))
}

/// The fraction along `p` to `q` where it crosses `r` to `s`, when the two cross inside both.
fn crossing(p: Pt, q: Pt, r: Pt, s: Pt) -> Option<f64> {
    let d1 = sub(q, p);
    let d2 = sub(s, r);
    let denom = cross2(d1, d2);
    if denom.abs() < 1e-12 {
        return None;
    }
    let w = sub(r, p);
    let t = cross2(w, d2) / denom;
    let u = cross2(w, d1) / denom;
    ((1e-9..1.0 - 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some(t)
}

/// Whether a point is inside a wall's outline, clear of its edges by more than `tol`. The outline
/// is the wall's own segments; a point is inside when a ray from it crosses them an odd number of
/// times.
fn strictly_inside(m: Pt, wall: &Wall, tol: f64) -> bool {
    let mut inside = false;
    for &(a, b) in &wall.segs {
        if distance_to_segment(m, a, b) <= tol {
            return false;
        }
        if (a[1] > m[1]) != (b[1] > m[1])
            && m[0] < (b[0] - a[0]) * (m[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// The point a fraction `t` of the way from `p` to `q`, exact at both ends.
fn point_at(p: Pt, q: Pt, t: f64) -> Pt {
    if t <= 1e-12 {
        p
    } else if t >= 1.0 - 1e-12 {
        q
    } else {
        [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
    }
}

fn sub(a: Pt, b: Pt) -> Pt {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Pt, b: Pt) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross2(a: Pt, b: Pt) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn dist(a: Pt, b: Pt) -> f64 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

/// The distance from `x` to the infinite line through `a` and `b`.
fn distance_to_line(x: Pt, a: Pt, b: Pt) -> f64 {
    let length = dist(a, b);
    if length <= 1e-12 {
        return dist(x, a);
    }
    cross2(sub(b, a), sub(x, a)).abs() / length
}

/// The distance from `x` to the segment `a` to `b`.
fn distance_to_segment(x: Pt, a: Pt, b: Pt) -> f64 {
    let d = sub(b, a);
    let len2 = dot(d, d);
    if len2 <= 1e-24 {
        return dist(x, a);
    }
    let t = (dot(sub(x, a), d) / len2).clamp(0.0, 1.0);
    dist(x, point_at(a, b, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A rectangle's four sides as lines of one object.
    fn rect(id: u64, [x0, y0, x1, y1]: [f64; 4]) -> Vec<Mark> {
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]];
        corners
            .windows(2)
            .map(|pair| line(pair.to_vec(), id))
            .collect()
    }

    fn line(points: Vec<Pt>, id: u64) -> Mark {
        Mark::Line {
            points,
            closed: false,
            colour: [0.0; 3],
            width: 0.25,
            dashes: Vec::new(),
            source: Some(id),
            arc: None,
        }
    }

    /// The lines of one object, as their points.
    fn runs_of(marks: &[Mark], id: u64) -> Vec<Vec<Pt>> {
        marks
            .iter()
            .filter_map(|m| match m {
                Mark::Line { points, source, .. } if *source == Some(id) => Some(points.clone()),
                _ => None,
            })
            .collect()
    }

    /// The midpoints of every segment of one object's lines.
    fn midpoints(marks: &[Mark], id: u64) -> Vec<Pt> {
        runs_of(marks, id)
            .iter()
            .flat_map(|run| run.windows(2).map(|pair| point_at(pair[0], pair[1], 0.5)))
            .collect()
    }

    /// Joins everything with one style and one height, `tops` giving each object's top in mm.
    fn join(marks: &mut Vec<Mark>, tops: &[(u64, f64)], tol: f64) {
        let kind = |id: u64| {
            tops.iter()
                .find(|(i, _)| *i == id)
                .map(|(_, top)| ("Brick".to_owned(), *top))
        };
        remove_shared_joints(marks, &kind, tol, 1.0);
    }

    fn near(a: Pt, b: Pt) -> bool {
        dist(a, b) < 1e-6
    }

    /// An outline as its sides, closed, one object.
    fn poly(id: u64, corners: &[Pt]) -> Vec<Mark> {
        let mut closed = corners.to_vec();
        closed.push(corners[0]);
        closed
            .windows(2)
            .map(|pair| line(pair.to_vec(), id))
            .collect()
    }

    /// An L of two walls meeting at a mitre, the outer corner at (1000, 0) and the inner at
    /// (900, 100), in units of `k`; the second wall's mitre is moved `away` along its normal.
    fn mitred_l(k: f64, away: f64) -> (Vec<Mark>, Vec<Mark>) {
        let s = |p: Pt| [p[0] * k, p[1] * k];
        let shift = away * std::f64::consts::FRAC_1_SQRT_2;
        let a = [
            s([0.0, 0.0]),
            s([1000.0, 0.0]),
            s([900.0, 100.0]),
            s([0.0, 100.0]),
        ];
        let b = [
            s([1000.0, 0.0]),
            s([1000.0, 1000.0]),
            s([900.0, 1000.0]),
            s([900.0, 100.0]),
        ];
        let b = [
            [b[0][0] + shift, b[0][1] + shift],
            b[1],
            b[2],
            [b[3][0] + shift, b[3][1] + shift],
        ];
        (poly(1, &a), poly(2, &b))
    }

    #[test]
    fn an_l_removes_its_shared_mitre_and_keeps_a_free_wall_inside_its_angle() {
        let (a, b) = mitred_l(1.0, 0.0);
        let c = [300.0, 300.0, 500.0, 400.0];
        let mut marks: Vec<Mark> = a.into_iter().chain(b).chain(rect(3, c)).collect();
        let free_before = runs_of(&marks, 3);
        join(&mut marks, &[(1, 3000.0), (2, 3000.0), (3, 3000.0)], 0.05);
        // The free wall keeps every line.
        assert_eq!(
            runs_of(&marks, 3),
            free_before,
            "a free wall keeps its lines"
        );
        // The mitre, shared by both walls, is gone from both.
        for id in [1, 2] {
            assert!(
                !midpoints(&marks, id)
                    .iter()
                    .any(|m| near(*m, [950.0, 50.0])),
                "wall {id} keeps the shared mitre"
            );
        }
        // Each outer side still runs to the corner, and the inner sides meet at (900, 100).
        assert!(
            midpoints(&marks, 2)
                .iter()
                .any(|m| near(*m, [1000.0, 500.0]))
        );
        assert!(midpoints(&marks, 1).iter().any(|m| near(*m, [450.0, 0.0])));
        assert!(
            runs_of(&marks, 1)
                .iter()
                .any(|run| run.iter().any(|p| near(*p, [900.0, 100.0])))
        );
        assert!(
            runs_of(&marks, 2)
                .iter()
                .any(|run| run.iter().any(|p| near(*p, [900.0, 100.0])))
        );
    }

    #[test]
    fn a_mitre_moved_away_by_a_tolerance_is_not_shared_and_stays() {
        // 0.02 mm on paper with a tolerance of 0.01 mm: the faces are two walls' own lines.
        let (a, b) = mitred_l(1.0, 0.02);
        let mut marks: Vec<Mark> = a.into_iter().chain(b).collect();
        join(&mut marks, &[(1, 3000.0), (2, 3000.0)], 0.01);
        assert!(
            midpoints(&marks, 1).iter().any(|m| near(*m, [950.0, 50.0])),
            "the first wall keeps its mitre, which is not shared"
        );
    }

    #[test]
    fn a_t_has_no_line_where_the_stem_meets_the_through_wall() {
        let through = [0.0, 0.0, 1000.0, 100.0];
        let stem = [450.0, 100.0, 550.0, 1000.0];
        let mut marks: Vec<Mark> = rect(1, through).into_iter().chain(rect(2, stem)).collect();
        join(&mut marks, &[(1, 3000.0), (2, 3000.0)], 0.05);
        // Neither wall keeps a line on the shared face between x 450 and 550 at y = 100.
        for id in [1, 2] {
            assert!(
                !runs_of(&marks, id)
                    .iter()
                    .any(
                        |run| run.windows(2).any(|pair| (pair[0][1] - 100.0).abs() < 1e-6
                            && (pair[1][1] - 100.0).abs() < 1e-6
                            && pair[0][0].min(pair[1][0]) >= 450.0 - 1e-6
                            && pair[0][0].max(pair[1][0]) <= 550.0 + 1e-6)
                    ),
                "wall {id} keeps a line on the shared face"
            );
        }
        // The stem's sides still rise from the through wall.
        assert!(
            runs_of(&marks, 2)
                .iter()
                .any(|run| run.iter().any(|p| near(*p, [450.0, 100.0])))
        );
        assert!(
            runs_of(&marks, 2)
                .iter()
                .any(|run| run.iter().any(|p| near(*p, [450.0, 1000.0])))
        );
    }

    #[test]
    fn a_crossing_keeps_each_wall_outside_the_other_and_nothing_inside_it() {
        let across = [0.0, 0.0, 1000.0, 100.0];
        let crossing = [450.0, -500.0, 550.0, 600.0];
        let mut marks: Vec<Mark> = rect(1, across)
            .into_iter()
            .chain(rect(2, crossing))
            .collect();
        join(&mut marks, &[(1, 3000.0), (2, 3000.0)], 0.05);
        for m in midpoints(&marks, 1) {
            assert!(
                !(m[0] > 450.0 && m[0] < 550.0),
                "a line of the first wall is inside the crossing: {m:?}"
            );
        }
        for m in midpoints(&marks, 2) {
            assert!(
                !(m[1] > 0.0 && m[1] < 100.0),
                "a line of the crossing is inside the first wall: {m:?}"
            );
        }
        // Each keeps its outside ends.
        assert!(
            runs_of(&marks, 1)
                .iter()
                .any(|run| run.iter().any(|p| near(*p, [450.0, 0.0])))
        );
        assert!(
            runs_of(&marks, 1)
                .iter()
                .any(|run| run.iter().any(|p| near(*p, [550.0, 100.0])))
        );
        assert!(
            runs_of(&marks, 2)
                .iter()
                .any(|run| run.iter().any(|p| near(*p, [450.0, 100.0])))
        );
    }

    #[test]
    fn walls_of_two_heights_keep_their_shared_lines() {
        let a = [0.0, 0.0, 1000.0, 100.0];
        let b = [900.0, 0.0, 1000.0, 1000.0];
        let mut marks: Vec<Mark> = rect(1, a).into_iter().chain(rect(2, b)).collect();
        let before = marks.clone();
        join(&mut marks, &[(1, 3000.0), (2, 4000.0)], 0.05);
        assert_eq!(
            marks, before,
            "a line between two heights is a real step and stays"
        );
    }

    #[test]
    fn a_curved_wall_keeps_its_lines_when_nothing_touches_it_and_loses_a_crossing_inside_it() {
        // A half ring, radii 900 to 1000, sampled as its outer and inner arcs and its two ends.
        let arc = |radius: f64| -> Vec<Pt> {
            (0..=12)
                .map(|i| {
                    let angle = std::f64::consts::PI * f64::from(i) / 12.0;
                    [radius * angle.cos(), radius * angle.sin()]
                })
                .collect()
        };
        let outer = arc(1000.0);
        let inner = arc(900.0);
        let curved = vec![
            line(outer.clone(), 4),
            line(inner.clone(), 4),
            line(vec![outer[0], inner[0]], 4),
            line(vec![outer[12], inner[12]], 4),
        ];
        // Free: a second curved wall well away from it keeps all its lines.
        let far: Vec<Mark> = curved
            .iter()
            .map(|m| match m {
                Mark::Line { points, .. } => line(
                    points
                        .iter()
                        .map(|p| [p[0] * 0.2, p[1] * 0.2 - 3000.0])
                        .collect(),
                    5,
                ),
                _ => unreachable!(),
            })
            .collect();
        let mut free: Vec<Mark> = curved.iter().cloned().chain(far).collect();
        let before = runs_of(&free, 4);
        join(&mut free, &[(4, 3000.0), (5, 3000.0)], 0.05);
        assert_eq!(
            runs_of(&free, 4),
            before,
            "a free curved wall keeps its lines"
        );

        // A straight wall crosses the ring: nothing of it inside the ring remains.
        let straight = [-1100.0, -50.0, 1100.0, 50.0];
        let mut crossing: Vec<Mark> = curved.into_iter().chain(rect(6, straight)).collect();
        join(&mut crossing, &[(4, 3000.0), (6, 3000.0)], 0.05);
        for m in midpoints(&crossing, 6) {
            let r = dist(m, [0.0, 0.0]);
            assert!(
                !(r > 905.0 && r < 995.0),
                "a line of the straight wall is inside the ring: {m:?}"
            );
        }
    }

    #[test]
    fn metres_drawn_at_1_to_50_join_within_their_own_small_tolerance() {
        // A model in metres on a paper of 20 mm per metre; the tolerance is half a model millimetre.
        // The walls are 50 m long, drawn at 20 mm of paper per metre: the L is 1000 mm on the paper.
        // The tolerance is half a model millimetre, which is 0.01 mm of paper.
        let paper_per_mm = 20.0 / 1000.0;
        let tol = 0.5 * paper_per_mm;
        let (a, b) = mitred_l(1.0, 0.0);
        let mut marks: Vec<Mark> = a.into_iter().chain(b).collect();
        join(&mut marks, &[(1, 3000.0), (2, 3000.0)], tol);
        assert!(
            !midpoints(&marks, 1).iter().any(|m| near(*m, [950.0, 50.0])),
            "the shared mitre is joined at metre scale"
        );

        // A mitre 1 model millimetre off, 0.02 mm of paper, is another wall's line: it stays.
        let (a, b) = mitred_l(1.0, 1.0 * paper_per_mm);
        let mut off: Vec<Mark> = a.into_iter().chain(b).collect();
        join(&mut off, &[(1, 3000.0), (2, 3000.0)], tol);
        assert!(
            midpoints(&off, 1).iter().any(|m| near(*m, [950.0, 50.0])),
            "a mitre 1 mm off is not shared"
        );
    }
}
