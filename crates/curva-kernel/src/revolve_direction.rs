//! Which way a spun profile runs. The engine lays the surface of a line or an arc out along the
//! axis, whichever way the curve was drawn. Rhino's runs the way the curve does, which shows in
//! the surface's direction and in what ToSubD creases (a cone's seam), so
//! [`Body::revolved`](crate::Body::revolved) turns the sweep round for a profile that runs the
//! other way. Splines keep their own direction in the engine.

use crate::{Curve, Point, cross, dot, sub, unit};

/// The part of `v` square to the unit `axis`.
fn square_to(v: Point, axis: Point) -> Point {
    let along = dot(v, axis);
    std::array::from_fn(|i| v[i] - along * axis[i])
}

/// Whether this piece's surface runs against the engine's layout; `None` for one that sweeps no
/// surface with a direction of its own, or whose direction the engine keeps.
fn against(piece: &Curve, origin: Point, axis: Point) -> Option<bool> {
    // An arc in a plane through the axis runs forwards when it turns from away from the axis
    // towards along it.
    let turn = |centre: Point, x: Point, y: Point, middle: Point| {
        let out = unit(square_to(sub(centre, origin), axis))
            .or_else(|| unit(square_to(sub(middle, origin), axis)))?;
        let sense = dot(cross(x, y), cross(out, axis));
        (sense.abs() > 1e-9).then_some(sense < 0.0)
    };
    let at = |centre: Point, radius: f64, x: Point, y: Point, angle: f64| -> Point {
        let (s, c) = angle.sin_cos();
        std::array::from_fn(|i| centre[i] + radius * (c * x[i] + s * y[i]))
    };
    match piece {
        Curve::Line { start, end } => {
            // A line square to the axis sweeps a flat face, laid out the same either way.
            let step = sub(*end, *start);
            let rise = dot(step, axis);
            (rise.abs() > 1e-9 * dot(step, step).sqrt()).then_some(rise < 0.0)
        }
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        } => turn(*centre, *x, *y, at(*centre, *radius, *x, *y, sweep / 2.0)),
        Curve::Circle {
            centre,
            radius,
            x,
            y,
        } => turn(*centre, *x, *y, at(*centre, *radius, *x, *y, 0.0)),
        _ => None,
    }
}

/// How a profile runs against the engine's layout.
pub(crate) enum Layout {
    /// The engine's own surfaces run the way the profile does.
    Along,
    /// Every line and arc runs the other way: the sweep is turned round.
    Against,
    /// The profile runs both ways: these are its pieces, each to be spun on its own.
    Mixed(Vec<Curve>),
}

/// The lines, arcs and other curves `curve` is made of, in order.
fn pieces(curve: &Curve, found: &mut Vec<Curve>) {
    match curve {
        Curve::Polyline { points, closed } => {
            let line = |a: Point, b: Point| Curve::Line { start: a, end: b };
            found.extend(points.windows(2).map(|p| line(p[0], p[1])));
            if let (true, Some(&first), Some(&last)) = (*closed, points.first(), points.last()) {
                found.push(line(last, first));
            }
        }
        Curve::Compound { segments } => {
            for part in segments {
                pieces(part, found);
            }
        }
        other => found.push(other.clone()),
    }
}

pub(crate) fn layout(curves: &[Curve], origin: Point, axis: Point) -> Layout {
    let mut all = Vec::new();
    for curve in curves {
        pieces(curve, &mut all);
    }
    // A line along the axis sweeps nothing.
    all.retain(|piece| {
        let Curve::Line { start, end } = piece else {
            return true;
        };
        let off = |p: &Point| square_to(sub(*p, origin), axis);
        [off(start), off(end)]
            .iter()
            .any(|v| dot(*v, *v).sqrt() > 1e-9)
    });
    let found: Vec<bool> = all
        .iter()
        .filter_map(|piece| against(piece, origin, axis))
        .collect();
    if found.iter().all(|against| !against) {
        Layout::Along
    } else if found.iter().all(|against| *against) {
        Layout::Against
    } else {
        Layout::Mixed(all)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Body, Curve};
    use std::f64::consts::{FRAC_PI_2, TAU};

    /// Where the first face's surface starts, where it goes along u and where along v.
    fn corners(curve: Curve, angle: f64) -> [[f64; 3]; 3] {
        let body = Body::revolved(&[curve], [0.0; 3], [0.0, 0.0, 1.0], angle, false).unwrap();
        let surface = body.face_surface_whole(0).unwrap().unwrap();
        let at = |i: usize, j: usize| {
            let p = surface.points[i][j];
            [p[0] / p[3], p[1] / p[3], p[2] / p[3]].map(|v| (v * 1e6).round() / 1e6)
        };
        [at(0, 0), at(1, 0), at(0, surface.points[0].len() - 1)]
    }

    #[test]
    fn a_spun_line_or_arc_runs_the_way_it_was_drawn() {
        let line = |a: [f64; 3], b: [f64; 3]| Curve::line(a, b).unwrap();
        let (top, foot) = ([2.0, 0.0, 4.0], [1.0, 0.0, 0.0]);
        for angle in [TAU, FRAC_PI_2] {
            let [start, _, end] = corners(line(top, foot), angle);
            assert_eq!((start, end), (top, foot), "{angle}");
            let [start, _, end] = corners(line(foot, top), angle);
            assert_eq!((start, end), (foot, top), "{angle}");
            // A quarter circle drawn from the pole down to the equator.
            let down = Curve::Arc {
                centre: [0.0; 3],
                radius: 2.0,
                x: [0.0, 0.0, 1.0],
                y: [1.0, 0.0, 0.0],
                sweep: FRAC_PI_2,
            };
            let [start, _, end] = corners(down, angle);
            assert_eq!((start, end), ([0.0, 0.0, 2.0], [2.0, 0.0, 0.0]), "{angle}");
        }
        // A profile going down and back up: each face follows its own side of it, and a
        // closed one still makes a solid.
        let vee = Curve::polyline(
            vec![[3.0, 0.0, 4.0], [2.0, 0.0, 0.0], [1.0, 0.0, 4.0]],
            false,
        )
        .unwrap();
        let body = Body::revolved(&[vee], [0.0; 3], [0.0, 0.0, 1.0], TAU, false).unwrap();
        let mut ends: Vec<[f64; 2]> = (0..body.face_count().unwrap())
            .map(|face| {
                let s = body.face_surface_whole(face).unwrap().unwrap();
                let height = |p: [f64; 4]| (p[2] / p[3]).round();
                [height(s.points[0][0]), height(*s.points[0].last().unwrap())]
            })
            .collect();
        ends.sort_by(|a, b| a[0].total_cmp(&b[0]));
        assert_eq!(ends, [[0.0, 4.0], [4.0, 0.0]]);
        let ring = vec![
            [2.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [3.0, 0.0, 4.0],
            [2.0, 0.0, 4.0],
        ];
        for angle in [TAU, FRAC_PI_2] {
            let outline = Curve::polyline(ring.clone(), true).unwrap();
            let body = Body::revolved(&[outline], [0.0; 3], [0.0, 0.0, 1.0], angle, true).unwrap();
            assert!(body.is_solid(), "{angle}");
            // Pappus: the outline's area, 6, round the circle its centre, at 2.75, goes.
            let volume = 6.0 * angle * (8.0 / 3.0 + 1.0 / 9.0);
            let made = body.volume().unwrap().abs();
            assert!(
                (made - volume).abs() < 1e-3 * volume,
                "{angle}: {made} {volume}"
            );
        }
        // Part of a turn goes the same way round whichever way the line runs.
        let [_, round, _] = corners(line(top, foot), FRAC_PI_2);
        assert!(round[1] > 0.0, "{round:?}");
    }
}
